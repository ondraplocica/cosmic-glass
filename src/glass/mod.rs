//! Liquid glass under any content: `glass(content, look)`.
//!
//! The glass is drawn in a layer of its own and its content in the next, so it
//! bends what is drawn before it (the page) and its content stays sharp on top.
//! It swells under the pointer and grows when pressed, as the kit's buttons do.
//! It handles no input itself: put buttons in it.

mod look;
mod pipeline;

pub use look::{CARD_DROPS, DESIGN_HEIGHT, Drop, Frame, HOVER_GROW, Line, Look, MAX_GROW_PX, Material, PRESS_SCALE, is_dark};
pub use pipeline::{Pipeline, Primitive};
use pipeline::Shader;
pub(crate) use look::Backdrop;

use std::sync::atomic::{AtomicU64, Ordering};

use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::widget::{Operation, Widget};
use cosmic::iced::advanced::Renderer as _;
use cosmic::iced::advanced::{Clipboard, Layout, Shell, layout, overlay, renderer};
use cosmic::iced::time::Instant;
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, mouse, touch, window};
use cosmic::{Element, Renderer, Theme};
use iced_wgpu::primitive::Renderer as _;

use crate::motion::{Spring, Tuning, springs};

/// A press's light comes up with a little bounce and sinks back without one.
const SHINE_RISE: Tuning = Tuning { omega: 22.0, zeta: 0.62 };
const SHINE_FADE: Tuning = Tuning { omega: 11.0, zeta: 1.0 };

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A new glass's slot on the GPU.
pub(crate) fn new_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Draws glass that looks like `look` as `frame` has it, in a layer of its own
/// over everything drawn so far (which it bends).
pub(crate) fn draw(renderer: &mut Renderer, id: u64, look: Look, frame: Frame, viewport: &Rectangle) {
    let [x, y, width, height] = frame.canvas;
    let canvas = Rectangle { x, y, width, height };
    if frame.opacity <= 0.0 || canvas.intersection(viewport).is_none() {
        return;
    }
    renderer.with_layer(canvas, |renderer| {
        renderer.draw_primitive(
            canvas,
            Primitive {
                id,
                shader: Shader::Glass { look, frame },
            },
        );
    });
}

/// Draws a control's lens in a layer of its own, over what the control drew
/// beneath it so far.
pub(crate) fn draw_lens(renderer: &mut Renderer, id: u64, lens: crate::controls::LensDraw, viewport: &Rectangle) {
    let [x, y, width, height] = lens.canvas;
    let canvas = Rectangle { x, y, width, height };
    if lens.opacity <= 0.0 || canvas.intersection(viewport).is_none() {
        return;
    }
    renderer.with_layer(canvas, |renderer| {
        renderer.draw_primitive(
            canvas,
            Primitive {
                id,
                shader: Shader::Lens(lens),
            },
        );
    });
}

/// Content on liquid glass.
pub struct Glass<'a, Message> {
    content: Element<'a, Message>,
    look: Look,
    corners: Option<[f32; 4]>,
}

/// Puts `content` on glass that looks like `look`. A pill unless given a radius.
pub fn glass<'a, Message>(content: impl Into<Element<'a, Message>>, look: Look) -> Glass<'a, Message> {
    Glass {
        content: content.into(),
        look,
        corners: None,
    }
}

impl<'a, Message> Glass<'a, Message> {
    /// Rounds all four corners by `radius` px instead of making a pill.
    pub fn radius(mut self, radius: f32) -> Self {
        self.corners = Some([radius; 4]);
        self
    }

    /// Each corner's radius: top left, top right, bottom right, bottom left.
    pub fn corners(mut self, corners: [f32; 4]) -> Self {
        self.corners = Some(corners);
        self
    }
}

struct State {
    id: u64,
    hovered: bool,
    pressed: bool,
    press: Spring,
    grow_x: Spring,
    grow_y: Spring,
    shine: Spring,
    /// Where the press landed, from the body's centre.
    light_at: [f32; 2],
    last: Option<Instant>,
}

impl State {
    fn new() -> Self {
        Self {
            id: new_id(),
            hovered: false,
            pressed: false,
            press: Spring::default(),
            grow_x: Spring::default(),
            grow_y: Spring::default(),
            shine: Spring::default(),
            light_at: [0.0, 0.0],
            last: None,
        }
    }

    /// Steps every spring by `dt` seconds; true while any still moves.
    fn step(&mut self, swell: bool, dt: f32) -> bool {
        let hover = if swell && (self.hovered || self.pressed) { 1.0 } else { 0.0 };
        let down = if swell && self.pressed { 1.0 } else { 0.0 };
        let shine = if self.pressed { 1.0 } else { 0.0 };
        let a = self.press.step(down, springs::PRESS, dt);
        let b = self.grow_x.step(hover, springs::HOVER_X, dt);
        let c = self.grow_y.step(hover, springs::HOVER_Y, dt);
        let d = self
            .shine
            .step(shine, if self.pressed { SHINE_RISE } else { SHINE_FADE }, dt);
        a || b || c || d
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl<Message> Glass<'_, Message> {
    /// The frame the shader draws for a glass laid out in `bounds`.
    fn frame(&self, state: &State, bounds: Rectangle) -> Frame {
        let (w, h) = (bounds.width, bounds.height);
        let p = state.press.x.clamp(-0.12, 1.15);
        let most = 1.0 + 2.0 * MAX_GROW_PX / w.max(1.0);
        let k = lerp(1.0, PRESS_SCALE.min(most), p);
        let (gx, gy) = if self.look.swell {
            (h * HOVER_GROW * state.grow_x.x, h * HOVER_GROW * state.grow_y.x)
        } else {
            (0.0, 0.0)
        };
        let half = [w / 2.0 * k + gx, h / 2.0 * k + gy];
        let grown = half[1] / (h / 2.0).max(1e-3);
        let (beside, above, below) = self.look.room(w, h);
        let center = bounds.center();
        Frame {
            center: [center.x, center.y],
            half,
            rest_height: h,
            corners: self.corners.map(|c| c.map(|r| r * grown)),
            canvas: [
                bounds.x - beside,
                bounds.y - above,
                w + 2.0 * beside,
                h + above + below,
            ],
            press: p,
            pointer: (state.shine.x > 1e-3).then_some((state.light_at, state.shine.x)),
            opacity: 1.0,
            dim: 0.0,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Glass<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let content = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(content.size(), vec![content])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State>();
        let (hovered, pressed) = (state.hovered, state.pressed);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered) => {
                state.hovered = cursor.is_over(bounds);
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hovered = false;
                state.pressed = false;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(at) = cursor.position_over(bounds) {
                    state.pressed = true;
                    let c = bounds.center();
                    state.light_at = [at.x - c.x, at.y - c.y];
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                state.pressed = false;
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if let Some(last) = state.last {
                    let dt = now.saturating_duration_since(last).as_secs_f32().min(1.0 / 20.0);
                    if state.step(self.look.swell, dt) {
                        state.last = Some(*now);
                        shell.request_redraw();
                    } else {
                        state.last = None;
                    }
                }
            }
            _ => {}
        }
        if (state.hovered, state.pressed) != (hovered, pressed) && state.last.is_none() {
            // Start moving: the next frame steps from here.
            state.last = Some(Instant::now());
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<State>();
        let frame = self.frame(state, bounds);
        let [x, y, width, height] = frame.canvas;
        let canvas = Rectangle { x, y, width, height };
        if canvas.intersection(viewport).is_none() {
            return;
        }
        draw(renderer, state.id, self.look, frame, viewport);
        renderer.with_layer(canvas, |renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout.children().next().unwrap(),
                cursor,
                viewport,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        dnd_rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        if let Some(content) = layout.children().next() {
            self.content
                .as_widget()
                .drag_destinations(&tree.children[0], content, renderer, dnd_rectangles);
        }
    }
}

impl<'a, Message: 'a> From<Glass<'a, Message>> for Element<'a, Message> {
    fn from(glass: Glass<'a, Message>) -> Self {
        Element::new(glass)
    }
}

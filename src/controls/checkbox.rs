//! The kit's checkbox (`controls/Checkbox.tsx`): a recessed box that fills with
//! the accent colour while a white check draws itself in, under a clear glass
//! cap that overhangs the box and swells while it is held.

use std::borrow::Cow;
use std::sync::OnceLock;

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::svg::{self, Renderer as _, Svg};
use cosmic::iced::advanced::text::{self, Paragraph as _, Renderer as _};
use cosmic::iced::advanced::widget::Widget;
use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::{Clipboard, Shell, renderer};
use cosmic::iced::alignment::Vertical;
use cosmic::iced::font::{Font, Weight};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, mouse, window};
use cosmic::{Element, Renderer, Theme};

use super::physics::{Extent, PRESS, SLIDER_OPTICS, Spring, pressed_lens, saturate, scale_optics, step_spring};
use super::{Clock, LensDraw, Light, fill};
use crate::Kit;
use crate::glass;

/// A 100-unit glass cap over a recessed box.
const BOX: f64 = 100.0;
const MARGIN_X: f64 = 40.0;
const MARGIN_TOP: f64 = 40.0;
const MARGIN_BOTTOM: f64 = 120.0;
/// The kit's `md` box is 22 px.
const SIZE: f64 = 22.0;
/// The cap overhangs the box and bends it at rest too, so the glass always
/// reads as glass.
const CAP: f64 = 1.2;
const REST_BEND: f64 = 0.55;
/// The lens's swell while pressed.
const SWELL: f64 = 1.18;
/// The box's corners (design units): a rounded box.
const RADIUS: f64 = 30.0;
const LABEL_SIZE: f32 = 13.0;
const LABEL_LINE: f32 = 20.0;
const LABEL_GAP: f32 = 12.0;
/// The check mark is drawn in this many steps as the fill arrives.
const MARK_STEPS: usize = 24;

/// A checkbox in the kit's glass.
pub struct Checkbox<'a, Message> {
    kit: Kit,
    checked: bool,
    label: Cow<'a, str>,
    on_toggle: Option<Box<dyn Fn(bool) -> Message + 'a>>,
}

/// A checkbox, checked or not. It is off limits (dimmed) until it has
/// `on_toggle`.
pub fn checkbox<'a, Message>(kit: &Kit, checked: bool) -> Checkbox<'a, Message> {
    Checkbox {
        kit: kit.clone(),
        checked,
        label: Cow::Borrowed(""),
        on_toggle: None,
    }
}

impl<'a, Message> Checkbox<'a, Message> {
    /// Words beside the box; clicking them toggles it too.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }

    pub fn on_toggle(mut self, on_toggle: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    pub fn on_toggle_maybe(mut self, on_toggle: Option<impl Fn(bool) -> Message + 'a>) -> Self {
        self.on_toggle = on_toggle.map(|f| Box::new(f) as Box<dyn Fn(bool) -> Message + 'a>);
        self
    }

    fn label_text(&self) -> text::Text<&str, Font> {
        text::Text {
            content: &self.label,
            bounds: Size::INFINITE,
            size: LABEL_SIZE.into(),
            line_height: text::LineHeight::Absolute(LABEL_LINE.into()),
            font: Font {
                weight: Weight::Medium,
                ..cosmic::font::default()
            },
            align_x: text::Alignment::Left,
            align_y: Vertical::Center,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
            ellipsize: text::Ellipsize::None,
        }
    }
}

struct State {
    glass: u64,
    fill: Spring,
    press: Spring,
    /// A press began on the box (it swells) or on its words.
    down: bool,
    pressed: bool,
    light: Light,
    clock: Clock,
}

impl State {
    fn step(&mut self, on: bool, dt: f64, reduced: bool) -> bool {
        let lit = self.light.step(dt, reduced);
        let target = if on { 1.0 } else { 0.0 };
        let press = if self.pressed { 1.0 } else { 0.0 };
        if reduced {
            self.fill = Spring::at(target);
            self.press = Spring::at(press);
            return lit;
        }
        let a = step_spring(&mut self.fill, target, 18.0, 1.0, dt);
        let b = step_spring(&mut self.press, press, PRESS.omega, PRESS.zeta, dt);
        a || b || lit
    }
}

/// The white check at `progress` of its stroke, as the kit strokes it: three
/// points of a 100-unit box, dashed in from the start.
fn mark(progress: f64) -> svg::Handle {
    static MARKS: OnceLock<Vec<svg::Handle>> = OnceLock::new();
    let marks = MARKS.get_or_init(|| {
        let pts = [(-0.27, 0.02), (-0.08, 0.2), (0.29, -0.2)].map(|(x, y)| (50.0 + x * BOX, 50.0 + y * BOX));
        let length = (pts[1].0 - pts[0].0).hypot(pts[1].1 - pts[0].1) + (pts[2].0 - pts[1].0).hypot(pts[2].1 - pts[1].1);
        (0..=MARK_STEPS)
            .map(|i| {
                let p = i as f64 / MARK_STEPS as f64;
                let svg = format!(
                    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>\
                     <path d='M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}' fill='none' stroke='#fff' \
                     stroke-width='13' stroke-linecap='round' stroke-linejoin='round' \
                     stroke-dasharray='{length:.3} {length:.3}' stroke-dashoffset='{:.3}'/></svg>",
                    pts[0].0,
                    pts[0].1,
                    pts[1].0,
                    pts[1].1,
                    pts[2].0,
                    pts[2].1,
                    length * (1.0 - p),
                );
                svg::Handle::from_memory(svg.into_bytes())
            })
            .collect()
    });
    let i = (saturate(progress) * MARK_STEPS as f64).round() as usize;
    marks[i.min(MARK_STEPS)].clone()
}

impl<Message> Widget<Message, Theme, Renderer> for Checkbox<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            glass: glass::new_id(),
            fill: Spring::at(if self.checked { 1.0 } else { 0.0 }),
            press: Spring::default(),
            down: false,
            pressed: false,
            light: Light::default(),
            clock: Clock::default(),
        })
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let box_px = SIZE as f32;
        let size = if self.label.is_empty() {
            Size::new(box_px, box_px)
        } else {
            let paragraph = <Renderer as text::Renderer>::Paragraph::with_text(self.label_text());
            Size::new(
                box_px + LABEL_GAP + paragraph.min_width().ceil(),
                box_px.max(LABEL_LINE),
            )
        };
        layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, size))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let cap = box_bounds(bounds);
        let mut wake = false;
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.clock.running() {
                    let dt = state.clock.tick(*now);
                    if state.step(self.checked, dt, self.kit.motion.reduce) {
                        shell.request_redraw();
                    } else {
                        state.clock.stop();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if self.on_toggle.is_some() => {
                if let Some(p) = cursor.position_over(bounds) {
                    state.down = true;
                    if cap.contains(p) {
                        state.pressed = true;
                        let c = cap.center();
                        state.light.press([f64::from(p.x - c.x), f64::from(p.y - c.y)]);
                    }
                    shell.capture_event();
                    wake = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.down => {
                state.down = false;
                state.pressed = false;
                state.light.release();
                if cursor.is_over(bounds)
                    && let Some(on_toggle) = &self.on_toggle
                {
                    shell.publish(on_toggle(!self.checked));
                    shell.capture_event();
                }
                wake = true;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => {
                wake |= state.light.follow(cursor, cap.center());
            }
            _ => {}
        }
        let target = if self.checked { 1.0 } else { 0.0 };
        if state.fill.x != target || state.fill.v != 0.0 {
            wake = true;
        }
        if wake {
            state.clock.wake();
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            mouse::Interaction::None
        } else if self.on_toggle.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::NotAllowed
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let cap = box_bounds(bounds);
        let palette = &self.kit.palette;
        let u = SIZE / BOX;
        let opacity = if self.on_toggle.is_some() { 1.0 } else { 0.4 };
        let corner = (RADIUS / BOX * SIZE) as f32;

        // The recessed box, the accent fill, then the mark: all beneath the glass.
        fill(renderer, cap, corner, palette.well.iced(opacity));
        let p = saturate(state.fill.x);
        if p > 0.0 {
            fill(renderer, cap, corner, palette.accent.iced(p as f32 * opacity));
            if p > 0.02 {
                renderer.draw_svg(
                    Svg::new(mark(p)).opacity(p as f32 * opacity),
                    cap,
                    *viewport,
                );
            }
        }

        if !self.label.is_empty() {
            let text = self.label_text();
            renderer.fill_text(
                text::Text {
                    content: text.content.to_string(),
                    bounds: Size::new(bounds.width - cap.width - LABEL_GAP, bounds.height),
                    size: text.size,
                    line_height: text.line_height,
                    font: text.font,
                    align_x: text.align_x,
                    align_y: text.align_y,
                    shaping: text.shaping,
                    wrapping: text.wrapping,
                    ellipsize: text.ellipsize,
                },
                Point::new(cap.x + cap.width + LABEL_GAP, cap.center_y()),
                palette.text.iced(opacity),
                *viewport,
            );
        }

        let scaled = scale_optics(SLIDER_OPTICS, BOX * CAP * SWELL / 120.0);
        let optics = super::physics::GlassOptics {
            rest_refraction: scaled.refraction * REST_BEND,
            corner_radius: RADIUS * CAP * SWELL,
            ..scaled
        };
        let mut lens = pressed_lens(
            state.press.x,
            Extent {
                w: BOX * CAP,
                h: BOX * CAP,
            },
            Extent {
                w: BOX * CAP * SWELL,
                h: BOX * CAP * SWELL,
            },
            0.0,
            &optics,
        );
        lens.radius = RADIUS * (lens.hy / (BOX / 2.0));
        lens.x = MARGIN_X + BOX / 2.0;
        lens.y = MARGIN_TOP + BOX / 2.0;
        let (light_dir, light_mix, pointer) = state.light.uniforms([lens.hx, lens.hy], u, self.kit.dark);
        glass::draw_lens(
            renderer,
            state.glass,
            LensDraw {
                canvas: [
                    cap.x - (MARGIN_X * u) as f32,
                    cap.y - (MARGIN_TOP * u) as f32,
                    ((BOX + MARGIN_X * 2.0) * u) as f32,
                    ((BOX + MARGIN_TOP + MARGIN_BOTTOM) * u) as f32,
                ],
                unit: u as f32,
                lens,
                frost_center: palette.frost_center,
                frost_edge: palette.frost_edge,
                surface: palette.surface,
                light_dir,
                light_mix,
                pointer,
                opacity,
            },
            viewport,
        );
    }
}

/// The box: at the widget's start, centred on its height.
fn box_bounds(bounds: Rectangle) -> Rectangle {
    let size = SIZE as f32;
    Rectangle::new(
        Point::new(bounds.x, (bounds.center_y() - size / 2.0).round()),
        Size::new(size, size),
    )
}

impl<'a, Message: 'a> From<Checkbox<'a, Message>> for Element<'a, Message> {
    fn from(checkbox: Checkbox<'a, Message>) -> Self {
        Element::new(checkbox)
    }
}

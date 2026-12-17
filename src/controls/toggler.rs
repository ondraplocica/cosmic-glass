//! The kit's switch (`controls/Switch.tsx`): a track that fills with the accent
//! colour, and a frosted white knob that swells into a clear lens while it is
//! held or crosses the track. It can be dragged and flicked.

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::widget::Widget;
use cosmic::iced::advanced::{Clipboard, Shell, renderer};
use cosmic::iced::time::Instant;
use cosmic::iced::{Event, Length, Point, Rectangle, Size, mouse, window};
use cosmic::{Element, Renderer, Theme};

use super::physics::{Extent, GlassOptics, PRESS, SLIDER_OPTICS, Spring, pressed_lens, saturate, scale_optics, step_spring};
use super::{Clock, FROST_CENTER, FROST_EDGE, LensDraw, Light, draw_track};
use crate::Kit;
use crate::glass;

// Design units: a 60-unit-tall track with a 51-unit frosted knob.
const TRACK: Extent = Extent { w: 137.0, h: 60.0 };
const KNOB: Extent = Extent { w: 81.0, h: 51.0 };
const PAD: f64 = (TRACK.h - KNOB.h) / 2.0;
const TRAVEL: f64 = TRACK.w - KNOB.w - PAD * 2.0;
/// Room for the swollen lens and its shadow (design units).
const MARGIN_X: f64 = 60.0;
const MARGIN_TOP: f64 = 50.0;
const MARGIN_BOTTOM: f64 = 130.0;
/// The kit's `md` switch is 28 px tall.
const HEIGHT: f64 = 28.0;
/// A flick: let go while the knob still moves at least this fast (px per ms,
/// over the last 80 ms) and it goes the way it was flicked.
const FLICK_SPEED: f64 = 0.11;
const FLICK_WINDOW: f64 = 80.0;
/// The pressed lens, as a share of the knob.
const LENS_SCALE: f64 = 1.55;
const REFRACTION: f64 = 26.0;
const KNOB_BOUNCE: f64 = 0.3;

/// A switch in the kit's glass.
pub struct Toggler<'a, Message> {
    kit: Kit,
    on: bool,
    on_toggle: Option<Box<dyn Fn(bool) -> Message + 'a>>,
}

/// A switch, on or off. It is off limits (dimmed) until it has `on_toggle`.
pub fn toggler<'a, Message>(kit: &Kit, on: bool) -> Toggler<'a, Message> {
    Toggler {
        kit: kit.clone(),
        on,
        on_toggle: None,
    }
}

impl<'a, Message> Toggler<'a, Message> {
    pub fn on_toggle(mut self, on_toggle: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    pub fn on_toggle_maybe(mut self, on_toggle: Option<impl Fn(bool) -> Message + 'a>) -> Self {
        self.on_toggle = on_toggle.map(|f| Box::new(f) as Box<dyn Fn(bool) -> Message + 'a>);
        self
    }
}

struct Drag {
    start_x: f32,
    start_pos: f64,
    moved: bool,
    /// Where the pointer has been lately (px, ms).
    trail: Vec<(f64, f64)>,
}

struct State {
    glass: u64,
    pos: Spring,
    press: Spring,
    pressed: bool,
    drag_pos: Option<f64>,
    drag: Option<Drag>,
    light: Light,
    clock: Clock,
    started: Instant,
}

impl State {
    fn new(on: bool) -> Self {
        Self {
            glass: glass::new_id(),
            pos: Spring::at(if on { 1.0 } else { 0.0 }),
            press: Spring::default(),
            pressed: false,
            drag_pos: None,
            drag: None,
            light: Light::default(),
            clock: Clock::default(),
            started: Instant::now(),
        }
    }

    fn ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    fn step(&mut self, on: bool, dt: f64, reduced: bool) -> bool {
        let target = self.drag_pos.unwrap_or(if on { 1.0 } else { 0.0 });
        let lit = self.light.step(dt, reduced);
        if reduced {
            self.pos = Spring::at(target);
            self.press = Spring::at(if self.pressed { 1.0 } else { 0.0 });
            return lit;
        }
        // The knob swells into the clear lens while it crosses the track.
        let travelling = self.drag_pos.is_none() && (self.pos.x - target).abs() > 0.08;
        let a = if self.drag_pos.is_some() {
            step_spring(&mut self.pos, target, 40.0, 1.0, dt)
        } else {
            step_spring(&mut self.pos, target, 15.0, 1.0 - KNOB_BOUNCE, dt)
        };
        let press_target = if self.pressed || travelling { 1.0 } else { 0.0 };
        let b = step_spring(&mut self.press, press_target, PRESS.omega, PRESS.zeta, dt);
        a || b || lit
    }
}

fn unit() -> f64 {
    HEIGHT / TRACK.h
}

fn optics() -> GlassOptics {
    GlassOptics {
        refraction: REFRACTION,
        corner_radius: 999.0,
        ..scale_optics(SLIDER_OPTICS, KNOB.h * LENS_SCALE / 120.0)
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Toggler<'_, Message> {
    fn size(&self) -> Size<Length> {
        let u = unit();
        Size::new(Length::Fixed((TRACK.w * u) as f32), Length::Fixed((TRACK.h * u) as f32))
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.on))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let u = unit();
        layout::Node::new(limits.resolve(
            Length::Fixed((TRACK.w * u) as f32),
            Length::Fixed((TRACK.h * u) as f32),
            Size::ZERO,
        ))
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
        let u = unit();
        let knob_center = |state: &State| {
            Point::new(
                bounds.x + ((PAD + KNOB.w / 2.0 + state.pos.x * TRAVEL) * u) as f32,
                bounds.center_y(),
            )
        };
        let mut wake = false;
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.clock.running() {
                    let dt = state.clock.tick(*now);
                    if state.step(self.on, dt, self.kit.motion.reduce) {
                        shell.request_redraw();
                    } else {
                        state.clock.stop();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if self.on_toggle.is_some() => {
                if let Some(p) = cursor.position_over(bounds)
                    && state.drag.is_none()
                {
                    state.pressed = true;
                    let c = knob_center(state);
                    state.light.press([f64::from(p.x - c.x), f64::from(p.y - c.y)]);
                    let x = f64::from(p.x - bounds.x);
                    state.drag = Some(Drag {
                        start_x: p.x,
                        start_pos: if self.on { 1.0 } else { 0.0 },
                        moved: false,
                        trail: vec![(x, state.ms())],
                    });
                    shell.capture_event();
                    wake = true;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let t = state.ms();
                if let Some(drag) = &mut state.drag {
                    drag.trail.push((f64::from(position.x - bounds.x), t));
                    while drag.trail.len() > 2 && t - drag.trail[0].1 > FLICK_WINDOW {
                        drag.trail.remove(0);
                    }
                    let dx = f64::from(position.x - drag.start_x);
                    if drag.moved || dx.abs() >= 3.0 {
                        drag.moved = true;
                        state.drag_pos = Some(saturate(drag.start_pos + dx / (TRAVEL * u)));
                        wake = true;
                    }
                }
                let c = knob_center(state);
                wake |= state.light.follow(cursor, c);
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                wake |= state.light.follow(mouse::Cursor::Unavailable, knob_center(state));
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(drag) = state.drag.take() {
                    state.pressed = false;
                    state.light.release();
                    let t = state.ms();
                    let x = cursor.position().map_or(drag.trail.last().map_or(0.0, |p| p.0), |p| f64::from(p.x - bounds.x));
                    let (first_x, first_t) = drag.trail[0];
                    let span = t - first_t;
                    let speed = if span > 0.0 && span <= FLICK_WINDOW * 2.0 {
                        (x - first_x) / span
                    } else {
                        0.0
                    };
                    let next = if !drag.moved {
                        !self.on
                    } else if speed.abs() >= FLICK_SPEED {
                        speed > 0.0
                    } else {
                        state.drag_pos.unwrap_or(0.0) > 0.5
                    };
                    state.drag_pos = None;
                    if next != self.on
                        && let Some(on_toggle) = &self.on_toggle
                    {
                        shell.publish(on_toggle(next));
                    }
                    shell.capture_event();
                    wake = true;
                }
            }
            _ => {}
        }
        // The value changed from outside: the knob travels.
        let target = state.drag_pos.unwrap_or(if self.on { 1.0 } else { 0.0 });
        if state.pos.x != target || state.pos.v != 0.0 {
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
        if cursor.is_over(layout.bounds()) {
            if self.on_toggle.is_some() {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::NotAllowed
            }
        } else {
            mouse::Interaction::None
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
        let u = unit();
        let palette = &self.kit.palette;
        // Disabled: the whole control at 40%, as the kit's CSS has it.
        let opacity = if self.on_toggle.is_some() { 1.0 } else { 0.4 };

        draw_track(
            renderer,
            bounds.x,
            bounds.center_y(),
            bounds.width,
            bounds.height,
            bounds.x + bounds.width,
            palette.track.iced(opacity),
            palette.accent.iced(saturate(state.pos.x) as f32 * opacity),
        );

        let mut lens = pressed_lens(
            state.press.x,
            KNOB,
            Extent {
                w: KNOB.w * LENS_SCALE,
                h: KNOB.h * LENS_SCALE,
            },
            1.0,
            &optics(),
        );
        lens.x = MARGIN_X + PAD + KNOB.w / 2.0 + state.pos.x * TRAVEL;
        lens.y = MARGIN_TOP + TRACK.h / 2.0;
        let (light_dir, light_mix, pointer) = state.light.uniforms([lens.hx, lens.hy], u, self.kit.dark);
        let canvas = [
            bounds.x - (MARGIN_X * u) as f32,
            bounds.y - (MARGIN_TOP * u) as f32,
            ((TRACK.w + MARGIN_X * 2.0) * u) as f32,
            ((TRACK.h + MARGIN_TOP + MARGIN_BOTTOM) * u) as f32,
        ];
        glass::draw_lens(
            renderer,
            state.glass,
            LensDraw {
                canvas,
                unit: u as f32,
                lens,
                frost_center: FROST_CENTER,
                frost_edge: FROST_EDGE,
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

impl<'a, Message: 'a> From<Toggler<'a, Message>> for Element<'a, Message> {
    fn from(toggler: Toggler<'a, Message>) -> Self {
        Element::new(toggler)
    }
}

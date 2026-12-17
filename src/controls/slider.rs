//! The kit's slider (`controls/RangeSlider.tsx`): a flat track filling with the
//! accent colour, and a white thumb that turns into a big clear lens while it
//! is held, leaning ahead of the value and stretching as it moves.

use std::ops::RangeInclusive;

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::widget::Widget;
use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::{Clipboard, Shell, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, mouse, window};
use cosmic::{Element, Renderer, Theme};

use super::physics::{Extent, LensState, PRESS, SLIDER_OPTICS, Spring, pressed_lens, saturate, step_spring};
use super::{Clock, FROST_CENTER, FROST_EDGE, LensDraw, Light, draw_track};
use crate::Kit;
use crate::glass;

/// The hero slider's design units: a 32-unit track, a 132 x 68 thumb at rest
/// and a 245 x 120 lens while held, leading the value by 22.
const TRACK: f64 = 32.0;
const LENS: Extent = Extent { w: 245.0, h: 120.0 };
const REST: Extent = Extent { w: 132.0, h: 68.0 };
const PRESS_LEAD: f64 = 22.0;
const MARGIN_X: f64 = 80.0;
const MARGIN_TOP: f64 = 80.0;
const MARGIN_BOTTOM: f64 = 220.0;
/// The kit's `md` track is 12 px tall.
const TRACK_PX: f64 = 12.0;
/// How far the thumb stretches with its speed, and how fast it follows the value.
const MOTION_STRETCH: f64 = 3.0;
const MOTION_SMOOTHING: f64 = 30.0;

/// A value a slider can hold.
pub trait Number: Copy + PartialOrd {
    fn to_f64(self) -> f64;
    /// The nearest value to `v`.
    fn from_f64(v: f64) -> Self;
}

macro_rules! number {
    ($($t:ty),*) => {$(
        impl Number for $t {
            fn to_f64(self) -> f64 {
                self as f64
            }

            fn from_f64(v: f64) -> Self {
                v.round() as $t
            }
        }
    )*};
}

number!(u8, u16, u32, u64, usize, i8, i16, i32, i64);

impl Number for f32 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }

    fn from_f64(v: f64) -> Self {
        v as f32
    }
}

impl Number for f64 {
    fn to_f64(self) -> f64 {
        self
    }

    fn from_f64(v: f64) -> Self {
        v
    }
}

/// A slider in the kit's glass.
pub struct Slider<'a, T, Message> {
    kit: Kit,
    range: RangeInclusive<T>,
    value: T,
    step: Option<T>,
    on_change: Box<dyn Fn(T) -> Message + 'a>,
    on_release: Option<Message>,
    width: Length,
}

/// A slider over `range` at `value`, as iced's `slider` takes them.
pub fn slider<'a, T: Number, Message>(
    kit: &Kit,
    range: RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Message + 'a,
) -> Slider<'a, T, Message> {
    Slider {
        kit: kit.clone(),
        range,
        value,
        step: None,
        on_change: Box::new(on_change),
        on_release: None,
        width: Length::Fill,
    }
}

impl<'a, T: Number, Message> Slider<'a, T, Message> {
    /// Values snap to steps of this size from the start of the range.
    pub fn step(mut self, step: T) -> Self {
        self.step = Some(step);
        self
    }

    /// Sent when the thumb is let go.
    pub fn on_release(mut self, message: Message) -> Self {
        self.on_release = Some(message);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    fn bounds(&self) -> (f64, f64) {
        (self.range.start().to_f64(), self.range.end().to_f64())
    }

    fn fraction(&self) -> f64 {
        let (min, max) = self.bounds();
        if max > min {
            saturate((self.value.to_f64() - min) / (max - min))
        } else {
            0.0
        }
    }

    /// The value at `fraction` of the track, on a step (the kit's `scrubTo`).
    fn value_at(&self, fraction: f64) -> f64 {
        let (min, max) = self.bounds();
        let raw = min + saturate(fraction) * (max - min);
        snap(raw, min, max, self.step.map(Number::to_f64))
    }
}

/// `raw` on the nearest step from `min`, inside `min..=max`.
fn snap(raw: f64, min: f64, max: f64, step: Option<f64>) -> f64 {
    let Some(step) = step.filter(|s| *s > 0.0) else {
        return raw.clamp(min, max);
    };
    let v = min + ((raw - min) / step).round() * step;
    // A last step shorter than the others still reaches the end.
    let v = if v > max { max } else { v };
    // Float steps such as 0.1 add up to 0.30000000000000004: round them to the
    // step's own precision.
    let digits = decimals(step).max(decimals(min));
    let scale = 10f64.powi(digits);
    ((v * scale).round() / scale).clamp(min, max)
}

fn decimals(v: f64) -> i32 {
    let mut digits = 0;
    let mut x = v.abs();
    while digits < 10 && (x - x.round()).abs() > 1e-9 {
        x *= 10.0;
        digits += 1;
    }
    digits
}

struct Drag {
    start_x: f32,
    start_fraction: f64,
}

struct State {
    glass: u64,
    value: Spring,
    press: Spring,
    stretch: f64,
    pressed: bool,
    drag: Option<Drag>,
    light: Light,
    clock: Clock,
}

impl State {
    fn step(&mut self, fraction: f64, length: f64, dt: f64, reduced: bool) -> bool {
        let lit = self.light.step(dt, reduced);
        let press = if self.pressed { 1.0 } else { 0.0 };
        if reduced {
            self.value = Spring::at(fraction);
            self.press = Spring::at(press);
            self.stretch = 0.0;
            return lit;
        }
        let moving = step_spring(&mut self.value, fraction, MOTION_SMOOTHING, 1.0, dt);
        // Squash and stretch with the thumb's speed.
        let speed = self.value.v * length;
        let stretch = (speed * 3e-5 * MOTION_STRETCH).clamp(-0.04, 0.04);
        self.stretch += (stretch - self.stretch) * (dt * 18.0).min(1.0);
        let pressing = step_spring(&mut self.press, press, PRESS.omega, PRESS.zeta, dt);
        if !moving && !pressing && self.stretch.abs() <= 1e-4 {
            self.stretch = 0.0;
        }
        moving || pressing || self.stretch != 0.0 || lit
    }

    /// The lens, and its centre along the track (design units).
    fn glass(&self, length: f64) -> (LensState, f64) {
        let lens = pressed_lens(self.press.x, REST, LENS, 1.0, &SLIDER_OPTICS);
        let pc = saturate(self.press.x);
        let inset = lens.hx * (1.0 - 0.44 * pc);
        let x = (length - inset).min(inset.max(self.value.x * length - PRESS_LEAD * pc));
        (lens, x)
    }
}

fn unit() -> f64 {
    TRACK_PX / TRACK
}

/// The track's length in design units for a widget `width` px wide.
fn length(width: f32) -> f64 {
    (f64::from(width) / unit()).max(1.0)
}

impl<T: Number, Message: Clone> Widget<Message, Theme, Renderer> for Slider<'_, T, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            glass: glass::new_id(),
            value: Spring::at(self.fraction()),
            press: Spring::default(),
            stretch: 0.0,
            pressed: false,
            drag: None,
            light: Light::default(),
            clock: Clock::default(),
        })
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let height = (REST.h * unit() + 8.0) as f32;
        layout::Node::new(limits.resolve(self.width, Length::Fixed(height), Size::new(0.0, height)))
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
        let length = length(bounds.width);
        let fraction = self.fraction();
        let center = |state: &State| {
            let (_, x) = state.glass(length);
            Point::new(bounds.x + (x * u) as f32, bounds.center_y())
        };
        let change = |fraction: f64, shell: &mut Shell<'_, Message>| {
            let v = self.value_at(fraction);
            if v != self.value.to_f64() {
                shell.publish((self.on_change)(T::from_f64(v)));
            }
        };
        let mut wake = false;
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.clock.running() {
                    let dt = state.clock.tick(*now);
                    if state.step(fraction, length, dt, self.kit.motion.reduce) {
                        shell.request_redraw();
                    } else {
                        state.clock.stop();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(bounds)
                    && state.drag.is_none()
                {
                    state.pressed = true;
                    let x = p.x - bounds.x;
                    let (lens, gx) = state.glass(length);
                    let c = center(state);
                    state.light.press([f64::from(p.x - c.x), f64::from(p.y - c.y)]);
                    let mut start = fraction;
                    // Clicked the track rather than the glass: jump there, then
                    // drag relative to it.
                    if (f64::from(x) / u - gx).abs() > lens.hx + 8.0 {
                        start = f64::from(x / bounds.width.max(1.0));
                        change(start, shell);
                    }
                    state.drag = Some(Drag {
                        start_x: x,
                        start_fraction: start,
                    });
                    shell.capture_event();
                    wake = true;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(drag) = &state.drag {
                    let dx = position.x - bounds.x - drag.start_x;
                    change(drag.start_fraction + f64::from(dx / bounds.width.max(1.0)), shell);
                    shell.capture_event();
                }
                wake |= state.light.follow(cursor, center(state));
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                wake |= state.light.follow(cursor, center(state));
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.drag.is_some() => {
                state.drag = None;
                state.pressed = false;
                state.light.release();
                if let Some(message) = &self.on_release {
                    shell.publish(message.clone());
                }
                shell.capture_event();
                wake = true;
            }
            _ => {}
        }
        if state.value.x != fraction || state.value.v != 0.0 {
            wake = true;
        }
        if wake {
            state.clock.wake();
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if state.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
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
        let palette = &self.kit.palette;
        let u = unit();
        let length = length(bounds.width);
        let y = bounds.center_y();

        draw_track(
            renderer,
            bounds.x,
            y,
            bounds.width,
            (TRACK * u) as f32,
            bounds.x + (state.value.x * length * u) as f32,
            palette.track.iced(1.0),
            palette.accent.iced(1.0),
        );

        let (mut lens, x) = state.glass(length);
        lens.x = MARGIN_X + x;
        lens.y = MARGIN_TOP;
        lens.stretch_x = 1.0 + state.stretch.abs();
        lens.stretch_y = 1.0 - state.stretch.abs() * 0.45;
        lens.shift_x = state.stretch * -60.0;
        let (light_dir, light_mix, pointer) = state.light.uniforms([lens.hx, lens.hy], u, self.kit.dark);
        glass::draw_lens(
            renderer,
            state.glass,
            LensDraw {
                canvas: [
                    bounds.x - (MARGIN_X * u) as f32,
                    y - (MARGIN_TOP * u) as f32,
                    bounds.width + (MARGIN_X * 2.0 * u) as f32,
                    ((MARGIN_TOP + MARGIN_BOTTOM) * u) as f32,
                ],
                unit: u as f32,
                lens,
                frost_center: FROST_CENTER,
                frost_edge: FROST_EDGE,
                surface: palette.surface,
                light_dir,
                light_mix,
                pointer,
                opacity: 1.0,
            },
            viewport,
        );
    }
}

impl<'a, T: Number + 'a, Message: Clone + 'a> From<Slider<'a, T, Message>> for Element<'a, Message> {
    fn from(slider: Slider<'a, T, Message>) -> Self {
        Element::new(slider)
    }
}

#[cfg(test)]
mod tests {
    use super::snap;

    #[test]
    fn values_snap_to_steps_from_the_start() {
        assert_eq!(snap(137.0, 50.0, 500.0, Some(25.0)), 125.0);
        assert_eq!(snap(138.0, 50.0, 500.0, Some(25.0)), 150.0);
        assert_eq!(snap(499.0, 50.0, 500.0, Some(25.0)), 500.0);
        assert_eq!(snap(0.3000001, 0.0, 1.0, Some(0.1)), 0.3);
        assert_eq!(snap(7.0, 0.0, 10.0, Some(3.0)), 6.0);
        assert_eq!(snap(9.9, 0.0, 10.0, Some(3.0)), 9.0);
        assert_eq!(snap(4.2, 0.0, 10.0, None), 4.2);
        assert_eq!(snap(-1.0, 0.0, 10.0, None), 0.0);
    }
}

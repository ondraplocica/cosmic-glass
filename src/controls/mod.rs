//! The kit's switch, checkbox and slider: `toggler`, `checkbox` and `slider`.
//!
//! The kit draws these with a renderer of their own (its `controls/glass`):
//! each control paints its track, fill or mark, and a lens of glass bends what
//! it painted. Here the control paints into the frame and the lens is drawn
//! over it by a second shader of the glass pipeline (`lens.wgsl`), on the
//! controls' own springs (`physics`).

pub mod physics;

mod checkbox;
mod slider;
mod toggler;

pub use checkbox::{Checkbox, checkbox};
pub use slider::{Number, Slider, slider};
pub use toggler::{Toggler, toggler};

use std::f64::consts::PI;

use cosmic::iced::advanced::Renderer as _;
use cosmic::iced::advanced::renderer;
use cosmic::iced::time::Instant;
use cosmic::iced::{Background, Border, Point, Rectangle, mouse};
use cosmic::Renderer;

use crate::Color;
use crate::glass::Backdrop;
use physics::{LensState, Spring, light, step_spring};

/// Floats in the lens shader's uniforms.
pub(crate) const LENS_FLOATS: usize = 60;

/// Design px per device px of the kit's hero slider on a typical laptop: the
/// blur is tuned at that density.
const SHADER_DPR_REF: f32 = 2.27;

/// One frame of a control's lens.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LensDraw {
    /// The canvas in the window (logical px): x, y, width, height. The lens's
    /// position is in design units from its top left.
    pub canvas: [f32; 4],
    /// Logical px per design unit.
    pub unit: f32,
    pub lens: LensState,
    pub frost_center: Color,
    pub frost_edge: Color,
    pub surface: Color,
    pub light_dir: [f32; 2],
    pub light_mix: f32,
    /// The pointer light: its centre from the lens centre, its radius, how
    /// white (design units).
    pub pointer: [f32; 4],
    pub opacity: f32,
}

fn rgb(c: Color) -> [f32; 4] {
    [f32::from(c.r) / 255.0, f32::from(c.g) / 255.0, f32::from(c.b) / 255.0, 1.0]
}

impl LensDraw {
    /// The shader's values at `scale` (device px per logical px).
    pub(crate) fn uniforms(&self, scale: f32, backdrop: &Backdrop, srgb_target: bool) -> [f32; LENS_FLOATS] {
        let unit = self.unit * scale;
        let l = &self.lens;
        let [x, y, w, h] = self.canvas;
        let hx = l.hx.max(0.5) as f32;
        let hy = l.hy.max(0.5) as f32;
        let radius = (l.radius.min(l.hx.min(l.hy) - 0.5)).max(0.0) as f32;
        let mut u = [0.0; LENS_FLOATS];
        let mut put = |i: usize, v: [f32; 4]| u[i * 4..i * 4 + 4].copy_from_slice(&v);
        put(0, [x * scale, y * scale, w * scale, h * scale]);
        put(1, [backdrop.origin[0], backdrop.origin[1], backdrop.size[0], backdrop.size[1]]);
        put(2, [backdrop.min[0], backdrop.min[1], backdrop.max[0], backdrop.max[1]]);
        put(
            3,
            [
                unit,
                1.0 / unit,
                (unit / SHADER_DPR_REF).max(1e-3).log2(),
                if srgb_target { 1.0 } else { 0.0 },
            ],
        );
        put(4, [l.x as f32, l.y as f32, hx, hy]);
        put(5, [radius, l.bevel.max(1.0) as f32, l.refract as f32, l.mag as f32]);
        put(6, [l.stretch_x as f32, l.stretch_y as f32, l.shift_x as f32, 0.0]);
        put(7, [l.disp as f32, l.blur_center as f32, l.blur_edge as f32, l.frost as f32]);
        put(8, [l.rim as f32, l.caustic as f32, l.inner as f32, l.top_refl as f32]);
        put(
            9,
            [
                l.shadow_opacity as f32,
                l.shadow_softness as f32,
                l.shadow_offset as f32,
                1.0,
            ],
        );
        put(10, rgb(self.frost_center));
        put(11, rgb(self.frost_edge));
        put(12, rgb(self.surface));
        put(13, [self.light_dir[0], self.light_dir[1], self.light_mix, self.opacity]);
        put(14, self.pointer);
        u
    }
}

/// The kit's resting knob and thumb: a white pill in both tones.
const FROST_CENTER: Color = Color::rgb(0xff, 0xff, 0xff);
const FROST_EDGE: Color = Color::rgb(0xe9, 0xeb, 0xef);

/// The light on a control's glass: the rim leaning towards the cursor, and a
/// press lighting the glass where it landed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Light {
    /// How far the rim leans to the cursor (0-1): it fades in while the
    /// cursor is in the window.
    mix: f64,
    /// Where the rim light points, in half degrees (`None`: nowhere yet).
    aim: Option<i32>,
    /// The press light: how bright, where from the lens centre (logical px).
    glow: Spring,
    at: [f64; 2],
    pressed: bool,
    /// Whether the cursor is in the window.
    present: bool,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            mix: 0.0,
            aim: None,
            glow: Spring::default(),
            at: [0.0; 2],
            pressed: false,
            present: false,
        }
    }
}

impl Light {
    /// Follows the cursor; true when the glass must be drawn again.
    pub(crate) fn follow(&mut self, cursor: mouse::Cursor, center: Point) -> bool {
        let present = cursor.position().is_some();
        let mut changed = present != self.present;
        self.present = present;
        if let Some(p) = cursor.position() {
            let (dx, dy) = (f64::from(p.x - center.x), f64::from(p.y - center.y));
            // Half-degree steps: a cursor moving far off leaves the light as it is.
            if dx.hypot(dy) > 0.5 {
                let aim = (dy.atan2(dx) * (360.0 / PI)).round() as i32;
                if self.aim != Some(aim) {
                    self.aim = Some(aim);
                    changed = true;
                }
            }
        }
        changed
    }

    /// A press at `at` (logical px from the lens centre) lights the glass.
    pub(crate) fn press(&mut self, at: [f64; 2]) {
        self.pressed = true;
        self.at = at;
    }

    pub(crate) fn release(&mut self) {
        self.pressed = false;
    }

    /// Steps the fades; true while anything still moves.
    pub(crate) fn step(&mut self, dt: f64, reduced: bool) -> bool {
        let target = if self.present { 1.0 } else { 0.0 };
        self.mix = if reduced {
            target
        } else {
            self.mix + (target - self.mix) * (dt * 6.0).min(1.0)
        };
        if (self.mix - target).abs() < 0.002 {
            self.mix = target;
        }
        let glow_target = if self.pressed { 1.0 } else { 0.0 };
        let glowing = if reduced {
            self.glow = Spring::at(glow_target);
            false
        } else if self.pressed {
            let zeta = (1.0 - light::RISE_BOUNCE).clamp(0.05, 1.0);
            step_spring(&mut self.glow, glow_target, 2.0 * PI / light::RISE.max(0.01), zeta, dt)
        } else {
            step_spring(&mut self.glow, glow_target, 2.0 * PI / light::FADE.max(0.01), 1.0, dt)
        };
        glowing || self.mix != target
    }

    /// The shader's light values for a lens of half size `half` (design
    /// units, as drawn) at `unit` logical px per design unit.
    fn uniforms(&self, half: [f64; 2], unit: f64, dark: bool) -> ([f32; 2], f32, [f32; 4]) {
        let aim = f64::from(self.aim.unwrap_or(-90 * 2)) * PI / 360.0;
        let dir = [aim.cos() as f32, aim.sin() as f32];
        let shine = self.glow.x.clamp(0.0, 1.0);
        let strength = if dark { light::STRENGTH_DARK } else { light::STRENGTH };
        let span = (light::SIZE * 2.0 * half[0].max(half[1]) * unit).clamp(light::SIZE_MIN, light::SIZE_MAX);
        let pointer = if shine > 0.0 {
            [
                (self.at[0] / unit) as f32,
                (self.at[1] / unit) as f32,
                (span / unit) as f32,
                (shine * strength) as f32,
            ]
        } else {
            [0.0, 0.0, 1.0, 0.0]
        };
        (dir, self.mix as f32, pointer)
    }
}

/// A control's clock: the time since its last frame, as the kit's loop
/// measures it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Clock {
    last: Option<Instant>,
}

impl Clock {
    /// Seconds since the last frame, at most 1/30 (1/60 on the first).
    pub(crate) fn tick(&mut self, now: Instant) -> f64 {
        let dt = self
            .last
            .map_or(1.0 / 60.0, |last| now.saturating_duration_since(last).as_secs_f64().min(1.0 / 30.0));
        self.last = Some(now);
        dt
    }

    pub(crate) fn wake(&mut self) {
        self.last.get_or_insert_with(Instant::now);
    }

    pub(crate) fn stop(&mut self) {
        self.last = None;
    }

    pub(crate) fn running(&self) -> bool {
        self.last.is_some()
    }
}

/// A pill or rounded box, filled.
pub(crate) fn fill(renderer: &mut Renderer, bounds: Rectangle, radius: f32, color: cosmic::iced::Color) {
    if bounds.width <= 0.0 || bounds.height <= 0.0 || color.a <= 0.0 {
        return;
    }
    renderer.fill_quad(
        renderer::Quad {
            bounds,
            border: Border {
                radius: radius.min(bounds.width / 2.0).min(bounds.height / 2.0).into(),
                ..Default::default()
            },
            ..Default::default()
        },
        Background::Color(color),
    );
}

/// The kit's slider-style track (`drawTrack`): a flat pill, and over it a flat
/// accent fill ending at `fill_end` (logical px).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_track(
    renderer: &mut Renderer,
    x: f32,
    y: f32,
    length: f32,
    height: f32,
    fill_end: f32,
    track: cosmic::iced::Color,
    accent: cosmic::iced::Color,
) {
    fill(renderer, Rectangle::new(Point::new(x, y - height / 2.0), cosmic::iced::Size::new(length, height)), height / 2.0, track);
    if fill_end <= x || accent.a <= 0.0 {
        return;
    }
    let end = (x + height).max(fill_end);
    fill(
        renderer,
        Rectangle::new(Point::new(x, y - height / 2.0), cosmic::iced::Size::new(end - x, height)),
        height / 2.0,
        accent,
    );
}

//! The controls' springs and their lens, ported from the liquid glass kit's
//! `controls/glass/physics.ts` and `draw.ts` (github.com/bilalgursen/liquid-glass
//! at eb79ea7, MIT; see NOTICE). This is the controls' own stepper: the glass
//! engine's is `crate::motion`. It runs in f64, as the kit's JavaScript does, so
//! the numbers are the kit's.

/// A value on a spring and its speed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spring {
    pub x: f64,
    pub v: f64,
}

impl Spring {
    pub const fn at(x: f64) -> Self {
        Self { x, v: 0.0 }
    }
}

/// Steps a damped spring towards `target` (`omega`: speed; `zeta`: damping
/// ratio, 1 = critical). False once it has settled, when it lands exactly.
pub fn step_spring(s: &mut Spring, target: f64, omega: f64, zeta: f64, dt: f64) -> bool {
    let d = s.x - target;
    if zeta > 0.9995 {
        let b = s.v + omega * d;
        let e = (-omega * dt).exp();
        s.x = target + (d + b * dt) * e;
        s.v = (s.v - omega * b * dt) * e;
    } else {
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let b = (s.v + zeta * omega * d) / wd;
        let e = (-zeta * omega * dt).exp();
        let cos = (wd * dt).cos();
        let sin = (wd * dt).sin();
        let x = (d * cos + b * sin) * e;
        s.x = target + x;
        s.v = e * wd * (b * cos - d * sin) - zeta * omega * x;
    }
    let settled = (s.x - target).abs() < 5e-4 * target.abs().max(1.0) && s.v.abs() < 0.005;
    if settled {
        s.x = target;
        s.v = 0.0;
    }
    !settled
}

/// A spring's speed and damping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    pub omega: f64,
    pub zeta: f64,
}

/// The slider's press spring: pressSpeed 16, pressBounce 0.4.
pub const PRESS: Tuning = Tuning { omega: 16.0, zeta: 0.6 };

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn saturate(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// The lens a control draws, in design units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensState {
    pub x: f64,
    pub y: f64,
    pub hx: f64,
    pub hy: f64,
    pub radius: f64,
    pub bevel: f64,
    pub refract: f64,
    pub mag: f64,
    pub disp: f64,
    pub blur_center: f64,
    pub blur_edge: f64,
    pub frost: f64,
    pub rim: f64,
    pub caustic: f64,
    pub inner: f64,
    pub top_refl: f64,
    pub shadow_opacity: f64,
    pub shadow_softness: f64,
    pub shadow_offset: f64,
    pub stretch_x: f64,
    pub stretch_y: f64,
    pub shift_x: f64,
}

/// The glass's optics, in design units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassOptics {
    pub refraction: f64,
    pub rest_refraction: f64,
    pub bevel_width: f64,
    pub corner_radius: f64,
    pub magnification: f64,
    pub dispersion: f64,
    pub blur_center: f64,
    pub blur_edge: f64,
    pub frost_blur: f64,
    pub rim_intensity: f64,
    pub top_reflection: f64,
    pub inner_shading: f64,
    pub caustic_strength: f64,
    pub shadow_opacity: f64,
    pub shadow_softness: f64,
    pub shadow_offset: f64,
}

/// The hero slider's optics (`params.ts`).
pub const SLIDER_OPTICS: GlassOptics = GlassOptics {
    refraction: 37.0,
    rest_refraction: 6.0,
    bevel_width: 62.0,
    corner_radius: 126.0,
    magnification: 0.0,
    dispersion: 0.12,
    blur_center: 0.35,
    blur_edge: 2.2,
    frost_blur: 4.0,
    rim_intensity: 0.55,
    top_reflection: 0.3,
    inner_shading: 0.1,
    caustic_strength: 0.08,
    shadow_opacity: 0.12,
    shadow_softness: 34.0,
    shadow_offset: 22.0,
};

/// Scales the slider's spatial optics (made for a 120-unit lens) to another
/// lens height.
pub fn scale_optics(o: GlassOptics, k: f64) -> GlassOptics {
    GlassOptics {
        refraction: o.refraction * k,
        rest_refraction: o.rest_refraction * k,
        bevel_width: o.bevel_width * k,
        shadow_softness: o.shadow_softness * k,
        shadow_offset: o.shadow_offset * k,
        ..o
    }
}

/// A width and height in design units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub w: f64,
    pub h: f64,
}

/// The morph from a small resting pill to the big pressed lens (the engine's
/// `applyPress`). `press` may overshoot 0-1 on its spring; `frost_at_rest` is
/// how frosted the pill is at rest. The centre, stretch and shift are left at
/// 0, 1 and 0 for the control to set.
pub fn pressed_lens(press: f64, rest: Extent, lens: Extent, frost_at_rest: f64, o: &GlassOptics) -> LensState {
    let p = press.clamp(-0.12, 1.15);
    let pc = saturate(press);
    let hx = lerp(rest.w / 2.0, lens.w / 2.0, p);
    let hy = lerp(rest.h / 2.0, lens.h / 2.0, p);
    let frost = frost_at_rest * (1.0 - pc);
    let clear = 1.0 - frost;
    LensState {
        x: 0.0,
        y: 0.0,
        hx,
        hy,
        radius: lerp(rest.h / 2.0, o.corner_radius, pc).min(hx.min(hy) - 1.0),
        bevel: lerp(rest.h * 0.42, o.bevel_width, pc).max(2.0),
        refract: lerp(o.rest_refraction, o.refraction, pc) * lerp(0.06, 1.0, clear),
        mag: o.magnification * pc,
        disp: o.dispersion * clear,
        blur_center: lerp(o.blur_center, o.frost_blur, frost),
        blur_edge: lerp(o.blur_edge, o.frost_blur, frost),
        frost,
        rim: o.rim_intensity * lerp(0.04, 1.0, clear),
        caustic: o.caustic_strength * clear,
        // A fully frosted (white) pill is flat: no inner shading or top dimming.
        inner: o.inner_shading * clear,
        top_refl: o.top_reflection * clear,
        // Only clear glass casts a shadow; a frosted pill sits flat.
        shadow_opacity: o.shadow_opacity * lerp(0.55, 1.0, pc) * clear,
        shadow_softness: o.shadow_softness * lerp(0.6, 1.0, pc),
        shadow_offset: o.shadow_offset * lerp(0.5, 1.0, pc),
        stretch_x: 1.0,
        stretch_y: 1.0,
        shift_x: 0.0,
    }
}

/// The pointer light (`LIGHT` in the kit's engine): a press lights the glass
/// where it landed, whiter on a light page than on a dark one.
pub mod light {
    /// How white the glass is under the pointer at full light, on a light page.
    pub const STRENGTH: f64 = 0.3;
    pub const STRENGTH_DARK: f64 = 0.16;
    /// Its radius: `SIZE` × the glass's longer side, within these (px).
    pub const SIZE: f64 = 0.9;
    pub const SIZE_MIN: f64 = 36.0;
    pub const SIZE_MAX: f64 = 180.0;
    /// It comes up in `RISE` seconds with a little bounce, and sinks in `FADE`.
    pub const RISE: f64 = 0.24;
    pub const RISE_BOUNCE: f64 = 0.2;
    pub const FADE: f64 = 0.42;
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every expected number below is the kit's own, from its physics.ts and
    // draw.ts run under bun with the same inputs.

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    /// Steps from 0 to 1 at 60 fps; the states at the given steps and the
    /// step on which it settled.
    fn run(omega: f64, zeta: f64, at: &[usize]) -> (Vec<Spring>, usize) {
        let mut s = Spring::default();
        let mut seen = Vec::new();
        let mut n = 0;
        while step_spring(&mut s, 1.0, omega, zeta, 1.0 / 60.0) {
            n += 1;
            if at.contains(&n) {
                seen.push(s);
            }
        }
        (seen, n + 1)
    }

    #[test]
    fn an_underdamped_spring_steps_and_settles_as_the_kits() {
        let (seen, settled) = run(15.0, 0.7, &[1, 5, 20]);
        let want = [
            (0.02776053686939428, 3.1312669030002915),
            (0.4202863306759437, 6.818663771124832),
            (1.0397749032058485, -0.2639028939614257),
        ];
        for (s, (x, v)) in seen.iter().zip(want) {
            close(s.x, x);
            close(s.v, v);
        }
        assert_eq!(settled, 47);
    }

    #[test]
    fn a_critically_damped_spring_steps_and_settles_as_the_kits() {
        let (seen, settled) = run(18.0, 1.0, &[1, 5, 20]);
        let want = [
            (0.03693631311376677, 4.0004183916812766),
            (0.44217459962892536, 6.0245143240076064),
            (0.9826487347633355, 0.26770523507996646),
        ];
        for (s, (x, v)) in seen.iter().zip(want) {
            close(s.x, x);
            close(s.v, v);
        }
        assert_eq!(settled, 36);
    }

    #[test]
    fn the_press_spring_steps_and_settles_as_the_kits() {
        let (seen, settled) = run(PRESS.omega, PRESS.zeta, &[3, 10]);
        close(seen[0].x, 0.22652550080000067);
        close(seen[0].v, 7.390692415547724);
        close(seen[1].x, 0.9795893534194919);
        close(seen[1].v, 3.415704523958378);
        assert_eq!(settled, 52);
    }

    #[test]
    fn a_settled_spring_lands_on_its_target() {
        let mut s = Spring { x: 0.9999, v: 0.001 };
        assert!(!step_spring(&mut s, 1.0, 15.0, 0.7, 1.0 / 60.0));
        assert_eq!(s, Spring { x: 1.0, v: 0.0 });
    }

    #[test]
    fn the_switch_knob_swells_into_a_lens_as_the_kits() {
        let knob = Extent { w: 81.0, h: 51.0 };
        let lens = Extent {
            w: 81.0 * 1.55,
            h: 51.0 * 1.55,
        };
        let o = GlassOptics {
            refraction: 26.0,
            corner_radius: 999.0,
            ..scale_optics(SLIDER_OPTICS, 51.0 * 1.55 / 120.0)
        };
        let half = pressed_lens(0.5, knob, lens, 1.0, &o);
        close(half.hx, 51.6375);
        close(half.hy, 32.5125);
        close(half.radius, 31.512500000000003);
        close(half.bevel, 31.131249999999994);
        close(half.refract, 7.937412500000001);
        close(half.blur_center, 2.175);
        close(half.blur_edge, 3.1);
        close(half.frost, 0.5);
        close(half.rim, 0.28600000000000003);
        close(half.shadow_opacity, 0.0465);
        close(half.shadow_softness, 17.918);
        close(half.shadow_offset, 10.869375);
        // Past 1 the size overshoots, the rest stays at full press.
        let over = pressed_lens(1.1, knob, lens, 1.0, &o);
        close(over.hx, 65.0025);
        close(over.radius, 39.9275);
        close(over.refract, 26.0);
        close(over.frost, 0.0);
        let rest = pressed_lens(0.0, knob, lens, 1.0, &o);
        close(rest.refract, 0.23714999999999997);
        close(rest.rim, 0.022000000000000002);
        close(rest.shadow_opacity, 0.0);
    }

    #[test]
    fn the_slider_thumb_morphs_as_the_kits() {
        let l = pressed_lens(
            0.3,
            Extent { w: 132.0, h: 68.0 },
            Extent { w: 245.0, h: 120.0 },
            1.0,
            &SLIDER_OPTICS,
        );
        close(l.hx, 82.95);
        close(l.hy, 41.8);
        close(l.radius, 40.8);
        close(l.bevel, 38.592);
        close(l.refract, 5.2326);
        close(l.disp, 0.036000000000000004);
        close(l.blur_center, 2.905);
        close(l.blur_edge, 3.46);
        close(l.frost, 0.7);
        close(l.rim, 0.18040000000000003);
        close(l.shadow_opacity, 0.024660000000000005);
        close(l.shadow_softness, 24.48);
        close(l.shadow_offset, 14.3);
    }
}

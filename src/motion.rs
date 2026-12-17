//! Springs, as the kit moves its glass (`stepSpring` and `SPRINGS` in engine.ts).

/// A value on its way to a target, and its velocity.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

/// How a spring moves: angular frequency and damping ratio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    pub omega: f32,
    pub zeta: f32,
}

impl Tuning {
    /// A spring given as the kit gives some: its period in seconds and its
    /// bounce (0: none), as SwiftUI's springs are.
    pub fn period(period: f32, bounce: f32) -> Self {
        Self {
            omega: std::f32::consts::TAU / period.max(0.05),
            zeta: 1.0 - bounce.clamp(0.0, 0.95),
        }
    }
}

/// Every spring the glass uses. Hover width and height bounce out of phase: the
/// glass wobbles like a drop.
pub mod springs {
    use super::Tuning;

    pub const PRESS: Tuning = Tuning { omega: 16.0, zeta: 0.6 };
    pub const HOVER_X: Tuning = Tuning { omega: 17.0, zeta: 0.42 };
    pub const HOVER_Y: Tuning = Tuning { omega: 12.0, zeta: 0.34 };
    /// A lens sliding to the newly selected option.
    pub const SLIDE: Tuning = Tuning { omega: 14.0, zeta: 0.75 };
    /// A dragged lens following the finger.
    pub const DRAG: Tuning = Tuning { omega: 40.0, zeta: 0.999 };
    /// Dialog's pane rising and a toast arriving: mass 1, stiffness 256, damping 19.2.
    pub const RISE: Tuning = Tuning { omega: 16.0, zeta: 0.6 };
}

/// A dialog: the page dims to this, and the pane rises from this share of its
/// size while it fades in (`glass-dialog.tsx`).
pub mod dialog {
    pub const DIM: f32 = 0.3;
    pub const FROM: f32 = 0.92;
    /// Seconds the pane and the dim take to fade in (CSS `ease-out`).
    pub const FADE: f32 = 0.2;
}

/// A toast grows from this share of its size while it fades in (ARRIVE in
/// `glass-toast.tsx`, without the page leaning in first).
pub mod toast {
    pub const FROM: f32 = 0.8;
    pub const FADE: f32 = 0.2;
}

/// A menu that its button's glass grows into (MENU in engine.ts). Periods are
/// seconds; `Tuning::period` makes them springs.
pub mod menu {
    pub const OPEN: f32 = 0.94;
    pub const OPEN_BOUNCE: f32 = 0.18;
    pub const CLOSE: f32 = 0.56;
    pub const CLOSE_BOUNCE: f32 = 0.1;
    /// Along the way to the menu: the edge that leads and the size.
    pub const REACH: f32 = 0.43;
    pub const REACH_BOUNCE: f32 = 0.47;
    pub const SIZE: f32 = 0.33;
    pub const SIZE_BOUNCE: f32 = 0.0;
    /// Across it.
    pub const REACH_ACROSS: f32 = 0.54;
    pub const REACH_ACROSS_BOUNCE: f32 = 0.28;
    pub const SIZE_ACROSS: f32 = 0.58;
    pub const SIZE_ACROSS_BOUNCE: f32 = 0.2;
    /// On the way the corners stay at least this round (× the shorter side),
    /// until this share of the way, easing to the menu's own by the next.
    pub const ROUND: f32 = 0.5;
    pub const ROUND_FROM: f32 = 0.55;
    pub const ROUND_UNTIL: f32 = 0.85;
    /// The content shows between these two points of the way.
    pub const CONTENT_FROM: f32 = 0.3;
    pub const CONTENT_TO: f32 = 0.7;
    /// The button's clear glass gives way to the menu's between these.
    pub const FROST_FROM: f32 = 0.0;
    pub const FROST_TO: f32 = 0.3;
    /// Closing, the content is gone this many seconds after the close begins.
    pub const CLOSE_FADE: f32 = 0.12;
    /// A submenu fades and grows from this share of its size over this long.
    pub const SUB_FROM: f32 = 0.97;
    pub const SUB_FADE: f32 = 0.15;
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at `t` (0-1).
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    // Find s with x(s) = t by bisection: x is monotonic for 0 <= x1, x2 <= 1.
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if curve(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) / 2.0)
}

/// CSS `ease-out`.
pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.0, 0.0, 0.58, 1.0, t)
}

/// The kit's `smooth`: smoothstep from `a` to `b`.
pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The light a press lets into the glass (LIGHT in engine.ts).
pub mod light {
    /// How white the glass is under the pointer at full light: on a light page, and on a dark one.
    pub const STRENGTH: f32 = 0.3;
    pub const STRENGTH_DARK: f32 = 0.16;
    /// The light's radius: `SIZE ×` the glass's longer side, between these in px.
    pub const SIZE: f32 = 0.9;
    pub const SIZE_MIN: f32 = 36.0;
    pub const SIZE_MAX: f32 = 180.0;
    /// Seconds a press takes to come up (with a little bounce) and to sink back.
    pub const RISE: f32 = 0.24;
    pub const RISE_BOUNCE: f32 = 0.2;
    pub const FADE: f32 = 0.42;
}

impl Spring {
    pub const fn at(x: f32) -> Self {
        Self { x, v: 0.0 }
    }

    /// Advances the spring by `dt` seconds towards `target`. Returns `true` while
    /// it still moves; once settled it sits exactly on the target.
    pub fn step(&mut self, target: f32, tuning: Tuning, dt: f32) -> bool {
        let Tuning { omega, zeta } = tuning;
        let d = self.x - target;
        if zeta > 0.9995 {
            let b = self.v + omega * d;
            let e = (-omega * dt).exp();
            self.x = target + (d + b * dt) * e;
            self.v = (self.v - omega * b * dt) * e;
        } else {
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            let b = (self.v + zeta * omega * d) / wd;
            let e = (-zeta * omega * dt).exp();
            let (sin, cos) = (wd * dt).sin_cos();
            let x = (d * cos + b * sin) * e;
            self.x = target + x;
            self.v = e * wd * (b * cos - d * sin) - zeta * omega * x;
        }
        // Thresholds scale with the target so pixel springs do not idle on an invisible tail.
        let scale = target.abs().max(1.0);
        let settled = (self.x - target).abs() < 5e-4 * scale && self.v.abs() < 0.005 * scale;
        if settled {
            self.x = target;
            self.v = 0.0;
        }
        !settled
    }

    /// Puts the spring on `target` at once (reduced motion).
    pub fn snap(&mut self, target: f32) {
        self.x = target;
        self.v = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_period_and_bounce_make_a_spring() {
        let t = Tuning::period(menu::OPEN, menu::OPEN_BOUNCE);
        assert!((t.omega - std::f32::consts::TAU / 0.94).abs() < 1e-4);
        assert!((t.zeta - 0.82).abs() < 1e-6);
    }

    #[test]
    fn ease_out_starts_fast_and_lands_softly() {
        assert_eq!(ease_out(0.0), 0.0);
        assert!((ease_out(1.0) - 1.0).abs() < 1e-5);
        assert!(ease_out(0.5) > 0.6);
        // CSS ease (0.25, 0.1, 0.25, 1) at x = 0.5 is about 0.8024.
        assert!((cubic_bezier(0.25, 0.1, 0.25, 1.0, 0.5) - 0.8024).abs() < 2e-3);
    }

    fn run(tuning: Tuning) -> (Spring, f32) {
        let mut s = Spring::at(0.0);
        let mut most = 0.0f32;
        for _ in 0..600 {
            s.step(1.0, tuning, 1.0 / 120.0);
            most = most.max(s.x);
        }
        (s, most)
    }

    #[test]
    fn settles_on_the_target() {
        let (s, _) = run(springs::PRESS);
        assert_eq!(s, Spring::at(1.0));
    }

    #[test]
    fn underdamped_overshoots() {
        let (_, most) = run(springs::HOVER_Y);
        assert!(most > 1.2, "{most}");
    }

    #[test]
    fn critical_does_not_overshoot() {
        let (_, most) = run(Tuning { omega: 20.0, zeta: 1.0 });
        assert!(most <= 1.0 + 1e-6, "{most}");
    }

    #[test]
    fn reports_motion_until_settled() {
        let mut s = Spring::at(0.0);
        assert!(s.step(1.0, springs::PRESS, 1.0 / 60.0));
        let mut steps = 0;
        while s.step(1.0, springs::PRESS, 1.0 / 60.0) {
            steps += 1;
            assert!(steps < 1000);
        }
        assert!(!s.step(1.0, springs::PRESS, 1.0 / 60.0));
    }
}

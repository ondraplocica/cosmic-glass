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

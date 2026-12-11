//! Damped springs: every motion of the glass (a press, a hover, a droplet) is one.
//!
//! The same closed form as Liquid Glass UI's `stepSpring`, so a step of any length lands
//! exactly where many small steps would.

/// A damped spring: `omega` is its speed (rad/s), `zeta` its damping ratio (below 1 it bounces).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    pub omega: f32,
    pub zeta: f32,
}

/// Where a spring is and how fast it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub const fn at(x: f32) -> Self {
        Self { x, v: 0. }
    }

    /// Advances the spring towards `target` by `dt` seconds. Returns `true` while it still moves.
    pub fn step(&mut self, target: f32, config: SpringConfig, dt: f32) -> bool {
        let SpringConfig { omega, zeta } = config;
        let d = self.x - target;
        if zeta > 0.9995 {
            let b = self.v + omega * d;
            let e = (-omega * dt).exp();
            self.x = target + (d + b * dt) * e;
            self.v = (self.v - omega * b * dt) * e;
        } else {
            let wd = omega * (1. - zeta * zeta).sqrt();
            let b = (self.v + zeta * omega * d) / wd;
            let e = (-zeta * omega * dt).exp();
            let (sin, cos) = (wd * dt).sin_cos();
            let x = (d * cos + b * sin) * e;
            self.x = target + x;
            self.v = e * wd * (b * cos - d * sin) - zeta * omega * x;
        }
        let scale = target.abs().max(1.);
        let settled = (self.x - target).abs() < 5e-4 * scale && self.v.abs() < 0.005 * scale;
        if settled {
            self.x = target;
            self.v = 0.;
        }
        !settled
    }

    /// Jumps to `target` and stops: what every spring does under reduced motion.
    pub fn settle(&mut self, target: f32) {
        self.x = target;
        self.v = 0.;
    }
}

/// Every spring of the kit, with Liquid Glass UI's numbers.
pub mod springs {
    use super::SpringConfig;

    pub const PRESS: SpringConfig = SpringConfig { omega: 16., zeta: 0.6 };
    /// Hover width and height bounce out of phase: the glass wobbles like a drop.
    pub const HOVER_X: SpringConfig = SpringConfig { omega: 17., zeta: 0.42 };
    pub const HOVER_Y: SpringConfig = SpringConfig { omega: 12., zeta: 0.34 };
    /// A droplet separating from the body: slow, one small overshoot.
    pub const DROPLET_OUT: SpringConfig = SpringConfig { omega: 5., zeta: 0.72 };
    /// The droplet melting back in.
    pub const DROPLET_IN: SpringConfig = SpringConfig { omega: 13., zeta: 0.7 };
    /// A lens sliding to the newly selected option.
    pub const SLIDE: SpringConfig = SpringConfig { omega: 14., zeta: 0.75 };
    /// A dragged lens following the finger.
    pub const DRAG: SpringConfig = SpringConfig { omega: 40., zeta: 0.999 };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_long_step_lands_where_many_short_ones_do() {
        let (mut a, mut b) = (Spring::at(0.), Spring::at(0.));
        a.step(1., springs::PRESS, 0.1);
        for _ in 0..100 {
            b.step(1., springs::PRESS, 0.001);
        }
        assert!((a.x - b.x).abs() < 1e-3, "{} {}", a.x, b.x);
    }

    #[test]
    fn a_bouncy_spring_overshoots_then_settles() {
        let mut s = Spring::at(0.);
        let mut most = 0f32;
        let mut moving = true;
        for _ in 0..600 {
            moving = s.step(1., springs::HOVER_Y, 1. / 60.);
            most = most.max(s.x);
        }
        assert!(most > 1.05, "overshoot {most}");
        assert!(!moving);
        assert_eq!(s.x, 1.);
    }

    #[test]
    fn a_critically_damped_spring_never_overshoots() {
        let mut s = Spring::at(0.);
        for _ in 0..300 {
            s.step(1., springs::DRAG, 1. / 60.);
            assert!(s.x <= 1.);
        }
    }
}

//! A button a held pointer pulls after itself: press it, drag away, and it follows a little way
//! through a rubber band, stretches along the pull and thins across it, then swings back like gel
//! when let go (`PULL` of the original, after Glass HQ's liquid-glass 0.0.2, MIT).

use crate::spring::{Spring, SpringConfig};

/// Glass whose longer side is at most this (px) is small: it follows the pointer from the point
/// it was pressed at. Larger glass moves only once the pointer is past its edge, by how far past.
pub const SMALL_UNTIL: f32 = 72.;
/// The furthest the pull moves small glass: `SMALL_REACH + SMALL_REACH_PER_PX × its longer side`.
pub const SMALL_REACH: f32 = 4.;
pub const SMALL_REACH_PER_PX: f32 = 0.15;
/// The same for larger glass, `REACH_MAX` at most.
pub const REACH: f32 = 3.;
pub const REACH_PER_PX: f32 = 0.04;
pub const REACH_MAX: f32 = 10.;
/// How fast the band stiffens.
pub const RESISTANCE: f32 = 0.55;
/// Following takes `FOLLOW + FOLLOW_PER_PX × the longer side` seconds, without bounce.
pub const FOLLOW: f32 = 0.18;
pub const FOLLOW_PER_PX: f32 = 5e-4;
/// Let go: back to rest in about this long, overshooting like gel.
pub const RELEASE: f32 = 0.5;
pub const RELEASE_BOUNCE: f32 = 0.42;
/// The stretch along an axis: `STRETCH × the pull ÷ the size that way + STRETCH_PER_SPEED × its speed`.
pub const STRETCH: f32 = 0.5;
pub const STRETCH_PER_SPEED: f32 = 7e-5;
pub const SMALL_STRETCH_MAX: f32 = 0.2;
pub const STRETCH_MAX: f32 = 0.12;

/// A rubber band: a short pull follows almost one to one, a long one nears `limit` and never
/// reaches it.
pub fn rubber_band(offset: f32, limit: f32, resistance: f32) -> f32 {
    if limit <= 0. {
        return 0.;
    }
    offset.signum() * limit * (1. - 1. / (offset.abs() * resistance / limit + 1.))
}

/// Where a pull has the glass (px from its rest), across frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pull {
    pub x: Spring,
    pub y: Spring,
    /// While held: where the press landed and where the pointer is now, both from the glass's
    /// centre at rest.
    pub hold: Option<((f32, f32), (f32, f32))>,
}

impl Pull {
    /// How far the held pointer pulls glass `w` × `h` px large, through the rubber band.
    pub fn aim(&self, w: f32, h: f32) -> (f32, f32) {
        let Some((press, now)) = self.hold else { return (0., 0.) };
        let size = w.max(h);
        let small = size <= SMALL_UNTIL;
        let (dx, dy) = if small {
            (now.0 - press.0, now.1 - press.1)
        } else {
            (now.0 - now.0.clamp(-w / 2., w / 2.), now.1 - now.1.clamp(-h / 2., h / 2.))
        };
        let limit = if small { SMALL_REACH + SMALL_REACH_PER_PX * size } else { (REACH + REACH_PER_PX * size).min(REACH_MAX) };
        (rubber_band(dx, limit, RESISTANCE), rubber_band(dy, limit, RESISTANCE))
    }

    /// Advances it for glass `w` × `h` px large. Returns `true` while it still moves.
    pub fn step(&mut self, w: f32, h: f32, dt: f32, reduced: bool) -> bool {
        if reduced {
            self.x.settle(0.);
            self.y.settle(0.);
            return false;
        }
        let (tx, ty) = self.aim(w, h);
        let size = w.max(h);
        let spring = if self.hold.is_some() {
            SpringConfig { omega: std::f32::consts::TAU / (FOLLOW + FOLLOW_PER_PX * size), zeta: 1. }
        } else {
            SpringConfig { omega: std::f32::consts::TAU / RELEASE, zeta: 1. - RELEASE_BOUNCE }
        };
        let a = self.x.step(tx, spring, dt);
        let b = self.y.step(ty, spring, dt);
        a || b || self.hold.is_some()
    }

    /// How it stretches glass `w` × `h` px large: along the pull, thinner across it.
    pub fn stretch(&self, w: f32, h: f32) -> (f32, f32) {
        let most = if w.max(h) <= SMALL_UNTIL { SMALL_STRETCH_MAX } else { STRETCH_MAX };
        let along = |s: Spring, length: f32| (STRETCH * s.x.abs() / length.max(1.) + STRETCH_PER_SPEED * s.v.abs()).min(most);
        let (kx, ky) = (along(self.x, w), along(self.y, h));
        ((1. + kx) / (1. + ky).sqrt(), (1. + ky) / (1. + kx).sqrt())
    }

    /// Moved at all.
    pub fn on(&self) -> bool {
        self.x.x.abs() > 0.01 || self.y.x.abs() > 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_follows_a_short_pull_and_never_reaches_its_limit() {
        assert!((rubber_band(1., 10., RESISTANCE) - 0.52).abs() < 0.01);
        assert!(rubber_band(1000., 10., RESISTANCE) < 10.);
        assert!(rubber_band(-1000., 10., RESISTANCE) > -10.);
    }

    #[test]
    fn a_wide_button_moves_only_past_its_edge_and_swings_back() {
        let mut p = Pull { hold: Some(((0., 0.), (40., 0.))), ..Default::default() };
        // 120 × 40: the pointer is still inside.
        assert_eq!(p.aim(120., 40.), (0., 0.));
        p.hold = Some(((0., 0.), (200., 0.)));
        let (tx, ty) = p.aim(120., 40.);
        assert!(tx > 5. && tx < REACH_MAX && ty == 0., "{tx}");
        for _ in 0..60 {
            p.step(120., 40., 1. / 60., false);
        }
        assert!((p.x.x - tx).abs() < 0.2);
        let (sx, sy) = p.stretch(120., 40.);
        assert!(sx > 1. && sy < 1.);
        // Let go: it overshoots past its rest, then settles there.
        p.hold = None;
        let mut least = f32::MAX;
        let mut frames = 0;
        while p.step(120., 40., 1. / 60., false) {
            least = least.min(p.x.x);
            frames += 1;
            assert!(frames < 600);
        }
        assert!(least < -0.3, "gel overshoots: {least}");
        assert_eq!(p.x.x, 0.);
    }

    #[test]
    fn a_small_button_follows_from_where_it_was_pressed() {
        let p = Pull { hold: Some(((5., 5.), (15., 5.))), ..Default::default() };
        let (tx, _) = p.aim(40., 40.);
        assert!(tx > 3. && tx < 10., "{tx}");
    }
}

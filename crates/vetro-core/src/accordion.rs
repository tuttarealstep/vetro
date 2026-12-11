//! The accordion's tiles (Liquid Glass UI's `GlassAccordion variant="tiles"`): a block of glass
//! tiles that lie against each other and part to let one open. The open tile keeps 10 px to
//! each side and all four corners round; the tiles above and below round the corners that face
//! it. Height, space and corners ride one spring per tile, measured on Skiper UI's "Bouncy
//! accordion": stiffness 300, damping 20 on a mass of 1 (11% past its size about 240 ms in).

use crate::spring::SpringConfig;

pub const GAP: f32 = 10.;
pub const CORNER: f32 = 18.;
/// Stiffness 300, damping 20 (zeta 0.58), or critically damped without the bounce.
pub const BOUNCE: SpringConfig = SpringConfig { omega: 17.3205, zeta: 0.5774 };
pub const FLAT: SpringConfig = SpringConfig { omega: 17.3205, zeta: 1.0104 };

/// The corners (top left, top right, bottom right, bottom left) of tile `i` of a block, where
/// `open[k]` is how far tile `k` is open (0 to 1, past 1 while it bounces).
pub fn tile_corners(i: usize, open: &[f32]) -> [f32; 4] {
    let n = open.len();
    let at = |k: usize| open.get(k).copied().unwrap_or(0.).clamp(0., 1.);
    let own = at(i);
    let top = if i == 0 { 1. } else { own.max(at(i - 1)) };
    let bottom = if i + 1 == n { 1. } else { own.max(at(i + 1)) };
    [CORNER * top, CORNER * top, CORNER * bottom, CORNER * bottom]
}

/// The space above an open tile and below it (px): none at the block's own ends.
pub fn tile_margins(i: usize, open: &[f32]) -> (f32, f32) {
    let own = open.get(i).copied().unwrap_or(0.).max(0.);
    let above = if i == 0 { 0. } else { GAP * own };
    let below = if i + 1 == open.len() { 0. } else { GAP * own };
    (above, below)
}

/// The pills' morph (Liquid Glass UI's `MORPH`, from Chánh Đại's Apple Accordion): a pill
/// becomes a card over 0.45 s on cubic-bezier(0.645, 0.045, 0.355, 1), width and height together.
pub const MORPH_SECONDS: f32 = 0.45;
/// A pill at rest is 56 px tall and as round; its card is at most 400 px wide.
pub const PILL_HEIGHT: f32 = 56.;
pub const PILL_CORNER: f32 = 28.;
pub const CARD_WIDTH: f32 = 400.;

/// A CSS `cubic-bezier(x1, y1, x2, y2)`: how far along it is at a share `x` of its time.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let at = |a: f32, b: f32, t: f32| 3. * a * t * (1. - t).powi(2) + 3. * b * t * t * (1. - t) + t.powi(3);
    let slope = |a: f32, b: f32, t: f32| 3. * a * (1. - t).powi(2) + 6. * (b - a) * t * (1. - t) + 3. * (1. - b) * t * t;
    let mut t = x;
    for _ in 0..8 {
        let d = slope(x1, x2, t);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - (at(x1, x2, t) - x) / d).clamp(0., 1.);
    }
    at(y1, y2, t)
}

/// The morph's curve.
pub fn morph_ease(x: f32) -> f32 {
    bezier(0.645, 0.045, 0.355, 1., x)
}

/// A pill on its way from one size to another (width, height).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PillTween {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub t: f32,
    pub d: f32,
    /// How much shorter than the whole morph this way is (turned back half way).
    k: f32,
}

impl PillTween {
    /// Where it is now.
    pub fn at(&self) -> (f32, f32) {
        let e = if self.d > 0. { morph_ease(self.t / self.d) } else { 1. };
        (self.from.0 + (self.to.0 - self.from.0) * e, self.from.1 + (self.to.1 - self.from.1) * e)
    }

    pub fn moving(&self) -> bool {
        self.t < self.d
    }

    /// Heads for `to` from `from`. Turned back before it arrived, the way back takes as much
    /// less time as the way it had come was short of the whole, as a reversed CSS transition.
    pub fn head(&mut self, from: (f32, f32), to: (f32, f32)) {
        let back = self.moving() && (to.0 - self.from.0).abs() < 0.5 && (to.1 - self.from.1).abs() < 0.5;
        let came = if self.d > 0. { morph_ease((self.t / self.d).min(1.)) } else { 1. };
        let k = if self.k == 0. { 1. } else { self.k };
        self.k = if back { (came * k + (1. - k)).clamp(0., 1.) } else { 1. };
        self.from = from;
        self.to = to;
        self.t = 0.;
        self.d = MORPH_SECONDS * self.k;
    }

    /// `dt` seconds on. Returns whether it still moves.
    pub fn walk(&mut self, dt: f32) -> bool {
        self.t = (self.t + dt).min(self.d);
        self.moving()
    }
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t) * (1. - t)
}

/// The pill's label `s` seconds after it opened (`open`) or closed: it leaves at once in
/// 0.15 s, and comes back over 0.3 s once the card has mostly shrunk (0.2 s in).
pub fn label_shown(open: bool, s: f32) -> f32 {
    if open { 1. - (s / 0.15).clamp(0., 1.) } else { ease_out((s - 0.2) / 0.3) }
}

/// The card's content: how much it shows and how far below its place it still is (px). It
/// arrives over 0.4 s, rising 16 px, 0.15 s after the card began to grow, and leaves in 0.15 s.
pub fn content_shown(open: bool, s: f32) -> (f32, f32) {
    if open {
        let t = ease_out((s - 0.15) / 0.4);
        (t, 16. * (1. - t))
    } else {
        let t = 1. - (s / 0.15).clamp(0., 1.);
        (t, 16. * (1. - t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spring::Spring;

    #[test]
    fn a_closed_block_is_round_only_at_its_ends() {
        let open = [0., 0., 0.];
        assert_eq!(tile_corners(0, &open), [18., 18., 0., 0.]);
        assert_eq!(tile_corners(1, &open), [0.; 4]);
        assert_eq!(tile_corners(2, &open), [0., 0., 18., 18.]);
        assert_eq!(tile_margins(1, &open), (0., 0.));
    }

    #[test]
    fn an_open_tile_parts_its_neighbours() {
        let open = [0., 1., 0.];
        assert_eq!(tile_corners(1, &open), [18.; 4]);
        assert_eq!(tile_corners(0, &open), [18.; 4], "the tile above rounds the corners facing it");
        assert_eq!(tile_corners(2, &open), [18.; 4]);
        assert_eq!(tile_margins(1, &open), (10., 10.));
        assert_eq!(tile_margins(0, &[1., 0.]), (0., 10.), "no space past the block's end");
    }

    #[test]
    fn it_bounces_past_its_size_once() {
        let mut s = Spring::at(0.);
        let mut most = 0f32;
        let mut t = 0f32;
        let mut peak_at = 0f32;
        while s.step(1., BOUNCE, 1. / 120.) {
            t += 1. / 120.;
            if s.x > most {
                most = s.x;
                peak_at = t;
            }
        }
        assert!((most - 1.11).abs() < 0.02, "11% past: {most}");
        assert!((peak_at - 0.24).abs() < 0.04, "about 240 ms in: {peak_at}");
    }

    #[test]
    fn a_pill_grows_into_its_card_and_turns_back_quickly() {
        assert!((morph_ease(0.5) - 0.5).abs() < 0.03 && morph_ease(0.2) < 0.15);
        let mut p = PillTween::default();
        p.head((120., 56.), (400., 180.));
        while p.walk(1. / 60.) {}
        assert_eq!(p.at(), (400., 180.));
        let mut q = PillTween::default();
        q.head((120., 56.), (400., 180.));
        for _ in 0..9 {
            q.walk(1. / 60.);
        }
        let half = q.at();
        q.head(half, (120., 56.));
        assert!(q.d < MORPH_SECONDS, "pressed back early, it goes back sooner: {}", q.d);
    }

    #[test]
    fn the_label_leaves_first_and_the_content_comes_after() {
        assert_eq!(label_shown(true, 0.2), 0.);
        assert_eq!(label_shown(false, 0.1), 0.);
        assert_eq!(content_shown(true, 0.1).0, 0.);
        assert!(content_shown(true, 0.6).0 > 0.99);
    }
}

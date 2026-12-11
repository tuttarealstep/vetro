//! The action button (Liquid Glass UI's `GlassActionButton`): a button for one action whose arrow
//! is a separate drop of glass. Pressed, the drop melts into the body (the kit's one gooey
//! effect) and stays merged while the action runs and after it succeeds; a spinner turns where
//! the arrow was, then a check draws itself in and the glass swells once. A failure splits the
//! drop off again.

use crate::lens::{Droplet, Lens};
use crate::optics::{HOVER_GROW, MAX_GROW_PX, Motion, PRESS_SCALE};
use crate::spring::{Spring, SpringConfig};

/// The drop separating from the body: slow, one small overshoot.
pub const DROPLET_OUT: SpringConfig = SpringConfig { omega: 5., zeta: 0.72 };
/// The drop melting back in.
pub const DROPLET_IN: SpringConfig = SpringConfig { omega: 13., zeta: 0.7 };
/// Gap between the separated drop and the body, as a share of the height.
pub const DROPLET_GAP: f32 = 0.25;
/// Merged, the icon moves this far in from the drop's centre (px).
pub const MERGED_SHIFT: f32 = 3.;
/// Letter by letter: each letter takes 0.25 s and starts 0.01 s after the one before it.
pub const LETTER: f32 = 0.25;
pub const LETTER_GAP: f32 = 0.01;
/// The check has drawn itself this long after the success (s).
pub const CHECK: f32 = 0.54;
/// The glass stays swollen this much longer than the label's and the check's entrance (s).
pub const SUCCESS_WAIT: f32 = 0.6;
/// The spacer between label and drop closes over this long, on a strong ease-out (s).
pub const SPACER: f32 = 0.3;
/// The spinner turns once in this long (s).
pub const SPIN: f32 = 0.8;
/// Seconds the label's width takes to fit a new label, on `cubic-bezier(.2,.8,.2,1)`.
pub const LABEL_SECONDS: f32 = 0.3;

/// The label's box: its width eases to fit each new label instead of snapping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LabelWidth {
    pub from: f32,
    pub to: f32,
    pub t: f32,
    pub known: bool,
}

impl LabelWidth {
    /// The label as laid out is `w` px wide. The first one is taken as it is.
    pub fn measure(&mut self, w: f32) {
        if !self.known {
            *self = Self { from: w, to: w, t: 1., known: true };
        } else if (w - self.to).abs() > 0.5 {
            *self = Self { from: self.now(), to: w, t: 0., known: true };
        }
    }

    /// Advances it. Returns `true` while it still moves.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        self.t = if reduced { 1. } else { (self.t + dt / LABEL_SECONDS).min(1.) };
        self.t < 1.
    }

    /// The width now.
    pub fn now(&self) -> f32 {
        self.from + (self.to - self.from) * crate::accordion::bezier(0.2, 0.8, 0.2, 1., self.t)
    }
}

/// Where the action is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionPhase {
    #[default]
    Idle,
    Pending,
    Success,
}

/// Sizes of the button: height, padding before the label, text size, room kept for the drop
/// apart and merged, icon size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionMetrics {
    pub height: f32,
    pub pad_left: f32,
    pub text: f32,
    pub apart: f32,
    pub merged: f32,
    pub icon: f32,
}

pub const ACTION_SMALL: ActionMetrics = ActionMetrics { height: 32., pad_left: 16., text: 13., apart: 52., merged: 30., icon: 14. };
pub const ACTION_MEDIUM: ActionMetrics = ActionMetrics { height: 40., pad_left: 20., text: 14., apart: 65., merged: 36., icon: 16. };
pub const ACTION_LARGE: ActionMetrics = ActionMetrics { height: 48., pad_left: 24., text: 15., apart: 78., merged: 42., icon: 18. };

/// A strong ease-out.
pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// How far letter `index` is in (0 to 1), `elapsed` seconds after the label changed.
pub fn letter_in(elapsed: f32, index: usize) -> f32 {
    ease_out((elapsed - index as f32 * LETTER_GAP) / LETTER)
}

/// How long a label of `letters` letters takes to come in.
pub fn spelled(letters: usize) -> f32 {
    LETTER + LETTER_GAP * letters.saturating_sub(1) as f32
}

/// How long the glass stays swollen after a success with a label of `letters` letters.
pub fn swollen(letters: usize) -> f32 {
    spelled(letters).max(CHECK) + SUCCESS_WAIT
}

/// The drop across frames: 1 apart, 0 merged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropletMotion {
    pub drop: Spring,
    /// How much the drop is on its way in (0 to 1): the bridge is held flat then.
    pub closing: f32,
}

impl Default for DropletMotion {
    fn default() -> Self {
        Self { drop: Spring::at(1.), closing: 0. }
    }
}

impl DropletMotion {
    /// Advances by `dt`. Returns `true` while it still moves.
    pub fn step(&mut self, apart: bool, dt: f32, reduced: bool) -> bool {
        let target = if apart { 1. } else { 0. };
        if reduced {
            self.drop.settle(target);
            self.closing = 1. - target;
            return false;
        }
        let moving = self.drop.step(target, if apart { DROPLET_OUT } else { DROPLET_IN }, dt);
        self.closing = (self.closing + if apart { -1. } else { 1. } * dt * 12.).clamp(0., 1.);
        moving
    }
}

/// Splits the drop off a button's lens built by `build_lens` for a body `size` px (the whole
/// button, drop included), as `motion` and `drop` have it now.
pub fn with_droplet(lens: &mut Lens, size: (f32, f32), motion: &Motion, drop: &DropletMotion) {
    let (w, h) = (size.0.max(1.), size.1.max(1.));
    let max_scale = 1. + 2. * MAX_GROW_PX / w;
    let k = lerp(1., PRESS_SCALE.min(max_scale), motion.press.x.clamp(-0.12, 1.15));
    let grow = h * HOVER_GROW;
    let t = drop.drop.x.clamp(0., 1.06);
    let pull = h * (1. + DROPLET_GAP) * t;
    let hy = lens.hy;
    lens.hx -= pull / 2. * k;
    lens.body_x = -pull / 2. * k;
    lens.band = None;
    if t <= 0.001 {
        return;
    }
    let (gx, gy) = (motion.grow_x.x, motion.grow_y.x);
    let x = (w / 2. - h / 2.) * k + grow * lerp(gx - gy, gx * 0.5, smooth(0., 0.15, t));
    // The gooey bridge opens as the drop leaves and closes once it has snapped. On its way in
    // the bridge only fills the dip between the two, so the body's end does not swell past it.
    let bridge = h * 0.34 * smooth(0., 0.15, t) * (1. - smooth(0.8, 1., t));
    let dip = hy.hypot(pull * k / 2.) - hy;
    lens.droplet = Some(Droplet { x, y: 0., r: hy, k: lerp(bridge, bridge.min(4. * dip), drop.closing) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::optics::{GlassStyle, build_lens};

    fn lens(drop: f32) -> Lens {
        let mut lens = build_lens(&GlassStyle::default(), (160., 40.), Rgb::WHITE, (800., 600.), &Motion::default());
        let d = DropletMotion { drop: Spring::at(drop), closing: 0. };
        with_droplet(&mut lens, (160., 40.), &Motion::default(), &d);
        lens
    }

    #[test]
    fn apart_the_body_pulls_back_and_the_drop_sits_at_the_end() {
        let apart = lens(1.);
        assert!((apart.hx - (80. - 25.)).abs() < 1e-3, "{}", apart.hx);
        assert!((apart.body_x + 25.).abs() < 1e-3);
        let d = apart.droplet.unwrap();
        assert!((d.x - 60.).abs() < 1e-3 && (d.r - 20.).abs() < 1e-3);
        // Gap between the body's end and the drop: 0.25 of the height.
        assert!(((d.x - d.r) - (apart.body_x + apart.hx) - 10.).abs() < 1e-3);
    }

    #[test]
    fn merged_it_is_one_body() {
        let merged = lens(0.);
        assert_eq!(merged.droplet, None);
        assert_eq!((merged.hx, merged.body_x), (80., 0.));
    }

    #[test]
    fn the_drop_melts_in_and_springs_out() {
        let mut d = DropletMotion::default();
        let mut frames = 0;
        while d.step(false, 1. / 60., false) {
            frames += 1;
        }
        assert!(d.drop.x.abs() < 0.01 && d.closing == 1., "merged after {frames} frames");
        let mut most = 0f32;
        while d.step(true, 1. / 60., false) {
            most = most.max(d.drop.x);
        }
        assert!(most > 1. && most < 1.06, "one small overshoot: {most}");
    }

    #[test]
    fn letters_come_in_one_after_another() {
        assert_eq!(letter_in(0., 0), 0.);
        assert!(letter_in(0.1, 0) > letter_in(0.1, 5));
        assert_eq!(letter_in(spelled(8), 7), 1.);
        assert!((swollen(3) - (CHECK + SUCCESS_WAIT)).abs() < 1e-6);
    }

    #[test]
    fn the_label_width_eases_to_a_new_label() {
        let mut w = LabelWidth::default();
        w.measure(80.);
        assert_eq!(w.now(), 80.);
        assert!(!w.step(1. / 60., false));
        w.measure(120.);
        assert_eq!(w.now(), 80.);
        w.step(0.1, false);
        let mid = w.now();
        assert!(mid > 100. && mid < 120., "fast at first: {mid}");
        while w.step(1. / 60., false) {}
        assert!((w.now() - 120.).abs() < 1e-3);
        // A new label while it moves starts from where it is.
        w.measure(60.);
        w.step(0.05, false);
        w.measure(90.);
        assert!(w.from < 120. && w.from > 60.);
    }
}

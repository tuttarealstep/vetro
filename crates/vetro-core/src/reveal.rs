//! An icon that opens into its word: the word comes in beside the icon, out of nothing, and the
//! button grows with it (`GlassReveal` with `keep` of the original).

use crate::accordion::bezier;

/// Seconds it takes to open or close, on `cubic-bezier(0.4,0,0.6,1)`.
pub const REVEAL_SECONDS: f32 = 0.32;

/// How open a word is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reveal {
    /// Linear progress, 0 closed to 1 open.
    pub t: f32,
}

impl Reveal {
    /// Advances towards open (`shown`) or closed. Returns `true` while it still moves.
    pub fn step(&mut self, shown: bool, dt: f32, reduced: bool) -> bool {
        let goal = if shown { 1. } else { 0. };
        self.t = if reduced { goal } else { self.t + (goal - self.t).clamp(-dt / REVEAL_SECONDS, dt / REVEAL_SECONDS) };
        self.t != goal
    }

    /// How open it shows: the word's share of its width, and its opacity.
    pub fn open(&self) -> f32 {
        bezier(0.4, 0., 0.6, 1., self.t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_opens_in_a_third_of_a_second_and_closes_again() {
        let mut r = Reveal::default();
        let mut frames = 0;
        while r.step(true, 1. / 60., false) {
            frames += 1;
        }
        assert!((18..=20).contains(&frames), "{frames} frames");
        assert_eq!(r.open(), 1.);
        r.step(false, 0.16, false);
        assert!(r.open() > 0.4 && r.open() < 0.6, "halfway: {}", r.open());
        assert!(!r.step(false, 1., true));
        assert_eq!(r.open(), 0.);
    }
}

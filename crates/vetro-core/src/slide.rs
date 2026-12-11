//! Slide to confirm (Liquid Glass UI's `GlassSlideToConfirm`): a track whose thumb is a liquid
//! glass lens. Drag it to the end to run one deliberate action; let go early and it springs
//! back. At rest the thumb is frosted white glass; held, it turns clear, swells and stretches
//! with its speed like a drop, and the fill trails it a little behind.

use crate::color::Rgb;
use crate::lens::{Bend, Lens, Refraction, Tune};
use crate::spring::{Spring, SpringConfig, springs};

/// The thumb is designed 80 units tall; the optics are scaled to the slider's 120-unit lens.
pub const UNITS: f32 = 80.;
pub const OPTICS: f32 = UNITS * 1.35 / 120.;
/// The lens swells evenly while it is held, so the thumb stays round.
pub const SWELL: f32 = 0.12;
/// Speed stretches the thumb along its travel: up to +20% wide, -12% tall.
pub const STRETCH_W: f32 = 0.2;
pub const STRETCH_H: f32 = 0.12;
/// The fill's tail follows the thumb about 90 ms behind and overshoots it by a hair as it lands.
pub const TAIL: SpringConfig = SpringConfig { omega: 17., zeta: 0.8 };
/// Once the action runs the track draws into the thumb at the end, and opens out of it again,
/// in one glide that does not rebound.
pub const DRAW: SpringConfig = SpringConfig { omega: 13.4, zeta: 1. };
/// The spinner shows once the track is this far drawn in; a success only once it is all in.
pub const SPIN_AT: f32 = 0.6;
pub const DRAWN: f32 = 0.99;
/// Opening again, the thumb waits at the end until the track is this close to open.
pub const REOPEN: f32 = 0.09;
/// The label's shimmer: a band of light crosses it from a quarter before to a quarter past it
/// every `SHIMMER_SECONDS`, reaching a quarter of its width to either side of its middle.
pub const SHIMMER_SECONDS: f32 = 2.;
pub const SHIMMER_REACH: f32 = 0.25;
/// The success colour comes over the glass.
pub const DISSOLVE: SpringConfig = SpringConfig { omega: 40., zeta: 1. };
/// A flick confirms too: let go moving forward at least this fast (px per s) past half the way.
pub const FLICK_SPEED: f32 = 600.;
pub const FLICK_FROM: f32 = 0.5;
/// The share of the way a thumb must pass before letting go confirms.
pub const THRESHOLD: f32 = 0.9;

/// Track height, thumb size and text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideMetrics {
    pub height: f32,
    pub thumb: f32,
    pub text: f32,
}

pub const SLIDE_SMALL: SlideMetrics = SlideMetrics { height: 40., thumb: 32., text: 13. };
pub const SLIDE_MEDIUM: SlideMetrics = SlideMetrics { height: 48., thumb: 40., text: 14. };
pub const SLIDE_LARGE: SlideMetrics = SlideMetrics { height: 56., thumb: 48., text: 15. };
pub const SLIDE_HUGE: SlideMetrics = SlideMetrics { height: 96., thumb: 88., text: 20. };

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where a slide is going: the thumb's goal and the end of its way (px), whether it is held,
/// whether the action runs (or has succeeded), and whether it succeeded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlideAim {
    pub goal: f32,
    pub end: f32,
    pub held: bool,
    pub running: bool,
    pub success: bool,
}

/// The thumb across frames, in px from its home.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlideMotion {
    pub x: Spring,
    pub press: Spring,
    pub tail: Spring,
    /// The success colour over the glass (0 to 1).
    pub dissolve: Spring,
    /// How far the track has drawn into the thumb (0 open, 1 a ring around it).
    pub collapse: Spring,
    /// How much the speed stretches the thumb now (0 to 1).
    pub stretch: f32,
}

impl SlideMotion {
    /// Advances by `dt` towards `aim`: the track draws in while the action runs, and a thumb
    /// sent home waits at the end until the track has opened. Returns `true` while anything moves.
    pub fn step(&mut self, aim: SlideAim, dt: f32, reduced: bool) -> bool {
        let SlideAim { goal, end, held, running, success } = aim;
        let goal = if !running && self.collapse.x > REOPEN { end } else { goal };
        if reduced {
            self.x.settle(goal);
            self.tail.settle(goal);
            self.press.settle(0.);
            self.collapse.settle(if running { 1. } else { 0. });
            self.dissolve.settle(if success { 1. } else { 0. });
            self.stretch = 0.;
            return false;
        }
        let drawing = self.collapse.step(if running { 1. } else { 0. }, DRAW, dt);
        let success = success && self.collapse.x > DRAWN;
        let before = self.x.x;
        let a = self.x.step(goal, if held { springs::DRAG } else { springs::SLIDE }, dt);
        let speed = if dt > 0. { (self.x.x - before) / dt } else { 0. };
        self.stretch += ((speed.abs() / 1500.).min(1.) - self.stretch) * (dt * 12.).min(1.);
        let b = self.tail.step(self.x.x, TAIL, dt);
        let c = self.press.step(if held || a { 1. } else { 0. }, springs::PRESS, dt);
        let d = self.dissolve.step(if success { 1. } else { 0. }, DISSOLVE, dt);
        a || b || c || d || drawing || self.stretch > 0.01
    }
}

/// The thumb's lens on a track `width` px wide of the given metrics, at `x` px from
/// its home. Returns the lens and where its canvas starts relative to the track.
pub fn thumb_lens(
    width: f32,
    metrics: SlideMetrics,
    m: &SlideMotion,
    color: Rgb,
    fill: Rgb,
    page: Rgb,
    window: (f32, f32),
) -> (Lens, (f32, f32)) {
    let (height, d) = (metrics.height, metrics.thumb);
    let pad = (height - d) / 2.;
    let p = m.press.x.clamp(-0.12, 1.15);
    let pc = m.press.x.clamp(0., 1.);
    let frost = 1. - pc;
    let pad_x = (d * 0.75 + 12.).round() + 16.;
    let pad_top = (d * 0.3 + 6.).round();
    let pad_bottom = (d * 1.1 + 8.).round();
    let s = m.stretch.clamp(0., 1.);
    let dissolve = m.dissolve.x.clamp(0., 1.);
    let lens = Lens {
        width: width + 2. * pad_x,
        height: height + pad_top + pad_bottom,
        unit: d / UNITS,
        cx: pad_x + pad + m.x.x + d / 2.,
        cy: pad_top + height / 2.,
        hx: d / 2. * (1. + SWELL * p) * (1. + STRETCH_W * s),
        hy: d / 2. * (1. + SWELL * p) * (1. - STRETCH_H * s),
        corners: [999.; 4],
        body_x: 0.,
        droplet: None,
        droplets: vec![],
        blob: None,
        nears: vec![],
        bevel: lerp(UNITS * 0.42, 62. * OPTICS, pc),
        band: None,
        shadow: 0.12 * lerp(0.55, 1., pc),
        shadow_softness: 34. * OPTICS * lerp(0.6, 1., pc),
        shadow_offset: 22. * OPTICS * lerp(0.5, 1., pc),
        shadow_flush: false,
        strength: 1.,
        color: color.mix(fill, dissolve),
        surface: page,
        edge_clear: 0.,
        border: None,
        border_alpha: 1.,
        border_width: 1.,
        outline: None,
        refraction: Some(Refraction {
            bend: Bend::Edge {
                refract: lerp(6., 37., pc) * OPTICS * lerp(0.06, 1., pc),
                magnify: 0.12 * pc,
                blur_center: lerp(0.35, 4., frost),
                blur_edge: lerp(2.2, 4., frost),
            },
            dispersion: 0.12 * pc,
            frost: frost.max(dissolve),
            blur: 0.,
            blur_mix: 1.,
        }),
        reflection: Some(d),
        tune: Tune::default(),
        light_angle: -std::f32::consts::FRAC_PI_2,
        light_mix: 0.,
        glow: None,
        light: None,
        window,
    };
    (lens, (pad_x, pad_top))
}

/// How lit the letter at `at` (0 to 1 across the label) is by the shimmer `t` s in.
pub fn shimmer(at: f32, t: f32) -> f32 {
    let centre = -SHIMMER_REACH + (1. + 2. * SHIMMER_REACH) * (t / SHIMMER_SECONDS).fract();
    (1. - (at - centre).abs() / SHIMMER_REACH).max(0.)
}

/// Whether letting go at `way` (0 to 1 of the travel), moving at `speed` px per s, confirms.
pub fn confirms(way: f32, speed: f32, threshold: f32) -> bool {
    way >= threshold || (way >= FLICK_FROM && speed >= FLICK_SPEED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumb_let_go_early_springs_home() {
        let mut m = SlideMotion::default();
        for _ in 0..30 {
            m.step(SlideAim { goal: 200., end: 300., held: true, running: false, success: false }, 1. / 60., false);
        }
        assert!(m.x.x > 190. && m.press.x > 0.8, "held, it follows and turns clear");
        assert!(m.tail.x < m.x.x + 5.);
        while m.step(SlideAim { goal: 0., end: 300., held: false, running: false, success: false }, 1. / 60., false) {}
        assert!(m.x.x.abs() < 0.5 && m.press.x.abs() < 0.01, "home and frosted");
    }

    #[test]
    fn the_end_or_a_flick_confirms() {
        assert!(confirms(0.95, 0., THRESHOLD));
        assert!(!confirms(0.6, 100., THRESHOLD));
        assert!(confirms(0.6, 900., THRESHOLD));
        assert!(!confirms(0.3, 2000., THRESHOLD));
    }

    #[test]
    fn the_track_draws_in_and_the_thumb_waits_for_it_to_open() {
        let mut m = SlideMotion::default();
        m.x.settle(300.);
        m.tail.settle(300.);
        let mut frames = 0;
        while m.step(SlideAim { goal: 300., end: 300., held: false, running: true, success: true }, 1. / 60., false) {
            frames += 1;
            assert!(frames < 600);
        }
        assert!(m.collapse.x > DRAWN && m.dissolve.x > 0.99, "drawn in, then the success colour");
        // It fails: the track opens first, then the thumb goes home.
        m.step(SlideAim { goal: 0., end: 300., held: false, running: false, success: false }, 1. / 60., false);
        assert!(m.x.x > 299., "still at the end while the track opens");
        while m.step(SlideAim { goal: 0., end: 300., held: false, running: false, success: false }, 1. / 60., false) {}
        assert!(m.x.x.abs() < 0.5 && m.collapse.x < 0.01);
    }

    #[test]
    fn the_shimmer_crosses_the_label() {
        assert!(shimmer(0.5, 1.) > 0.99, "half way through, the band is on the middle");
        assert_eq!(shimmer(0.9, 1.), 0.);
        assert!(shimmer(0.9, 1.6) > 0.5);
    }

    #[test]
    fn speed_stretches_the_thumb() {
        let mut m = SlideMotion::default();
        m.step(SlideAim { goal: 240., end: 300., held: true, running: false, success: false }, 1. / 60., false);
        m.step(SlideAim { goal: 240., end: 300., held: true, running: false, success: false }, 1. / 60., false);
        let (lens, _) = thumb_lens(320., SLIDE_MEDIUM, &m, Rgb::WHITE, Rgb::BLACK, Rgb::WHITE, (800., 600.));
        assert!(lens.hx > lens.hy, "wider than tall while it moves: {} {}", lens.hx, lens.hy);
    }
}

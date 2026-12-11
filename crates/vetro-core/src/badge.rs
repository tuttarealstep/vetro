//! The badge (Liquid Glass UI's `GlassBadge`): a small drop of tinted glass with its label
//! flowing through it ("New ▪ New ▪ …"). The words run beneath the glass, so the rim bends
//! them as they pass. Hovered, the flow speeds up; with reduced motion the label stands still
//! in the middle.

use crate::color::Rgb;
use crate::lens::{Bend, DESIGN_HEIGHT, Lens, Refraction, Tune};

/// The badge's lens is designed as an option of the tabs: 80 units tall.
pub const UNITS: f32 = 80.;
pub const OPTICS: f32 = UNITS * 1.35 / DESIGN_HEIGHT;
/// Loops per second at rest, and how much faster when hovered.
pub const SPEED: f32 = 0.4;
pub const HOVER_SPEED: f32 = 3.5;
/// How fast the flow eases to its new speed, per second.
pub const HOVER_ACCEL: f32 = 1.6;
/// Opacity of the badge's colour over what is behind it.
pub const TINT: f32 = 0.82;
/// 22 px tall, 64 px wide.
pub const HEIGHT: f32 = 22.;
pub const WIDTH: f32 = 64.;
/// Space after each label, and the separator square.
pub const GAP: f32 = 12.;
pub const DOT: f32 = 4.;

/// The flow of the label across frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeMotion {
    /// How many labels have gone by.
    pub offset: f32,
    pub rate: f32,
}

impl Default for BadgeMotion {
    fn default() -> Self {
        Self { offset: 0., rate: 1. }
    }
}

impl BadgeMotion {
    pub fn step(&mut self, dt: f32, speed: f32, hovered: bool) {
        let target = if hovered { HOVER_SPEED } else { 1. };
        self.rate += (target - self.rate) * (dt * HOVER_ACCEL).min(1.);
        self.offset = (self.offset + dt * speed * self.rate).rem_euclid(1.);
    }

    /// Where each label starts (left edge of its text, px from the badge's left), for a label
    /// `label` px wide in a badge `width` px wide. The separator sits `GAP / 2` before each.
    pub fn starts(&self, label: f32, width: f32) -> Vec<f32> {
        let tw = label + GAP;
        let mut x = -(self.offset * tw) - tw;
        let mut out = Vec::new();
        while x < width + tw {
            out.push(x + GAP / 2.);
            x += tw;
        }
        out
    }
}

/// The badge's glass for a badge `size` px, in a window `window` px; returns the lens and where
/// its canvas starts relative to the badge (pad left, pad top). `tint` above a clear button's
/// 0.6 mirrors nothing at the rim.
pub fn badge_lens(size: (f32, f32), tint: f32, page: Rgb, window: (f32, f32)) -> (Lens, (f32, f32)) {
    let (w, h) = size;
    let pad_x = 6.;
    let pad_top = 8.;
    let pad_bottom = (h * 0.9 + 6.).round();
    let lens = Lens {
        width: w + 2. * pad_x,
        height: h + pad_top + pad_bottom,
        unit: h / UNITS,
        cx: pad_x + w / 2.,
        cy: pad_top + h / 2.,
        hx: w / 2.,
        hy: h / 2.,
        corners: [999.; 4],
        body_x: 0.,
        droplet: None,
        droplets: vec![],
        blob: None,
        nears: vec![],
        bevel: UNITS * 0.42,
        band: None,
        shadow: 0.1,
        shadow_softness: 30. * OPTICS,
        shadow_offset: 12. * OPTICS,
        shadow_flush: false,
        strength: 1.,
        color: page,
        surface: page,
        edge_clear: 0.,
        border: None,
        border_alpha: 1.,
        border_width: 1.,
        outline: None,
        refraction: Some(Refraction {
            bend: Bend::Edge { refract: 22. * OPTICS, magnify: 0.1, blur_center: 0., blur_edge: 2.2 },
            dispersion: 0.12,
            frost: 0.,
            blur: 0.,
            blur_mix: 1.,
        }),
        reflection: (tint <= 0.6).then_some(h),
        tune: Tune::default(),
        light_angle: -std::f32::consts::FRAC_PI_2,
        light_mix: 0.,
        glow: None,
        light: None,
        window,
    };
    (lens, (pad_x, pad_top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_flows_and_speeds_up_when_hovered() {
        let mut m = BadgeMotion::default();
        m.step(0.5, SPEED, false);
        assert!((m.offset - 0.2).abs() < 1e-4);
        let calm = m.offset;
        for _ in 0..60 {
            m.step(1. / 60., SPEED, true);
        }
        assert!(m.rate > 2., "eases towards the hover speed: {}", m.rate);
        assert!(m.offset != calm);
    }

    #[test]
    fn labels_cover_the_badge() {
        let m = BadgeMotion { offset: 0.5, rate: 1. };
        let starts = m.starts(30., 64.);
        assert!(starts[0] < 0., "one starts before the left edge");
        assert!(*starts.last().unwrap() + 30. > 64., "one ends after the right edge");
        assert!(starts.windows(2).all(|p| (p[1] - p[0] - 42.).abs() < 1e-4));
    }

    #[test]
    fn a_coloured_badge_mirrors_nothing() {
        let (lens, _) = badge_lens((WIDTH, HEIGHT), TINT, Rgb::WHITE, (800., 600.));
        assert_eq!(lens.reflection, None);
        let (clear, _) = badge_lens((WIDTH, HEIGHT), 0.4, Rgb::WHITE, (800., 600.));
        assert_eq!(clear.reflection, Some(HEIGHT));
    }
}

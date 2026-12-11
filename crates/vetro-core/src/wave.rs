//! The wave a page turns behind (Sweep): where its front, its colour, its edges and its particles
//! are at each moment, all of it a pure function of one progress number.
//!
//! Distortion Waves 0.1.0 by Jakub Antalik (libraries.dev/waves, MIT), `model.ts`, as Liquid
//! Glass UI takes it whole in `glass-wave-model.ts` (MIT). Ported line for line; only the names
//! are Rust's. Lengths are in points (CSS px), times in seconds.
//!
//! MIT License. Copyright (c) 2026 Jakub Antalik.
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software
//! and associated documentation files (the "Software"), to deal in the Software without
//! restriction, including without limitation the rights to use, copy, modify, merge, publish,
//! distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
//! Software is furnished to do so, subject to the following conditions: The above copyright
//! notice and this permission notice shall be included in all copies or substantial portions of
//! the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
//! PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
//! LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
//! OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
//! DEALINGS IN THE SOFTWARE.

use std::f32::consts::PI;

/// Which way the wave goes: up from the bottom, across from the left, or a ring from a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveType {
    Vertical,
    Horizontal,
    Center,
}

/// A colour, 0–255 a channel.
pub type Rgb255 = [f32; 3];

/// The wave's colours: the ones it runs through, the fringe ahead of the front and the one
/// trailing behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub colors: Vec<Rgb255>,
    pub ahead: Rgb255,
    pub behind: Rgb255,
}

impl Palette {
    pub fn colorful() -> Self {
        Self {
            colors: vec![
                [255., 201., 21.],
                [126., 196., 255.],
                [180., 40., 230.],
                [235., 100., 160.],
                [255., 176., 122.],
                [154., 160., 255.],
                [127., 217., 238.],
            ],
            ahead: [255., 122., 182.],
            behind: [90., 190., 255.],
        }
    }

    pub fn green() -> Self {
        Self {
            colors: vec![
                [53., 186., 0.],
                [140., 235., 90.],
                [0., 196., 110.],
                [190., 250., 130.],
                [40., 160., 60.],
                [110., 225., 160.],
                [90., 210., 40.],
            ],
            ahead: [196., 255., 120.],
            behind: [0., 150., 70.],
        }
    }
}

/// Every number of a wave (DistortionWaveStyle).
#[derive(Clone, Debug, PartialEq)]
pub struct WaveStyle {
    pub kind: WaveType,
    // Timing
    pub anticipation: f32,
    pub travel: f32,
    pub launch_gap: f32,
    pub linger: f32,
    pub rim_fade: f32,
    pub return_speed: f32,
    // Gravity
    pub pull: f32,
    pub inhale: f32,
    pub gather_glow: f32,
    pub gather_dots: f32,
    // Swell
    pub amplitude: f32,
    pub lens_width: f32,
    pub aberration: f32,
    pub swell: f32,
    // Progressive blur
    pub blur: f32,
    pub blur_ahead: f32,
    pub blur_behind: f32,
    // Colour on the front
    pub lead: f32,
    pub tail: f32,
    pub strength: f32,
    // Colour on the edges
    pub rim_width: f32,
    pub rim_unevenness: f32,
    pub rim_strength: f32,
    pub rim_softness: f32,
    pub corner_radius: f32,
    pub rim_pulse: f32,
    pub hairline_width: f32,
    pub hairline_opacity: f32,
    pub hairline_white: f32,
    pub hairline_linger: f32,
    pub hairline_fade: f32,
    // Touch
    pub orientation: f32,
    // Particles
    pub particle_count: f32,
    pub particle_size: f32,
    pub particle_reach: f32,
    pub particle_flight: f32,
    pub particle_gap: f32,
    pub particle_life: f32,
    pub particle_spread: f32,
    pub palette: Palette,
}

impl WaveStyle {
    /// The tuned defaults for a type (DistortionWaveStyle(type:)).
    pub fn new(kind: WaveType) -> Self {
        let base = Self {
            kind,
            anticipation: 0.5,
            travel: 2.28,
            launch_gap: 0.,
            linger: -0.35,
            rim_fade: 3.03,
            return_speed: 1.45,
            pull: 24.,
            inhale: 56.,
            gather_glow: 0.33,
            gather_dots: 1.,
            amplitude: 34.,
            lens_width: 150.,
            aberration: 0.78,
            swell: 22.,
            blur: 18.,
            blur_ahead: 90.,
            blur_behind: 240.,
            lead: 130.,
            tail: 300.,
            strength: 0.92,
            rim_width: 14.,
            rim_unevenness: 1.,
            rim_strength: 0.82,
            rim_softness: 343.,
            corner_radius: 62.,
            rim_pulse: 0.6,
            hairline_width: 1.5,
            hairline_opacity: 0.9,
            hairline_white: 0.95,
            hairline_linger: 0.47,
            hairline_fade: 3.,
            orientation: 0.5,
            particle_count: 64.,
            particle_size: 1.8,
            particle_reach: 150.,
            particle_flight: 30.,
            particle_gap: 24.,
            particle_life: 2.19,
            particle_spread: 1.,
            palette: Palette::colorful(),
        };
        if kind != WaveType::Center {
            return base;
        }
        Self {
            anticipation: 0.25,
            travel: 3.43,
            rim_fade: 2.51,
            hairline_linger: 0.96,
            strength: 0.6,
            rim_strength: 0.6,
            aberration: 0.,
            gather_glow: 0.,
            gather_dots: 0.,
            particle_count: 89.,
            particle_life: 3.93,
            particle_spread: 0.64,
            palette: Palette::green(),
            corner_radius: 48.,
            pull: 14.4,
            inhale: 33.6,
            amplitude: 20.4,
            lens_width: 90.,
            swell: 13.2,
            blur: 10.8,
            blur_ahead: 54.,
            blur_behind: 144.,
            lead: 78.,
            tail: 180.,
            rim_softness: 205.8,
            particle_reach: 90.,
            particle_flight: 18.,
            particle_gap: 11.,
            ..base
        }
    }

    /// Seconds for the whole of it, by when the swell has settled, the edges have cleared and the
    /// last dot has faded.
    pub fn duration(&self) -> f32 {
        self.anticipation
            + (self.travel * 0.6)
                .max(self.linger + self.rim_fade)
                .max(self.linger + self.hairline_linger + self.hairline_fade)
                .max(self.particle_life)
    }
}

/// CSS cubic-bezier(), solved by halving as the Swift easing does.
pub fn bezier_ease(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let b = |s: f32, a: f32, c: f32| {
        let r = 1. - s;
        3. * r * r * s * a + 3. * r * s * s * c + s * s * s
    };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let s = (lo + hi) / 2.;
        if b(s, x1, x2) < x { lo = s } else { hi = s }
    }
    b((lo + hi) / 2., y1, y2)
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A box, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaveRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Where the front is at one moment (WaveFront).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Front {
    pub ox: f32,
    pub oy: f32,
    pub tilt: f32,
    pub spine: f32,
    pub radius: f32,
    pub moved: f32,
    pub squash: f32,
    pub time: f32,
    pub energy: f32,
    pub swell: f32,
    pub width: f32,
    pub height: f32,
    pub gravity: f32,
    pub glow: f32,
    pub clear_radius: f32,
    pub hair_clear_radius: f32,
    pub rim: f32,
    pub sparkle: f32,
    pub flying: f32,
    pub launched: bool,
    pub has_cleared: bool,
    pub ring: bool,
    pub sideways: bool,
    pub hold: f32,
}

/// How far behind the front the new screen has taken over entirely (pt).
pub const COVER_ZONE: f32 = 60.;
const ARC_SQUASH: f32 = 1.4;
const RELEASE: f32 = 0.22;
const GATHERED_GLOW: f32 = 0.5;
const OVERSHOOT: f32 = 100.;
const MAX_TILT: f32 = 0.45;
const SETTLE_START: f32 = 0.2;
const SETTLE_END: f32 = 0.55;

/// Where the wave is at `progress`, 0–1 of its duration, leaving `source` in an area `width` ×
/// `height` (WaveFront.init).
pub fn wave_front(progress: f32, source: WaveRect, width: f32, height: f32, style: &WaveStyle, focus: Option<(f32, f32)>) -> Front {
    let dur = style.duration();
    let t = progress.clamp(0., 1.) * dur;
    let since_launch = t - style.anticipation;
    let gathered = smooth(0., style.anticipation.max(0.001), t);
    let x = (since_launch / style.travel).clamp(0., 1.);
    let moved = bezier_ease(0.22, 1., 0.36, 1., x);

    let ring = style.kind == WaveType::Center;
    let sideways = style.kind == WaveType::Horizontal;
    let full_squash = if ring { 1. } else { ARC_SQUASH };
    let mid_x = source.x + source.w / 2.;
    let mid_y = source.y + source.h / 2.;
    let start_radius = source.w.min(source.h) / 2.;
    let length = if sideways { source.h } else { source.w };
    let start_spine = if ring { 0. } else { (length / 2. - start_radius).max(0.) };
    let turned = if sideways { PI / 2. } else { 0. };
    let (ax, ay) = (turned.cos(), turned.sin());

    let mut lean = 0.;
    if let (false, Some((fx, fy))) = (ring, focus) {
        let off = if sideways { fy - mid_y } else { fx - mid_x };
        lean = (off / (length / 2.).max(1.)).clamp(-1., 1.);
    }
    let full_shift = lean * length / 2. * style.orientation;
    let full_lean = lean * style.orientation * MAX_TILT;
    let full_tilt = turned + full_lean;
    let opening = smooth(0., 0.45, moved);

    let (cs, sn) = (full_tilt.cos(), full_tilt.sin());
    let mut reach = 0f32;
    // The four corners of the area.
    for i in 0..4 {
        let dx = if i & 1 != 0 { width } else { 0. } - mid_x - full_shift * ax;
        let dy = if i & 2 != 0 { height } else { 0. } - mid_y - full_shift * ay;
        reach = reach.max(((cs * dx + sn * dy) * full_squash).hypot(-sn * dx + cs * dy));
    }
    let crossed = reach + (style.swell + COVER_ZONE) * full_squash;
    let settling = 1. - smooth(SETTLE_START, SETTLE_END, x);
    let launch_radius = start_radius + style.launch_gap.max(0.);
    let radius = if since_launch < 0. {
        launch_radius + style.inhale * (1. - gathered)
    } else {
        launch_radius + (crossed + OVERSHOOT - launch_radius) * moved
    };
    let gathered_glow = (GATHERED_GLOW * style.gather_glow.max(0.)).min(1.);
    let clear_start = start_radius - style.rim_softness;
    let clear_end = reach + (style.rim_softness + style.swell) * full_squash;
    let rim_ease = |v: f32| bezier_ease(0.42, 0., 0.58, 1., v);
    // The lean toward the press is in place as the front leaves the source: it turns in over the
    // first tenth of the move, not while the front opens.
    let facing = smooth(0., 0.1, moved);
    Front {
        ox: mid_x + full_shift * facing * ax,
        oy: mid_y + full_shift * facing * ay,
        tilt: turned + full_lean * facing,
        spine: start_spine * (1. - opening),
        radius,
        moved,
        squash: 1. + (full_squash - 1.) * smooth(0., 0.5, moved),
        time: t,
        energy: smooth(0., 0.05, x) * settling,
        swell: style.swell * smooth(0., 0.3, moved),
        width,
        height,
        gravity: style.pull * gathered * (1. - smooth(0., RELEASE, since_launch)),
        glow: if since_launch < 0. {
            gathered_glow * gathered
        } else {
            (gathered_glow + (1. - gathered_glow) * smooth(0., 0.07, x)) * settling
        },
        clear_radius: clear_start + (clear_end - clear_start) * rim_ease((since_launch - style.linger) / style.rim_fade.max(0.01)),
        hair_clear_radius: clear_start
            + (clear_end - clear_start) * rim_ease((since_launch - style.linger - style.hairline_linger) / style.hairline_fade.max(0.01)),
        rim: style.rim_strength * smooth(0., 0.1, x) * (1. - smooth(0.9, 1., t / dur)),
        sparkle: smooth(0., style.anticipation.max(0.001) * 0.35, t),
        flying: since_launch.max(0.),
        launched: since_launch > 0.,
        has_cleared: radius > crossed,
        ring,
        sideways,
        hold: if ring { start_radius } else { 0. },
    }
}

/// The lumps on the edges (WaveRim.lumps).
pub const LUMPS: usize = 7;

fn lump_hash(i: f32, a: f32, b: f32) -> f32 {
    let v = (i * a + b).sin() * 43758.547;
    v - v.floor()
}

/// The lumps on the edges: centre, length and depth of each, worked out once a frame.
pub fn rim_lumps(time: f32, width: f32, height: f32, corner_radius: f32, pulse: f32) -> [[f32; 3]; LUMPS] {
    let ex = (width / 2. - corner_radius).max(0.);
    let ey = (height / 2. - corner_radius).max(0.);
    let perimeter = 4. * (ex + ey + 0.5 * PI * corner_radius);
    let mut out = [[0.; 3]; LUMPS];
    for (i, lump) in out.iter_mut().enumerate() {
        let fi = i as f32;
        let a = lump_hash(fi, 12.9898, 1.3);
        let b = lump_hash(fi, 78.233, 4.1);
        let c = lump_hash(fi, 39.425, 2.7);
        let centre = perimeter * (fi + 0.35 * a) / LUMPS as f32 + time * (-22. + 44. * b) * (1. + 2. * pulse);
        let length = perimeter / LUMPS as f32 * (0.2 + 0.25 * c);
        let breath = (0.25 + 0.3 * pulse) * (time * (1.1 + 1.2 * a) * (1. + pulse) + fi * 2.4).sin();
        *lump = [centre, length, (0.2 + 2.6 * b) * (1. + breath)];
    }
    out
}

const FAN: f32 = 0.22;
const BOW: f32 = 0.3;

fn p_hash(i: f32, n: f32, salt: f32) -> f32 {
    let v = (i * 12.9898 + n * 78.233 + salt * 37.719).sin() * 43758.547;
    v - v.floor()
}

/// One of the specks thrown ahead of the front (WaveParticle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub index: f32,
    pub column: f32,
    pub heading: f32,
    pub pace: f32,
    pub drift: f32,
    pub sway: f32,
    pub sway_rate: f32,
    pub twinkle_rate: f32,
    pub phase: f32,
    pub life: f32,
    pub size: f32,
    pub brightness: f32,
    pub hop: f32,
    pub hop_offset: f32,
}

pub fn make_particles(style: &WaveStyle) -> Vec<Particle> {
    (0..style.particle_count.round() as usize)
        .map(|k| {
            let i = (k + 1) as f32;
            // (In f64, as JavaScript's numbers: the fraction of i × step needs every digit.)
            let scatter = |step: f64| ((i as f64 * step) % 1.) as f32;
            let small = scatter(0.5497004779);
            Particle {
                index: i,
                column: (scatter(0.7548776662) * 2. - 1.) * 0.92,
                heading: scatter(0.7548776662) * 2. * PI,
                pace: 0.35 + 0.72 * scatter(0.8191725134).sqrt(),
                drift: 15. + 50. * scatter(0.6710436067),
                sway: 3. + 11. * scatter(0.4142135624),
                sway_rate: 2.5 + 3.5 * scatter(0.7320508076),
                twinkle_rate: 8. + 12. * scatter(0.2360679775),
                phase: scatter(0.6180339887) * 2. * PI,
                life: style.particle_life * (0.4 + 0.6 * scatter(0.6457513111)),
                size: style.particle_size * (0.55 + 0.45 * small * small),
                brightness: 0.3 + 0.7 * scatter(0.6055512755),
                hop: 0.16 + 0.14 * scatter(0.1231056256),
                hop_offset: scatter(0.472135955),
            }
        })
        .collect()
}

/// A particle's place (pt) and opacity at this point of the wave.
pub fn particle_at(p: &Particle, front: &Front, source: WaveRect, style: &WaveStyle) -> (f32, f32, f32) {
    let twinkle = 0.5 + 0.5 * (front.time * p.twinkle_rate + p.phase).sin();
    let glint = p.brightness * (0.7 + 0.3 * twinkle);
    let spread = style.particle_spread.clamp(0., 1.);
    let mid_x = source.x + source.w / 2.;
    let mid_y = source.y + source.h / 2.;
    if !front.launched {
        let hops = front.time / p.hop + p.hop_offset;
        let count = hops.floor();
        let along = hops - count;
        let hopping = smooth(0., 0.25, along) * (1. - smooth(0.55, 1., along));
        let ending = 1. - smooth(style.anticipation * 0.75, style.anticipation, front.time);
        let a = front.sparkle * hopping * ending * glint * style.gather_dots;
        if front.ring {
            let angle = p_hash(p.index, count, 1.) * 2. * PI;
            let nearest = source.w.min(source.h) / 2. + style.particle_gap + style.particle_flight;
            let away = nearest + (style.particle_reach - nearest).max(0.) * p_hash(p.index, count, 2.);
            let d = away - style.particle_flight * along * along;
            return (mid_x + angle.cos() * d, mid_y + angle.sin() * d, a);
        }
        let half = if front.sideways { source.h } else { source.w } / 2.;
        let face = if front.sideways { source.w } else { source.h } / 2.;
        let x = (p_hash(p.index, count, 1.) * 2. - 1.) * (half + 24.);
        let nearest = style.particle_gap + style.particle_flight;
        let away = nearest + (style.particle_reach - nearest).max(0.) * p_hash(p.index, count, 2.);
        let corner = source.w.min(source.h) / 2.;
        let far = face + away;
        let landing = x.clamp(-half + corner, (half - corner).max(-half + corner));
        let (start_x, start_y) = if front.sideways { (mid_x + far, mid_y + x) } else { (mid_x + x, mid_y - far) };
        let dx = if front.sideways { mid_x + face } else { mid_x + landing } - start_x;
        let dy = if front.sideways { mid_y + landing } else { mid_y - face } - start_y;
        let len = dx.hypot(dy).max(1.);
        let travelled = style.particle_flight * along * along;
        return (start_x + dx / len * travelled, start_y + dy / len * travelled, a);
    }
    let burning = 1. - smooth(p.life * 0.55, p.life, front.flying);
    let a = burning * glint;
    let swaying = p.sway * (p.sway_rate * front.flying + p.phase).sin() * (front.flying / 0.25).min(1.);
    if front.ring {
        let edge = source.w.min(source.h) / 2.;
        let d = edge + ((front.radius - edge) * p.pace + p.drift * front.flying) * spread;
        let (dx, dy) = (p.heading.cos(), p.heading.sin());
        return (front.ox + dx * d - dy * swaying, front.oy + dy * d + dx * swaying, a);
    }
    let start = source.w.min(source.h) / 2.;
    let widening = 1. + FAN * front.moved * p.pace * spread;
    let xx = p.column * if front.sideways { source.h } else { source.w } / 2. * widening + swaying;
    let h = (start + (front.radius - start) * p.pace * spread) * (1. - BOW * p.column * p.column) + p.drift * front.flying * spread;
    let (cs, sn) = (front.tilt.cos(), front.tilt.sin());
    (front.ox + cs * xx + sn * h, front.oy + sn * xx - cs * h, a)
}

/// A colour (0–255) in Oklab.
pub fn oklab(c: Rgb255) -> [f32; 3] {
    let lin = |v: f32| {
        let x = v / 255.;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let l = (0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171885 * g + 0.6299787 * b).cbrt();
    [
        0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_and_their_duration() {
        let side = WaveStyle::new(WaveType::Vertical);
        // anticipation + max(travel × 0.6, linger + rimFade, linger + hairlineLinger + hairlineFade, particleLife)
        assert!((side.duration() - (0.5 + 3.12)).abs() < 1e-5, "{}", side.duration());
        let ring = WaveStyle::new(WaveType::Center);
        assert!((ring.duration() - (0.25 + 3.93)).abs() < 1e-5, "{}", ring.duration());
        assert_eq!(ring.palette, Palette::green());
    }

    #[test]
    fn the_front_curve_is_css_ease_out_quint_like() {
        assert_eq!(bezier_ease(0.22, 1., 0.36, 1., 0.), 0.);
        assert!(bezier_ease(0.22, 1., 0.36, 1., 0.5) > 0.9);
        assert!((bezier_ease(0.42, 0., 0.58, 1., 0.5) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn a_ring_opens_from_its_source_and_clears_the_screen() {
        let mut style = WaveStyle::new(WaveType::Center);
        style.anticipation = 0.;
        let src = WaveRect { x: 180., y: 400., w: 40., h: 40. };
        let start = wave_front(0., src, 400., 800., &style, None);
        assert!(start.ring && (start.radius - 20.).abs() < 1e-3 && !start.launched);
        let mid = wave_front(0.2, src, 400., 800., &style, None);
        assert!(mid.launched && mid.radius > 200. && mid.energy > 0.5 && mid.glow > 0.5, "{mid:?}");
        let late = wave_front(0.9, src, 400., 800., &style, None);
        assert!(late.has_cleared && late.energy == 0.);
    }

    #[test]
    fn particles_fly_out_ahead_and_burn_out() {
        let mut style = WaveStyle::new(WaveType::Vertical);
        style.anticipation = 0.;
        style.gather_dots = 0.;
        let ps = make_particles(&style);
        assert_eq!(ps.len(), 64);
        let src = WaveRect { x: 100., y: 780., w: 200., h: 40. };
        let f = wave_front(0.1, src, 400., 800., &style, None);
        let lit = ps.iter().filter(|p| particle_at(p, &f, src, &style).2 > 0.01).count();
        assert!(lit > 30, "{lit}");
        let end = wave_front(1., src, 400., 800., &style, None);
        assert!(ps.iter().all(|p| particle_at(p, &end, src, &style).2 < 0.01));
    }

    #[test]
    fn oklab_of_white_is_one() {
        let w = oklab([255., 255., 255.]);
        assert!((w[0] - 1.).abs() < 1e-3 && w[1].abs() < 1e-3 && w[2].abs() < 1e-3);
    }
}

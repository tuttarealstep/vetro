//! The lens of a segmented control (Liquid Glass UI's `GlassLens`, behind `GlassTabs`): when the
//! selection changes the flat highlight leaves the old option, swells into clear glass that
//! bends and magnifies the options it passes, and settles into the flat highlight again. Held,
//! it opens in place; dragged, it follows the pointer and selects where it is let go.
//!
//! Boxes are in logical px from the container's top left corner.

use crate::color::Rgb;
use crate::lens::{Bend, DESIGN_HEIGHT, Lens, Refraction, Tune};
use crate::spring::{Spring, springs};

/// One option is designed 80 units tall; the optics are scaled to the slider's 120-unit lens.
pub const OPTION_UNITS: f32 = 80.;
pub const OPTICS: f32 = OPTION_UNITS * 1.35 / DESIGN_HEIGHT;
/// The lens swells while it travels: width +12%, height +35%.
pub const TRAVEL_W: f32 = 0.12;
pub const TRAVEL_H: f32 = 0.35;

/// An option's centre and size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TabBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The option nearest to a point, along the control's axis first.
pub fn nearest_tab(boxes: &[TabBox], x: f32, y: f32, vertical: bool) -> Option<usize> {
    let score = |b: &TabBox| if vertical { (b.y - y).abs() + (b.x - x).abs() * 4. } else { (b.x - x).abs() + (b.y - y).abs() * 4. };
    (0..boxes.len()).min_by(|&a, &b| score(&boxes[a]).total_cmp(&score(&boxes[b])))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The lens of a segmented control across frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TabsMotion {
    x: Spring,
    y: Spring,
    w: Spring,
    h: Spring,
    pub press: Spring,
    /// The option it rests on.
    pub target: Option<TabBox>,
    /// Visible: travelling, held or dragged. At rest the flat highlight shows instead.
    pub active: bool,
    pub pressed: bool,
    /// While dragged: the pointer, in the container's px.
    pub drag: Option<(f32, f32)>,
    pub vertical: bool,
}

impl TabsMotion {
    fn place(&mut self, b: TabBox) {
        self.x = Spring::at(b.x);
        self.y = Spring::at(b.y);
        self.w = Spring::at(b.w);
        self.h = Spring::at(b.h);
    }

    /// The selection is now on `next`. With `slide` the lens travels there from where it was;
    /// without, it is there at once (a key, reduced motion, the first frame).
    pub fn select(&mut self, next: TabBox, slide: bool) {
        match self.target {
            Some(old) if slide => {
                if !self.active {
                    self.place(old);
                    self.active = true;
                }
            }
            _ => {
                if !self.pressed {
                    self.stop();
                }
                self.place(next);
            }
        }
        self.target = Some(next);
    }

    /// A press on the selected option: the lens opens in place.
    pub fn open(&mut self) {
        if let (false, Some(target)) = (self.active, self.target) {
            self.place(target);
            self.active = true;
        }
        self.pressed = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.press = Spring::default();
        if let Some(target) = self.target {
            self.place(target);
        }
    }

    /// Whether the lens is clear glass now (travelling or held): the selected label reads as
    /// the others under it.
    pub fn open_now(&self) -> bool {
        self.active && self.press.x > 0.02
    }

    /// Advances the lens among `boxes`. Returns `true` while it still moves.
    pub fn step(&mut self, boxes: &[TabBox], dt: f32, reduced: bool) -> bool {
        let Some(target) = self.target else { return false };
        if !self.active {
            return false;
        }
        if reduced {
            self.stop();
            return false;
        }
        let mut goal = target;
        if let Some((px, py)) = self.drag
            && let Some(i) = nearest_tab(boxes, px, py, self.vertical)
        {
            let near = boxes[i];
            let span = |f: fn(&TabBox) -> f32| {
                let v: Vec<f32> = boxes.iter().map(f).collect();
                (v.iter().copied().fold(f32::INFINITY, f32::min), v.iter().copied().fold(f32::NEG_INFINITY, f32::max))
            };
            goal = if self.vertical {
                let (lo, hi) = span(|b| b.y);
                TabBox { y: py.clamp(lo, hi), ..near }
            } else {
                let (lo, hi) = span(|b| b.x);
                TabBox { x: px.clamp(lo, hi), ..near }
            };
        }
        let dragging = self.drag.is_some();
        let spring = if dragging { springs::DRAG } else { springs::SLIDE };
        let a = self.x.step(goal.x, spring, dt);
        let b = self.y.step(goal.y, spring, dt);
        let c = self.w.step(goal.w, spring, dt);
        let d = self.h.step(goal.h, spring, dt);
        // Clear until it is within 6% of an option's size from its goal.
        let far = (self.x.x - goal.x).hypot(self.y.x - goal.y);
        let travelling = !dragging && far > if self.vertical { target.h } else { target.w } * 0.06;
        let open = self.pressed || travelling;
        let e = self.press.step(if open { 1. } else { 0. }, springs::PRESS, dt);
        let moving = a || b || c || d || e;
        if !moving && !self.pressed {
            self.stop();
        }
        moving
    }

    /// The lens's body now, in the container's px (centre and size), while it shows.
    pub fn body(&self) -> Option<TabBox> {
        if !self.active {
            return None;
        }
        let p = self.press.x.clamp(-0.12, 1.15);
        Some(TabBox { x: self.x.x, y: self.y.x, w: self.w.x * (1. + TRAVEL_W * p), h: self.h.x * (1. + TRAVEL_H * p) })
    }

    /// The lens on a container `size` px large, in the colour of the highlight, over a page
    /// of colour `page`, in a window `window` px large. `None` while it rests (the flat
    /// highlight shows). The lens's canvas starts at `(-16, -pad_top)` from the container.
    pub fn lens(&self, size: (f32, f32), color: Rgb, page: Rgb, window: (f32, f32)) -> Option<(Lens, (f32, f32))> {
        let target = self.target?;
        if !self.active {
            return None;
        }
        let p = self.press.x.clamp(-0.12, 1.15);
        let pc = self.press.x.clamp(0., 1.);
        let frost = 1. - pc;
        let pad_x = 16.;
        let tall = target.h.max(self.h.x);
        let pad_top = (tall * 0.3 + 6.).round();
        let pad_bottom = (tall * 1.1 + 8.).round();
        let unit = self.h.x / OPTION_UNITS;
        let hx = self.w.x / 2. * (1. + TRAVEL_W * p);
        let hy = self.h.x / 2. * (1. + TRAVEL_H * p);
        let bevel = lerp(OPTION_UNITS * 0.42, 62. * OPTICS, pc);
        let lens = Lens {
            width: size.0 + 2. * pad_x,
            height: size.1 + pad_top + pad_bottom,
            unit,
            cx: pad_x + self.x.x,
            cy: pad_top + self.y.x,
            hx,
            hy,
            corners: [999.; 4],
            body_x: 0.,
            droplet: None,
            droplets: vec![],
            blob: None,
            nears: vec![],
            bevel,
            band: None,
            shadow: 0.12 * lerp(0.55, 1., pc),
            shadow_softness: 34. * OPTICS * lerp(0.6, 1., pc),
            shadow_offset: 22. * OPTICS * lerp(0.5, 1., pc),
            shadow_flush: false,
            strength: pc.max(1e-4),
            color,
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
                frost,
                blur: 0.,
                blur_mix: 1.,
            }),
            reflection: Some(tall),
            tune: Tune::default(),
            light_angle: -std::f32::consts::FRAC_PI_2,
            light_mix: 0.,
            glow: None,
            light: None,
            window,
        };
        Some((lens, (pad_x, pad_top)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Vec<TabBox> {
        (0..3).map(|i| TabBox { x: 40. + 80. * i as f32, y: 16., w: 76., h: 32. }).collect()
    }

    #[test]
    fn the_body_travels_between_options_and_is_gone_at_rest() {
        let boxes = row();
        let mut m = TabsMotion::default();
        m.select(boxes[0], false);
        assert_eq!(m.body(), None);
        m.select(boxes[2], true);
        let mut seen = vec![];
        while m.step(&boxes, 1. / 60., false) {
            if let Some(b) = m.body() {
                seen.push(b);
            }
        }
        assert!(seen.iter().any(|b| b.x > 60. && b.x < 180.), "it passes over the middle option");
        assert!(seen.iter().any(|b| b.w > 76.), "it swells as it travels");
        assert_eq!(m.body(), None);
    }

    #[test]
    fn the_lens_travels_clear_and_lands_flat() {
        let boxes = row();
        let mut m = TabsMotion::default();
        m.select(boxes[0], true);
        assert!(!m.active, "the first selection is in place");
        m.select(boxes[2], true);
        assert!(m.active);
        let mut clear = 0f32;
        let mut frames = 0;
        while m.step(&boxes, 1. / 60., false) {
            clear = clear.max(m.press.x);
            frames += 1;
            assert!(frames < 600, "never lands");
        }
        assert!(clear > 0.5, "it swells into glass on the way: {clear}");
        assert!(!m.active && m.lens((240., 32.), Rgb::WHITE, Rgb::WHITE, (800., 600.)).is_none());
    }

    #[test]
    fn a_dragged_lens_follows_the_pointer_and_stays_on_the_options() {
        let boxes = row();
        let mut m = TabsMotion::default();
        m.select(boxes[0], false);
        m.open();
        m.drag = Some((500., 16.));
        for _ in 0..60 {
            m.step(&boxes, 1. / 60., false);
        }
        let (lens, (pad, _)) = m.lens((240., 32.), Rgb::WHITE, Rgb::WHITE, (800., 600.)).unwrap();
        assert!((lens.cx - pad - boxes[2].x).abs() < 0.5, "{}", lens.cx);
        assert_eq!(nearest_tab(&boxes, 500., 16., false), Some(2));
        assert!(lens.refraction.unwrap().frost < 0.05, "held: clear");
    }
}

//! The glass of the controls: the knob of a switch, the cap of a checkbox, the thumb of a
//! slider. Liquid Glass UI draws them with their own lens (`controls/glass/`, the hero slider's
//! glass pass), not the card's and the button's: a small frosted pill at rest that swells into
//! a clear lens while it is held. This is that lens, its springs and its numbers.
//!
//! Lengths are design units unless they say otherwise; `unit` is logical px per design unit.

use crate::color::Rgb;
use crate::optics::light;
use crate::spring::{Spring, SpringConfig, springs};

/// How many vec4 `knob.wgsl` reads. Keep in step with [`KnobLens::params`].
pub const KNOB_PARAM_VEC4S: usize = 12;

/// The controls' optics, Liquid Glass UI's `GlassOptics` of `physics.ts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnobOptics {
    pub refraction: f32,
    pub rest_refraction: f32,
    pub bevel_width: f32,
    pub corner_radius: f32,
    pub magnification: f32,
    pub dispersion: f32,
    pub blur_center: f32,
    pub blur_edge: f32,
    pub frost_blur: f32,
    pub rim_intensity: f32,
    pub top_reflection: f32,
    pub inner_shading: f32,
    pub caustic_strength: f32,
    pub shadow_opacity: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
}

/// The hero slider's optics, designed for a lens 120 units tall.
pub const SLIDER_OPTICS: KnobOptics = KnobOptics {
    refraction: 37.,
    rest_refraction: 6.,
    bevel_width: 62.,
    corner_radius: 126.,
    magnification: 0.,
    dispersion: 0.12,
    blur_center: 0.35,
    blur_edge: 2.2,
    frost_blur: 4.,
    rim_intensity: 0.55,
    top_reflection: 0.3,
    inner_shading: 0.1,
    caustic_strength: 0.08,
    shadow_opacity: 0.12,
    shadow_softness: 34.,
    shadow_offset: 22.,
};

impl KnobOptics {
    /// The spatial optics scaled by `k`: the slider's, for a lens `120 × k` units tall.
    pub fn scaled(self, k: f32) -> Self {
        Self {
            refraction: self.refraction * k,
            rest_refraction: self.rest_refraction * k,
            bevel_width: self.bevel_width * k,
            shadow_softness: self.shadow_softness * k,
            shadow_offset: self.shadow_offset * k,
            ..self
        }
    }
}

/// One frame of a control's lens (Liquid Glass UI's `LensState`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnobLens {
    /// Centre on the canvas, half size, corner radius, bevel.
    pub x: f32,
    pub y: f32,
    pub hx: f32,
    pub hy: f32,
    pub radius: f32,
    pub bevel: f32,
    pub refract: f32,
    pub mag: f32,
    pub disp: f32,
    pub blur_center: f32,
    pub blur_edge: f32,
    /// 1: the flat frosted pill of rest; 0: clear glass.
    pub frost: f32,
    pub rim: f32,
    pub caustic: f32,
    pub inner: f32,
    pub top_refl: f32,
    pub shadow_opacity: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
    /// Squash and stretch while it moves fast, and the shift of what it shows.
    pub stretch_x: f32,
    pub stretch_y: f32,
    pub shift_x: f32,
    /// The frosted pill's colour in the middle and at the rim; `None` is the theme's.
    pub frost_center: Option<Rgb>,
    pub frost_edge: Option<Rgb>,
    pub visible: bool,
    /// The whole lens, its shadow too (a disabled control is drawn at 0.4).
    pub opacity: f32,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn saturate(v: f32) -> f32 {
    v.clamp(0., 1.)
}

/// The morph from a small resting pill (`rest`, w × h) to the big lens held down (`lens`):
/// Liquid Glass UI's `pressedLens`. `press` may overshoot 0…1 with its spring; `frost_at_rest`
/// is how frosted the pill is at rest. The centre is left at 0, 0.
pub fn pressed_lens(press: f32, rest: (f32, f32), lens: (f32, f32), frost_at_rest: f32, o: &KnobOptics) -> KnobLens {
    let p = press.clamp(-0.12, 1.15);
    let pc = saturate(press);
    let hx = lerp(rest.0 / 2., lens.0 / 2., p);
    let hy = lerp(rest.1 / 2., lens.1 / 2., p);
    let frost = frost_at_rest * (1. - pc);
    let clear = 1. - frost;
    KnobLens {
        x: 0.,
        y: 0.,
        hx,
        hy,
        radius: lerp(rest.1 / 2., o.corner_radius, pc).min(hx.min(hy) - 1.),
        bevel: lerp(rest.1 * 0.42, o.bevel_width, pc).max(2.),
        refract: lerp(o.rest_refraction, o.refraction, pc) * lerp(0.06, 1., clear),
        mag: o.magnification * pc,
        disp: o.dispersion * clear,
        blur_center: lerp(o.blur_center, o.frost_blur, frost),
        blur_edge: lerp(o.blur_edge, o.frost_blur, frost),
        frost,
        rim: o.rim_intensity * lerp(0.04, 1., clear),
        caustic: o.caustic_strength * clear,
        // A fully frosted pill is flat: no inner shading or top dimming, and no shadow.
        inner: o.inner_shading * clear,
        top_refl: o.top_reflection * clear,
        shadow_opacity: o.shadow_opacity * lerp(0.55, 1., pc) * clear,
        shadow_softness: o.shadow_softness * lerp(0.6, 1., pc),
        shadow_offset: o.shadow_offset * lerp(0.5, 1., pc),
        stretch_x: 1.,
        stretch_y: 1.,
        shift_x: 0.,
        frost_center: None,
        frost_edge: None,
        visible: true,
        opacity: 1.,
    }
}

/// The controls' colours on a light and on a dark page (`tokens.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlTokens {
    pub track: Rgb,
    pub accent: Rgb,
    pub accent_deep: Rgb,
    pub frost_center: Rgb,
    pub frost_edge: Rgb,
    pub text: Rgb,
    pub text_muted: Rgb,
    /// The recess under a checkbox: black (light) or white (dark) at this opacity.
    pub well: (Rgb, f32),
    pub dark: bool,
}

pub const LIGHT_TOKENS: ControlTokens = ControlTokens {
    track: Rgb::hex(0xc6c5c9),
    accent: Rgb::hex(0x3291ff),
    accent_deep: Rgb::hex(0x02458f),
    frost_center: Rgb::hex(0xf9fafc),
    frost_edge: Rgb::hex(0xe2e4e9),
    text: Rgb::hex(0x1d1d1f),
    text_muted: Rgb::hex(0x6e6e75),
    well: (Rgb::BLACK, 0.055),
    dark: false,
};

pub const DARK_TOKENS: ControlTokens = ControlTokens {
    track: Rgb::hex(0x34353b),
    accent: Rgb::hex(0x3291ff),
    accent_deep: Rgb::hex(0x02458f),
    frost_center: Rgb::hex(0x2a2c31),
    frost_edge: Rgb::hex(0x1c1d21),
    text: Rgb::hex(0xf5f5f7),
    text_muted: Rgb::hex(0x8d8d95),
    well: (Rgb::WHITE, 0.06),
    dark: true,
};

/// The tokens for a page of this colour.
pub fn control_tokens(page: Rgb) -> ControlTokens {
    if page.luma() > 0.5 { LIGHT_TOKENS } else { DARK_TOKENS }
}

/// The soft white light under a press (LIGHT), as the controls' renderer runs it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KnobLight {
    glow: Spring,
    /// Where the press landed, logical px from the lens centre.
    pub x: f32,
    pub y: f32,
    pub held: bool,
}

impl KnobLight {
    pub fn press(&mut self, at: (f32, f32)) {
        self.held = true;
        (self.x, self.y) = at;
    }

    pub fn release(&mut self) {
        self.held = false;
    }

    /// Returns `true` while it still changes.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let target = if self.held { 1. } else { 0. };
        if reduced {
            self.glow.settle(target);
            return false;
        }
        let config = if self.held {
            SpringConfig { omega: std::f32::consts::TAU / light::RISE.max(0.01), zeta: (1. - light::RISE_BOUNCE).clamp(0.05, 1.) }
        } else {
            SpringConfig { omega: std::f32::consts::TAU / light::FADE.max(0.01), zeta: 1. }
        };
        self.glow.step(target, config, dt)
    }

    /// The shader's light: centre from the lens centre and radius in design units, how white.
    pub fn uniform(&self, lens: &KnobLens, unit: f32, dark: bool) -> [f32; 4] {
        let shine = saturate(self.glow.x);
        if shine <= 0. {
            return [0., 0., 1., 0.];
        }
        let strength = if dark { light::STRENGTH_DARK } else { light::STRENGTH };
        let side = (lens.hx * lens.stretch_x).max(lens.hy * lens.stretch_y) * unit;
        let span = (light::SIZE * 2. * side).max(light::SIZE_MIN).min(light::SIZE_MIN.max(light::SIZE_MAX));
        [self.x / unit, self.y / unit, span / unit, shine * saturate(strength)]
    }
}

/// The canvas a control's lens is drawn on, in logical px, and its logical px per design unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnobCanvas {
    pub width: f32,
    pub height: f32,
    pub unit: f32,
}

/// Device px per design unit of the hero slider on a typical laptop: the blur follows density.
const DPR_REF: f32 = 2.27;

impl KnobLens {
    /// The shader's parameters for a window at `scale` device px per logical px, over a page of
    /// colour `surface`. `light` is [`KnobLight::uniform`].
    pub fn params(&self, canvas: KnobCanvas, scale: f32, surface: Rgb, tokens: &ControlTokens, light: [f32; 4]) -> Vec<f32> {
        let mut p = vec![0f32; KNOB_PARAM_VEC4S * 4];
        let mut set = |i: usize, v: [f32; 4]| p[i * 4..i * 4 + 4].copy_from_slice(&v);
        let unit = (canvas.unit * scale).max(1e-3);
        let frost_center = self.frost_center.unwrap_or(tokens.frost_center).0;
        let frost_edge = self.frost_edge.unwrap_or(tokens.frost_edge).0;
        set(0, [canvas.width * scale, canvas.height * scale, unit, 1. / unit]);
        set(1, [self.x, self.y, self.stretch_x, self.stretch_y]);
        let radius = self.radius.min(self.hx.min(self.hy) - 0.5).max(0.);
        set(2, [self.hx.max(0.5), self.hy.max(0.5), radius, self.bevel.max(1.)]);
        set(3, [self.refract, self.shift_x, self.mag, self.disp]);
        set(4, [self.blur_center, self.blur_edge, (unit / DPR_REF).max(1e-3).log2(), self.top_refl]);
        set(5, [surface.0[0], surface.0[1], surface.0[2], self.frost]);
        set(6, [frost_center[0], frost_center[1], frost_center[2], self.inner]);
        set(7, [frost_edge[0], frost_edge[1], frost_edge[2], self.rim]);
        // The rim light comes from above; Liquid Glass UI leans it towards the pointer.
        set(8, [0., -1., 0., self.caustic]);
        set(9, light);
        set(10, [if self.visible { 1. } else { 0. }, 0., self.shadow_softness, self.shadow_offset]);
        set(11, [self.shadow_opacity, self.opacity.clamp(0., 1.), 0., 0.]);
        p
    }
}

/// The springs of a control's lens.
pub mod knob_springs {
    use crate::spring::SpringConfig;

    /// A checkbox filling in.
    pub const FILL: SpringConfig = SpringConfig { omega: 18., zeta: 1. };
    /// A switch's knob crossing the track, with its bounce (0.3).
    pub const KNOB: SpringConfig = SpringConfig { omega: 15., zeta: 0.7 };
}

/// The switch of Liquid Glass UI (`Switch.tsx`): a 137 × 60 track with a 81 × 51 frosted knob.
pub mod switch {
    pub const TRACK: (f32, f32) = (137., 60.);
    pub const KNOB: (f32, f32) = (81., 51.);
    pub const PAD: f32 = (TRACK.1 - KNOB.1) / 2.;
    /// Room around the track for the swollen lens and its shadow: x, top, bottom.
    pub const MARGIN: (f32, f32, f32) = (60., 50., 130.);
    /// Track heights in px: sm, md, lg.
    pub const HEIGHTS: [f32; 3] = [22., 28., 36.];
    /// The held lens over the resting knob.
    pub const LENS_SCALE: f32 = 1.55;
    pub const REFRACTION: f32 = 26.;
    /// A flick: let go while the knob moves at least this fast (px per ms, over 80 ms).
    pub const FLICK_SPEED: f32 = 0.11;
    pub const FLICK_WINDOW_MS: f32 = 80.;
    /// How far the knob travels, in design units.
    pub const TRAVEL: f32 = TRACK.0 - KNOB.0 - PAD * 2.;
}

/// Where a switch's knob is: 0 off, 1 on, and how swollen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SwitchMotion {
    pub pos: Spring,
    pub press: Spring,
    pub pressed: bool,
    /// While dragged: where the finger holds the knob, 0 to 1.
    pub drag: Option<f32>,
    pub light: KnobLight,
}

impl SwitchMotion {
    pub fn at(on: bool) -> Self {
        Self { pos: Spring::at(if on { 1. } else { 0. }), ..Default::default() }
    }

    /// Advances the springs towards `on`. Returns `true` while anything still moves.
    pub fn step(&mut self, on: bool, dt: f32, reduced: bool) -> bool {
        let target = self.drag.unwrap_or(if on { 1. } else { 0. });
        let lit = self.light.step(dt, reduced);
        if reduced {
            self.pos.settle(target);
            self.press.settle(if self.pressed { 1. } else { 0. });
            return lit;
        }
        // The knob swells into the clear lens while it crosses the track, then settles.
        let travelling = self.drag.is_none() && (self.pos.x - target).abs() > 0.08;
        let a = if self.drag.is_some() {
            self.pos.step(target, SpringConfig { omega: 40., zeta: 1. }, dt)
        } else {
            self.pos.step(target, knob_springs::KNOB, dt)
        };
        let b = self.press.step(if self.pressed || travelling { 1. } else { 0. }, springs::PRESS, dt);
        a || b || lit
    }

    /// The knob's lens on a canvas of the switch at `height` px.
    pub fn lens(&self, height: f32) -> (KnobLens, KnobCanvas) {
        use switch::*;
        let unit = height / TRACK.1;
        let k = KNOB.1 * LENS_SCALE / 120.;
        let o = KnobOptics { refraction: REFRACTION, corner_radius: 999., ..SLIDER_OPTICS.scaled(k) };
        let mut lens = pressed_lens(self.press.x, KNOB, (KNOB.0 * LENS_SCALE, KNOB.1 * LENS_SCALE), 1., &o);
        lens.x = MARGIN.0 + PAD + KNOB.0 / 2. + self.pos.x * TRAVEL;
        lens.y = MARGIN.1 + TRACK.1 / 2.;
        // The resting knob stays a white pill in both themes.
        lens.frost_center = Some(Rgb::WHITE);
        lens.frost_edge = Some(Rgb::hex(0xe9ebef));
        let canvas = KnobCanvas { width: (TRACK.0 + MARGIN.0 * 2.) * unit, height: (TRACK.1 + MARGIN.1 + MARGIN.2) * unit, unit };
        (lens, canvas)
    }
}

/// What a release of the switch decides: a tap toggles, a flick goes the way it was flicked,
/// a drag lands on the nearer side. `speed` is px per ms over the last moments of the drag.
pub fn switch_release(on: bool, moved: bool, speed: f32, drag: Option<f32>) -> bool {
    if !moved {
        !on
    } else if speed.abs() >= switch::FLICK_SPEED {
        speed > 0.
    } else {
        drag.unwrap_or(0.) > 0.5
    }
}

/// The checkbox of Liquid Glass UI (`Checkbox.tsx`): a glass cap over a recessed box.
pub mod checkbox {
    /// The box in design units, and the room around it: x, top, bottom.
    pub const BOX: f32 = 100.;
    pub const MARGIN: (f32, f32, f32) = (40., 40., 120.);
    /// The cap overhangs the box and bends it at rest too, so the glass always reads as glass.
    pub const CAP: f32 = 1.2;
    pub const REST_BEND: f32 = 0.55;
    /// Box sizes in px: sm, md, lg.
    pub const SIZES: [f32; 3] = [18., 22., 28.];
    pub const SWELL: f32 = 1.18;
    /// Corner radius of the rounded box, in design units.
    pub const RADIUS: f32 = 30.;
    /// The check mark, as fractions of the box from its centre.
    pub const MARK: [(f32, f32); 3] = [(-0.27, 0.02), (-0.08, 0.2), (0.29, -0.2)];
    pub const MARK_WIDTH: f32 = 0.13;
}

/// How far a checkbox is filled, and its cap pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CheckMotion {
    pub fill: Spring,
    pub press: Spring,
    pub pressed: bool,
    pub light: KnobLight,
}

impl CheckMotion {
    pub fn at(on: bool) -> Self {
        Self { fill: Spring::at(if on { 1. } else { 0. }), ..Default::default() }
    }

    pub fn step(&mut self, on: bool, dt: f32, reduced: bool) -> bool {
        let lit = self.light.step(dt, reduced);
        let (fill, press) = (if on { 1. } else { 0. }, if self.pressed { 1. } else { 0. });
        if reduced {
            self.fill.settle(fill);
            self.press.settle(press);
            return lit;
        }
        let a = self.fill.step(fill, knob_springs::FILL, dt);
        let b = self.press.step(press, springs::PRESS, dt);
        a || b || lit
    }

    /// The cap's lens over a box of `size` px; `radius` in design units (50 for a circle).
    pub fn lens(&self, size: f32, radius: f32) -> (KnobLens, KnobCanvas) {
        use checkbox::*;
        let unit = size / BOX;
        let cap = BOX * CAP;
        let scaled = SLIDER_OPTICS.scaled(cap * SWELL / 120.);
        let o = KnobOptics { rest_refraction: scaled.refraction * REST_BEND, corner_radius: radius * CAP * SWELL, ..scaled };
        let mut lens = pressed_lens(self.press.x, (cap, cap), (cap * SWELL, cap * SWELL), 0., &o);
        lens.radius = radius * (lens.hy / (BOX / 2.));
        lens.x = MARGIN.0 + BOX / 2.;
        lens.y = MARGIN.1 + BOX / 2.;
        let canvas = KnobCanvas { width: (BOX + MARGIN.0 * 2.) * unit, height: (BOX + MARGIN.1 + MARGIN.2) * unit, unit };
        (lens, canvas)
    }
}

/// The slider of Liquid Glass UI (`RangeSlider.tsx`), the hero slider's design units.
pub mod slider {
    /// The track's height; the lens held down and the thumb at rest.
    pub const TRACK: f32 = 32.;
    pub const LENS: (f32, f32) = (245., 120.);
    pub const REST: (f32, f32) = (132., 68.);
    /// A held lens leads the value a little, towards where it came from.
    pub const PRESS_LEAD: f32 = 22.;
    /// The smallest lens scale: a held lens as tall as the thumb at rest.
    pub const MIN_LENS: f32 = REST.1 / LENS.1;
    /// Room around the track: x, top, bottom.
    pub const MARGIN: (f32, f32, f32) = (80., 80., 220.);
    /// Track heights in px: sm, md, lg, xl.
    pub const HEIGHTS: [f32; 4] = [8., 12., 18., 26.];
    pub const MOTION_STRETCH: f32 = 3.;
    pub const MOTION_SMOOTHING: f32 = 30.;
}

/// Where a slider's thumb is (0 to 1 along the track), how held, how stretched by its speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderMotion {
    pub value: Spring,
    pub press: Spring,
    pub stretch: f32,
    pub pressed: bool,
    pub light: KnobLight,
    /// The size of the lens while held, from [`slider::MIN_LENS`] to 1 (the full lens); its
    /// optics shrink with it. Set it with [`SliderMotion::set_lens_scale`].
    pub lens_scale: f32,
}

impl Default for SliderMotion {
    fn default() -> Self {
        Self {
            value: Spring::default(),
            press: Spring::default(),
            stretch: 0.,
            pressed: false,
            light: KnobLight::default(),
            lens_scale: 1.,
        }
    }
}

impl SliderMotion {
    pub fn at(fraction: f32) -> Self {
        Self { value: Spring::at(fraction.clamp(0., 1.)), ..Default::default() }
    }

    /// The size of the lens while held: 1 is the full lens, down to [`slider::MIN_LENS`] (0.57),
    /// where it is no taller than the thumb at rest. Anything else is brought into that range.
    pub fn set_lens_scale(&mut self, scale: f32) {
        self.lens_scale = if scale.is_nan() { 1. } else { scale.clamp(slider::MIN_LENS, 1.) };
    }

    /// Advances towards `fraction` on a track `length` design units long.
    pub fn step(&mut self, fraction: f32, length: f32, dt: f32, reduced: bool) -> bool {
        let lit = self.light.step(dt, reduced);
        let press = if self.pressed { 1. } else { 0. };
        if reduced {
            self.value.settle(fraction);
            self.press.settle(press);
            self.stretch = 0.;
            return lit;
        }
        let moving = self.value.step(fraction, SpringConfig { omega: slider::MOTION_SMOOTHING, zeta: 1. }, dt);
        // Squash and stretch with the speed.
        let speed = self.value.v * length;
        let stretch = (speed * 3e-5 * slider::MOTION_STRETCH).clamp(-0.04, 0.04);
        self.stretch += (stretch - self.stretch) * (dt * 18.).min(1.);
        let pressing = self.press.step(press, springs::PRESS, dt);
        moving || pressing || self.stretch.abs() > 1e-4 || lit
    }

    /// The thumb's lens and its centre along the track (design units from its start).
    pub fn thumb(&self, length: f32) -> (KnobLens, f32) {
        use slider::*;
        let k = self.lens_scale;
        let lens = pressed_lens(self.press.x, REST, (LENS.0 * k, LENS.1 * k), 1., &SLIDER_OPTICS.scaled(k));
        let pc = saturate(self.press.x);
        let inset = lens.hx * (1. - 0.44 * pc);
        let x = (self.value.x * length - PRESS_LEAD * k * pc).max(inset).min((length - inset).max(inset));
        (lens, x)
    }

    /// The lens on the canvas of a track `width` px wide with a track `height` px tall.
    pub fn lens(&self, width: f32, height: f32) -> (KnobLens, KnobCanvas) {
        use slider::*;
        let unit = height / TRACK;
        let length = (width / unit).max(1.);
        let (mut lens, x) = self.thumb(length);
        lens.x = MARGIN.0 + x;
        lens.y = MARGIN.1;
        lens.stretch_x = 1. + self.stretch.abs();
        lens.stretch_y = 1. - self.stretch.abs() * 0.45;
        lens.shift_x = self.stretch * -60.;
        // The resting thumb is a white pill in both themes; it turns to glass only while held.
        lens.frost_center = Some(Rgb::WHITE);
        lens.frost_edge = Some(Rgb::hex(0xe9ebef));
        let canvas = KnobCanvas { width: width + MARGIN.0 * 2. * unit, height: (MARGIN.1 + MARGIN.2) * unit, unit };
        (lens, canvas)
    }
}

/// A fraction of a slider's track to its value, on its steps.
pub fn slider_value(fraction: f32, min: f32, max: f32, step: f32) -> f32 {
    let raw = min + fraction.clamp(0., 1.) * (max - min);
    let stepped = if step > 0. { (raw / step).round() * step } else { raw };
    stepped.clamp(min.min(max), max.max(min))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(mut f: impl FnMut() -> bool) {
        let mut frames = 0;
        while f() {
            frames += 1;
            assert!(frames < 2000, "never settles");
        }
    }

    #[test]
    fn a_knob_at_rest_is_a_frosted_pill_and_held_is_clear_glass() {
        let rest = pressed_lens(0., (81., 51.), (125., 79.), 1., &SLIDER_OPTICS);
        assert_eq!(rest.frost, 1.);
        assert_eq!((rest.shadow_opacity, rest.inner, rest.caustic), (0., 0., 0.));
        assert_eq!(rest.hx, 40.5);
        let held = pressed_lens(1., (81., 51.), (125., 79.), 1., &SLIDER_OPTICS);
        assert_eq!(held.frost, 0.);
        assert!(held.shadow_opacity > 0. && held.refract == SLIDER_OPTICS.refraction);
        assert_eq!(held.hx, 62.5);
    }

    #[test]
    fn the_switch_knob_swells_as_it_crosses_and_lands_on_the_other_side() {
        let mut m = SwitchMotion::at(false);
        let mut most = 0f32;
        settle(|| {
            let moving = m.step(true, 1. / 60., false);
            most = most.max(m.press.x);
            moving
        });
        assert!(most > 0.5, "swell {most}");
        assert_eq!((m.pos.x, m.press.x), (1., 0.));
        let (lens, canvas) = m.lens(28.);
        assert_eq!(lens.x, switch::MARGIN.0 + switch::PAD + switch::KNOB.0 / 2. + switch::TRAVEL);
        assert!((canvas.unit - 28. / 60.).abs() < 1e-6);
    }

    #[test]
    fn a_tap_toggles_a_flick_wins_and_a_drag_lands_on_the_nearer_side() {
        assert!(switch_release(false, false, 0., None));
        assert!(!switch_release(true, false, 0., None));
        assert!(!switch_release(false, true, -0.2, Some(0.9)), "flicked back");
        assert!(switch_release(false, true, 0.01, Some(0.7)));
        assert!(!switch_release(true, true, 0.01, Some(0.3)));
    }

    #[test]
    fn the_checkbox_cap_overhangs_the_box_and_bends_at_rest() {
        let m = CheckMotion::at(true);
        let (lens, _) = m.lens(22., checkbox::RADIUS);
        assert!((lens.hx - 60.).abs() < 1e-4);
        assert_eq!(lens.frost, 0.);
        assert!(lens.refract > 0.);
        // The radius follows the cap: 30 on a 50 half box, 36 on the 60 half cap.
        assert!((lens.radius - 36.).abs() < 1e-4);
    }

    #[test]
    fn params_are_finite_and_in_place() {
        let (lens, canvas) = SwitchMotion::at(true).lens(28.);
        let p = lens.params(canvas, 2., Rgb::WHITE, &LIGHT_TOKENS, [0., 0., 1., 0.]);
        assert_eq!(p.len(), KNOB_PARAM_VEC4S * 4);
        assert!(p.iter().all(|v| v.is_finite()));
        assert!((p[2] - 28. / 60. * 2.).abs() < 1e-5);
        assert_eq!(p[23], 1., "frost at rest");
    }

    #[test]
    fn the_slider_thumb_stays_on_its_track_and_snaps_to_steps() {
        let m = SliderMotion::at(0.);
        let (lens, x) = m.thumb(400.);
        assert_eq!(x, lens.hx, "at 0 the thumb's edge meets the track's start");
        let (lens, x) = SliderMotion::at(1.).thumb(400.);
        assert_eq!(x, 400. - lens.hx);
        assert_eq!(slider_value(0.537, 0., 100., 1.), 54.);
        assert_eq!(slider_value(2., 0., 10., 0.5), 10.);
    }

    #[test]
    fn a_smaller_lens_scale_holds_a_smaller_lens_and_leaves_the_thumb_at_rest() {
        let held = |k: f32| {
            let mut m = SliderMotion::at(0.5);
            m.set_lens_scale(k);
            m.press = Spring::at(1.);
            m.thumb(400.).0
        };
        let full = held(1.);
        assert_eq!((full.hx, full.hy, full.refract), (slider::LENS.0 / 2., slider::LENS.1 / 2., SLIDER_OPTICS.refraction));
        // At the smallest, the held lens is as tall as the thumb at rest, and its optics shrink with it.
        let small = held(0.1);
        assert!((2. * small.hy - slider::REST.1).abs() < 1e-3, "{}", small.hy);
        assert!((small.refract - SLIDER_OPTICS.refraction * slider::MIN_LENS).abs() < 1e-3);
        assert!(small.shadow_offset < full.shadow_offset);
        assert_eq!(held(2.), full);
        assert_eq!(held(f32::NAN), full);
        // The thumb at rest keeps its size and its place.
        let mut rest = SliderMotion::at(0.5);
        rest.set_lens_scale(0.6);
        let ((a, ax), (b, bx)) = (rest.thumb(400.), SliderMotion::at(0.5).thumb(400.));
        assert_eq!((a.hx, a.hy, a.radius, ax), (b.hx, b.hy, b.radius, bx));
    }

    #[test]
    fn a_fast_slider_stretches_then_settles() {
        let mut m = SliderMotion::at(0.);
        let mut most = 0f32;
        settle(|| {
            let moving = m.step(1., 400., 1. / 60., false);
            most = most.max(m.stretch.abs());
            moving
        });
        assert!(most > 0.01, "stretch {most}");
        assert_eq!(m.value.x, 1.);
    }

    #[test]
    fn the_press_light_rises_then_fades() {
        let mut l = KnobLight::default();
        let lens = pressed_lens(1., (81., 51.), (125., 79.), 1., &SLIDER_OPTICS);
        l.press((4., 2.));
        for _ in 0..30 {
            l.step(1. / 60., false);
        }
        let lit = l.uniform(&lens, 0.5, false);
        assert!(lit[3] > 0.2, "{lit:?}");
        l.release();
        settle(|| l.step(1. / 60., false));
        assert_eq!(l.uniform(&lens, 0.5, false)[3], 0.);
    }
}

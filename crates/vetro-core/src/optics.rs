//! From what a component asks for (material, tint, optics) and where its motion is, to a
//! [`Lens`]. This is the part of Liquid Glass UI's `GlassLayer` that measures the glass.

use crate::color::Rgb;
use crate::lens::*;
use crate::spring::{Spring, SpringConfig, springs};

/// Clear glass bends what is behind it; tinted glass is drawn in its own colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Clear,
    Tinted(Rgb),
}

/// How the rim bends (see [`Optics::bend_mode`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BendMode {
    /// Along the rim, as deep as the bevel.
    #[default]
    Edge,
    /// Towards the centre by 6.5% of the window × `refraction`: the card's rim.
    Radial,
    /// Straight in from the rim, as through a rounded bezel (Glisse).
    Bezel,
}

/// The look of dark glass (on a dark page), where it differs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DarkOptics {
    pub tint: Option<f32>,
    pub tint_color: Option<Rgb>,
    pub border_color: Option<Rgb>,
    pub border_alpha: Option<f32>,
    pub outline_color: Option<Rgb>,
    pub outline_alpha: Option<f32>,
}

/// Fine-tuning of the glass, Liquid Glass UI's `GlassOptics`. `None` is the kit's own value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Optics {
    /// Tint colour of clear glass. Default: white on a light page, black on a dark one.
    pub tint_color: Option<Rgb>,
    /// A line just inside the rim: colour, opacity (default 0: none), width (default 1 px).
    pub border_color: Option<Rgb>,
    pub border_alpha: Option<f32>,
    pub border_width: Option<f32>,
    /// A line on the very edge of clear glass: colour (black), opacity (0), width (1 px).
    pub outline_color: Option<Rgb>,
    pub outline_alpha: Option<f32>,
    pub outline_width: Option<f32>,
    pub frost_mix: Option<f32>,
    pub frost_edge: Option<f32>,
    pub saturation: Option<f32>,
    /// Without frost: blur in the middle and at the rim, in mip levels (0.35 and 2.2).
    pub clear_blur: Option<f32>,
    pub clear_blur_edge: Option<f32>,
    pub refraction: Option<f32>,
    pub bend_mode: BendMode,
    pub bend_depth: Option<f32>,
    pub bend_curve: Option<f32>,
    pub dispersion: Option<f32>,
    pub magnify: Option<f32>,
    pub zoom: Option<f32>,
    pub rim_shine: Option<f32>,
    /// Light on the glass, all of it (1).
    pub light: Option<f32>,
    pub rim: Option<f32>,
    pub rim_width: Option<f32>,
    pub bevel: Option<f32>,
    pub fresnel: Option<f32>,
    pub inner: Option<f32>,
    pub reflection: Option<f32>,
    pub caustic: Option<f32>,
    pub mirror: Option<f32>,
    /// The rim light leans towards the pointer (true).
    pub cursor_light: Option<bool>,
    pub shadow: Option<f32>,
    pub shadow_softness: Option<f32>,
    pub shadow_offset: Option<f32>,
    pub shadow_flush: Option<bool>,
    pub dark: DarkOptics,
}

/// What a component asks of its glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassStyle {
    pub material: Material,
    /// Clear glass: how much tint covers the backdrop, 0 to 1 (0.6).
    pub tint: f32,
    /// Clear glass: frosted blur in px, like CSS `blur()` (0).
    pub blur: f32,
    /// Corner radius in px; `None` is a pill.
    pub corner: Option<f32>,
    /// Swell under the pointer and grow when pressed (buttons).
    pub swell: bool,
    pub optics: Optics,
}

impl Default for GlassStyle {
    fn default() -> Self {
        Self { material: Material::Clear, tint: 0.6, blur: 0., corner: None, swell: true, optics: Optics::default() }
    }
}

/// Size of the hover and press response (the kit's Button).
pub const PRESS_SCALE: f32 = 1.08;
pub const HOVER_GROW: f32 = 0.08;
pub const MAX_GROW_PX: f32 = 6.;

/// The light of a press on a button (Liquid Glass UI's GLOW).
pub mod glow {
    pub const AMOUNT: f32 = 3.55;
    pub const STACK: f32 = 3.;
    pub const REACH: f32 = 1.65;
    pub const SPREAD: f32 = 3.;
    pub const HOLD: f32 = 0.2;
    pub const RISE_SPEED: f32 = 60.;
    pub const FADE_SPEED: f32 = 5.5;
    pub const SPREAD_SPEED: f32 = 5.;
    /// Small controls (an icon, a short label): the light stays close.
    pub const SMALL_REACH: f32 = 0.7;
    pub const SMALL_SPREAD: f32 = 0.7;
    pub const SMALL_RISE_SPEED: f32 = 24.;
}

/// The soft white light under a press, on every glass (Liquid Glass UI's LIGHT).
pub mod light {
    pub const STRENGTH: f32 = 0.3;
    pub const STRENGTH_DARK: f32 = 0.16;
    pub const SIZE: f32 = 0.9;
    pub const SIZE_MIN: f32 = 36.;
    pub const SIZE_MAX: f32 = 180.;
    pub const RISE: f32 = 0.24;
    pub const RISE_BOUNCE: f32 = 0.2;
    pub const FADE: f32 = 0.42;
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A spring that comes to rest in about `seconds`, with `bounce` (0 = none).
fn timed(seconds: f32, bounce: f32) -> SpringConfig {
    let zeta = 1. - bounce.clamp(0., 0.99);
    SpringConfig { omega: 4.6 / (seconds.max(0.01) * zeta.max(0.3)), zeta }
}

/// Where the motion of one glass is: press, hover, and the lights of a press.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    pub press: Spring,
    pub grow_x: Spring,
    pub grow_y: Spring,
    pub pressed: bool,
    pub hovered: bool,
    /// The press's light: how strong (in presses), how far it has spread, how long it has held.
    glow: f32,
    glow_target: f32,
    spread: f32,
    held: f32,
    /// Where the last press landed, relative to the body's centre (px).
    at: (f32, f32),
    shine: Spring,
}

impl Motion {
    /// A press lands at `at` (px from the body's centre). `button`: it lets light in (GLOW).
    pub fn press(&mut self, at: (f32, f32), button: bool) {
        self.pressed = true;
        self.at = at;
        if button {
            self.glow_target = (self.glow_target.max(self.glow) + 1.).min(glow::STACK);
            self.spread = 0.;
            self.held = 0.;
        }
    }

    pub fn release(&mut self) {
        self.pressed = false;
    }

    pub fn hover(&mut self, hovered: bool) {
        self.hovered = hovered;
    }

    /// Advances every spring by `dt` seconds. Returns `true` while anything still moves.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let down = self.pressed;
        let hov = if self.hovered { 1. } else { 0. };
        if reduced {
            self.press.settle(if down { 1. } else { 0. });
            self.grow_x.settle(hov);
            self.grow_y.settle(hov);
        }
        let a = self.press.step(if down { 1. } else { 0. }, springs::PRESS, dt);
        let b = self.grow_x.step(hov, springs::HOVER_X, dt);
        let c = self.grow_y.step(hov, springs::HOVER_Y, dt);
        let d = self.shine.step(
            if down { 1. } else { 0. },
            if down { timed(light::RISE, light::RISE_BOUNCE) } else { timed(light::FADE, 0.) },
            dt,
        );
        // The light of a press comes up fast, holds a moment, then fades as it spreads.
        let mut e = false;
        if self.glow_target > 0. || self.glow > 0.004 {
            e = true;
            if self.glow_target > 0. {
                self.glow += (self.glow_target - self.glow) * (dt * glow::RISE_SPEED).min(1.);
                self.held += dt;
                if self.held >= glow::HOLD && !down {
                    self.glow_target = 0.;
                }
            } else {
                self.glow += (0. - self.glow) * (dt * glow::FADE_SPEED).min(1.);
                self.spread += (1. - self.spread) * (dt * glow::SPREAD_SPEED).min(1.);
                if self.glow <= 0.004 {
                    self.glow = 0.;
                    self.spread = 0.;
                }
            }
        }
        a || b || c || d || e
    }
}

/// The glass on a page of colour `page`, `size` px large (its body; the canvas is larger),
/// in a window `window` px large, as `motion` has it now.
pub fn build_lens(style: &GlassStyle, size: (f32, f32), page: Rgb, window: (f32, f32), motion: &Motion) -> Lens {
    let (w, h) = (size.0.max(1.), size.1.max(1.));
    let o = &style.optics;
    let clear = matches!(style.material, Material::Clear);
    let swell = style.swell;

    let max_scale = 1. + 2. * MAX_GROW_PX / w;
    let pc = motion.press.x.clamp(-0.12, 1.15);
    let k = if swell { lerp(1., PRESS_SCALE.min(max_scale), pc) } else { 1. };
    let grow = if swell { h * HOVER_GROW } else { 0. };
    let hx = (w / 2.) * k + grow * motion.grow_x.x;
    let hy = (h / 2.) * k + grow * motion.grow_y.x;
    let unit = h / DESIGN_HEIGHT;
    let pc = pc.clamp(0., 1.);

    // The canvas: room for the swell, and below the glass for its shadow.
    let tuned_shadow = o.shadow.unwrap_or(1.);
    let cast = tuned_shadow > 0.;
    let softly = if swell { 34. } else { 34. * 0.6 } * o.shadow_softness.unwrap_or(1.).max(0.05) * 1.5;
    let below = ((if swell { 22. } else { 11. }) * o.shadow_offset.unwrap_or(1.).max(0.) * 1.6 + softly) / DESIGN_HEIGHT;
    let reach = (w / 2.) * PRESS_SCALE.min(max_scale) + grow * 1.3;
    let pad_x = 8f32.max((reach - w / 2. + 2.).ceil());
    let pad_top = 10f32.max(((h / 2.) * PRESS_SCALE + grow * 1.3 - h / 2. + 2.).ceil());
    let pad_bottom = if cast { (h * (below + 0.08).max(0.8) + 4.).round() } else { pad_top };

    let radius = match style.corner {
        None => 999.,
        Some(c) => c * (hy / (h / 2.)),
    };
    let bevel = lerp(DESIGN_HEIGHT * 0.42, 62., pc);
    let bevel = match style.corner {
        None => bevel,
        Some(_) => bevel.min(radius / unit * 1.2),
    } * o.bevel.unwrap_or(1.).max(0.05);
    let strength = o.light.unwrap_or(1.).clamp(0., 3.).max(1e-4);

    let luminance = page.luma();
    let tint_color = o.tint_color.or(if luminance > 0.5 { None } else { o.dark.tint_color }).unwrap_or(if luminance > 0.5 {
        Rgb::WHITE
    } else {
        Rgb::BLACK
    });
    let dark_glass = tint_color.luma() <= 0.5;
    let pick = |light: Option<f32>, dark: Option<f32>| if dark_glass { dark.or(light) } else { light };
    let pick_rgb = |light: Option<Rgb>, dark: Option<Rgb>| if dark_glass { dark.or(light) } else { light };

    let (color, border, border_alpha, outline) = match style.material {
        Material::Clear => {
            let alpha = pick(o.border_alpha, o.dark.border_alpha).unwrap_or(0.);
            let border = pick_rgb(o.border_color, o.dark.border_color).filter(|_| alpha > 0.);
            let outline_alpha = pick(o.outline_alpha, o.dark.outline_alpha).unwrap_or(0.);
            let outline = (outline_alpha > 0.).then(|| Outline {
                color: pick_rgb(o.outline_color, o.dark.outline_color).unwrap_or(Rgb::BLACK),
                alpha: outline_alpha.clamp(0., 1.),
                width: o.outline_width.unwrap_or(1.).max(0.),
            });
            (tint_color, border, if border.is_some() { alpha.clamp(0., 1.) } else { 1. }, outline)
        }
        Material::Tinted(fill) => (fill, None, 1., None),
    };

    let refraction = clear.then(|| {
        let bend = match o.bend_mode {
            BendMode::Edge => Bend::Edge {
                refract: lerp(44., 37., pc) * o.refraction.unwrap_or(1.).max(0.),
                magnify: o.magnify.unwrap_or(0.).max(0.),
                blur_center: o.clear_blur.unwrap_or(0.35).max(0.),
                blur_edge: o.clear_blur_edge.unwrap_or(2.2).max(0.),
            },
            BendMode::Radial => Bend::Radial { amount: 0.065 * o.refraction.unwrap_or(1.).max(0.) },
            BendMode::Bezel => {
                let depth = match o.bend_depth {
                    None => (0.3 * w.min(h)).min(36.),
                    Some(d) => d.clamp(0., 1.) * w.min(h) / 2.,
                };
                Bend::Bezel {
                    depth,
                    bend: o.refraction.unwrap_or(2.) * 0.5 * depth,
                    zoom: o.zoom.unwrap_or(1.),
                    split: 0.2 * o.dispersion.unwrap_or(0.6).max(0.),
                    shine: o.rim_shine.unwrap_or(0.),
                }
            }
        };
        Refraction {
            bend,
            dispersion: o.dispersion.unwrap_or(0.12).max(0.),
            frost: (if dark_glass { o.dark.tint.unwrap_or(style.tint) } else { style.tint }).clamp(0., 1.),
            blur: style.blur.max(0.),
            blur_mix: o.frost_mix.unwrap_or(1.),
        }
    });

    // Light of a press on a button (GLOW), and the soft light under any press (LIGHT).
    let small = w <= 2. * h;
    let (reach_k, spread_k) = if small { (glow::SMALL_REACH, glow::SMALL_SPREAD) } else { (glow::REACH, glow::SPREAD) };
    let glow = (motion.glow > 0.004).then(|| Glow {
        x: motion.at.0,
        y: motion.at.1,
        r: h * (reach_k + spread_k * motion.spread.clamp(0., 1.)),
        amount: motion.glow * glow::AMOUNT,
        blob: 1.,
        halo: None,
    });
    let shine = motion.shine.x.clamp(0., 1.);
    let light = (shine > 0.).then(|| {
        let side = hx.max(hy);
        PointerLight {
            x: motion.at.0,
            y: motion.at.1,
            r: (light::SIZE * 2. * side).clamp(light::SIZE_MIN, light::SIZE_MIN.max(light::SIZE_MAX)),
            white: shine * lerp(light::STRENGTH_DARK, light::STRENGTH, smooth(0.25, 0.6, page.luma())).clamp(0., 1.),
        }
    });

    let width = w + 2. * pad_x;
    Lens {
        width,
        height: h + pad_top + pad_bottom,
        unit,
        cx: pad_x + w / 2.,
        cy: pad_top + h / 2.,
        hx,
        hy,
        corners: [radius; 4],
        body_x: 0.,
        droplet: None,
        droplets: vec![],
        blob: None,
        nears: vec![],
        bevel,
        band: style.corner.map(|_| lerp(DESIGN_HEIGHT * 0.42, 62., pc) * 0.35 * o.bend_depth.unwrap_or(1.).max(0.05)),
        shadow: 0.12 * lerp(0.55, 1., pc) * tuned_shadow.max(0.) / strength,
        shadow_softness: 34. * lerp(0.6, 1., pc) * o.shadow_softness.unwrap_or(1.).max(0.05),
        shadow_offset: 22. * lerp(0.5, 1., pc) * o.shadow_offset.unwrap_or(1.).max(0.),
        shadow_flush: o.shadow_flush.unwrap_or(false),
        strength,
        color,
        surface: page,
        edge_clear: 0.2,
        border,
        border_alpha,
        border_width: o.border_width.unwrap_or(1.),
        outline,
        refraction,
        reflection: clear.then_some(h),
        tune: Tune {
            rim: o.rim.unwrap_or(1.),
            rim_width: o.rim_width.unwrap_or(1.),
            fresnel: o.fresnel.unwrap_or(1.),
            inner: o.inner.unwrap_or(1.),
            reflection: o.reflection.unwrap_or(1.),
            caustic: o.caustic.unwrap_or(1.),
            mirror: o.mirror.unwrap_or(1.),
            bend_curve: o.bend_curve.unwrap_or(1.6),
            bend_depth: o.bend_depth.unwrap_or(1.),
            saturation: o.saturation.unwrap_or(1.),
            frost_edge: o.frost_edge.unwrap_or(1.),
        },
        light_angle: -std::f32::consts::FRAC_PI_2,
        light_mix: 0.,
        glow,
        light,
        window,
    }
}

/// Whether text on this glass should be light: the glass's own tone, as Liquid Glass UI's
/// `data-glass-tone`.
pub fn dark_tone(style: &GlassStyle, page: Rgb) -> bool {
    match style.material {
        Material::Clear => {
            let o = &style.optics;
            let luminance = page.luma();
            let tint = o.tint_color.or(if luminance > 0.5 { None } else { o.dark.tint_color }).unwrap_or(if luminance > 0.5 {
                Rgb::WHITE
            } else {
                Rgb::BLACK
            });
            tint.luma() <= 0.5
        }
        Material::Tinted(fill) => fill.luma() <= 0.5,
    }
}

/// The card's glass: a radial rim, a 3 px frost 1.5 times as saturated, under an 85% white
/// tint (62% of #282828 on a dark page, with a white line at 45% and a faint black outline).
/// No colour split and no light; the shadow is the card's own (see [`CARD_SHADOW`]).
pub fn card_style() -> GlassStyle {
    GlassStyle {
        material: Material::Clear,
        tint: 0.85,
        blur: 3.,
        corner: Some(28.),
        swell: false,
        optics: Optics {
            bend_mode: BendMode::Radial,
            border_color: Some(Rgb::BLACK),
            border_alpha: Some(0.),
            border_width: Some(0.95),
            outline_color: Some(Rgb::BLACK),
            outline_alpha: Some(0.),
            outline_width: Some(0.1),
            frost_mix: Some(1.),
            frost_edge: Some(1.),
            saturation: Some(1.5),
            refraction: Some(1.),
            bend_depth: Some(0.7),
            bend_curve: Some(12.),
            dispersion: Some(0.),
            magnify: Some(0.),
            light: Some(0.),
            cursor_light: Some(false),
            shadow: Some(0.),
            dark: DarkOptics {
                tint: Some(0.62),
                tint_color: Some(Rgb::hex(0x282828)),
                border_color: Some(Rgb::WHITE),
                border_alpha: Some(0.45),
                outline_color: Some(Rgb::BLACK),
                outline_alpha: Some(0.17),
            },
            ..Optics::default()
        },
    }
}

/// The card's drop shadow, two soft layers: (offset y, blur, alpha of black).
pub const CARD_SHADOW: [(f32, f32, f32); 2] = [(16.5, 36., 0.08), (26.4, 55.9, 0.08)];

/// A button's glass: a pill of clear glass at a 60% tint that swells under the pointer.
pub fn button_style() -> GlassStyle {
    GlassStyle::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_swells_the_button_and_its_light_fades_after() {
        let style = button_style();
        let mut m = Motion::default();
        let rest = build_lens(&style, (120., 40.), Rgb::WHITE, (800., 600.), &m);
        m.press((0., 0.), true);
        for _ in 0..30 {
            m.step(1. / 60., false);
        }
        let held = build_lens(&style, (120., 40.), Rgb::WHITE, (800., 600.), &m);
        assert!(held.hx > rest.hx && held.hy > rest.hy);
        assert!(held.glow.is_some() && held.light.is_some());
        m.release();
        let mut frames = 0;
        while m.step(1. / 60., false) {
            frames += 1;
            assert!(frames < 600, "never settles");
        }
        let after = build_lens(&style, (120., 40.), Rgb::WHITE, (800., 600.), &m);
        assert_eq!(after.hx, rest.hx);
        assert!(after.glow.is_none() && after.light.is_none());
    }

    #[test]
    fn a_card_is_still_and_unlit() {
        let style = card_style();
        let mut m = Motion::default();
        m.hover(true);
        m.press((0., 0.), false);
        for _ in 0..60 {
            m.step(1. / 60., false);
        }
        let lens = build_lens(&style, (300., 200.), Rgb::WHITE, (800., 600.), &m);
        assert_eq!((lens.hx, lens.hy), (150., 100.));
        assert!(lens.strength < 1e-3);
    }

    #[test]
    fn dark_pages_get_dark_glass() {
        assert!(!dark_tone(&card_style(), Rgb::WHITE));
        assert!(dark_tone(&card_style(), Rgb::hex(0x101014)));
        let lens = build_lens(&card_style(), (300., 200.), Rgb::hex(0x101014), (800., 600.), &Motion::default());
        assert_eq!(lens.color, Rgb::hex(0x282828));
        assert!(lens.border.is_some() && lens.outline.is_some());
        assert_eq!(lens.refraction.unwrap().frost, 0.62);
    }
}

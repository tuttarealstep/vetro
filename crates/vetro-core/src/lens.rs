//! One frame of one glass shape, and the parameters the shader reads from it.
//!
//! The fields follow Liquid Glass UI's `GlassLens` (`engine.ts`), and `params` follows the
//! part of its engine that sets the uniforms: the same scales and the same constants.
//! Lengths are logical pixels (CSS px there); the canvas is the area the shader draws on,
//! larger than the glass so its shadow fits.

use crate::color::Rgb;

/// The shading is designed for a lens this many units tall.
pub const DESIGN_HEIGHT: f32 = 120.;

/// How many vec4 the shader reads. Keep in step with `glass.wgsl`.
pub const PARAM_VEC4S: usize = 41;
/// Where `params` holds how far the glass has faded (1 − its element's opacity): `params[FADE]`.
pub const FADE: usize = 160;

/// How many neighbours one glass melts into (COHESION).
pub const MAX_NEARS: usize = 4;

/// A droplet that buds off the body, or melts into it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Droplet {
    /// Centre relative to the lens centre.
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// Softness of the gooey bridge.
    pub k: f32,
}

/// A second rounded box melted into the body (a menu swelling out of its button).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blob {
    /// Centre relative to the body's centre, half size, corner radius, bridge softness.
    pub x: f32,
    pub y: f32,
    pub hx: f32,
    pub hy: f32,
    pub r: f32,
    pub k: f32,
    /// Gathers the bridge into a neck around `x`, over `w`.
    pub neck: Option<(f32, f32)>,
    /// Fades the softness out towards the far edge: amount 0 to 1, reach.
    pub fade: Option<(f32, f32)>,
}

/// A glass this one melts into (COHESION): a rounded box, centre relative to the body's centre,
/// half size, corner radius, and the softness of the bridge between them (all px).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Near {
    pub x: f32,
    pub y: f32,
    pub hx: f32,
    pub hy: f32,
    pub r: f32,
    pub k: f32,
}

/// How the rim bends what is behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bend {
    /// Along the rim, as deep as the bevel (buttons).
    Edge { refract: f32, magnify: f32, blur_center: f32, blur_edge: f32 },
    /// Towards the centre by a share of the window, fading over the half size (cards).
    Radial { amount: f32 },
    /// Straight in from the rim, as light bends through a rounded bezel (Glisse).
    Bezel { depth: f32, bend: f32, zoom: f32, split: f32, shine: f32 },
}

/// Clear glass: it shows what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refraction {
    pub bend: Bend,
    /// Colour split at the rim.
    pub dispersion: f32,
    /// How much of the tint covers what shows through: 1 is the flat tint colour.
    pub frost: f32,
    /// Frosted blur: a gaussian deviation in px, like CSS `blur()`.
    pub blur: f32,
    /// How much of the frost shows over the sharp bend.
    pub blur_mix: f32,
}

/// Fine-tuning of the look; every value is a factor on the kit's own (1 = as designed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    pub rim: f32,
    pub rim_width: f32,
    pub fresnel: f32,
    pub inner: f32,
    pub reflection: f32,
    pub caustic: f32,
    pub mirror: f32,
    /// Falloff of the bend from the rim inwards, an exponent (1.6 by default, not a factor).
    pub bend_curve: f32,
    pub bend_depth: f32,
    pub saturation: f32,
    pub frost_edge: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            rim: 1.,
            rim_width: 1.,
            fresnel: 1.,
            inner: 1.,
            reflection: 1.,
            caustic: 1.,
            mirror: 1.,
            bend_curve: 1.6,
            bend_depth: 1.,
            saturation: 1.,
            frost_edge: 1.,
        }
    }
}

/// Light let in at one point (a press), relative to the body's centre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub amount: f32,
    /// How much of it a melted blob takes (0 to 1).
    pub blob: f32,
    /// Spill past the body's edge (true) or the blob's (false), and how much.
    pub halo: Option<(bool, f32)>,
}

/// The soft white light under a press: centre relative to the lens centre, radius, how white.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerLight {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub white: f32,
}

/// A line on the very edge of the glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub color: Rgb,
    pub alpha: f32,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lens {
    /// The canvas the shader draws on, in logical px.
    pub width: f32,
    pub height: f32,
    /// Logical px per design unit: the glass's height at rest over [`DESIGN_HEIGHT`].
    pub unit: f32,
    /// Body centre on the canvas, and half size.
    pub cx: f32,
    pub cy: f32,
    pub hx: f32,
    pub hy: f32,
    /// Corner radii: top left, top right, bottom right, bottom left.
    pub corners: [f32; 4],
    /// Horizontal shift of the body (it pulls back while a droplet separates).
    pub body_x: f32,
    pub droplet: Option<Droplet>,
    /// Up to four droplets budding off as a chain.
    pub droplets: Vec<Droplet>,
    pub blob: Option<Blob>,
    /// Neighbours it melts into, up to [`MAX_NEARS`]. Each glass draws its own side of the bridge.
    pub nears: Vec<Near>,
    /// Bevel width in design units.
    pub bevel: f32,
    /// Depth of the bend band in design units, when it must not follow the bevel.
    pub band: Option<f32>,
    pub shadow: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
    pub shadow_flush: bool,
    /// 0 = flat (no light or shadow), 1 = full glass lighting.
    pub strength: f32,
    /// Tint colour of clear glass, or the colour of tinted glass.
    pub color: Rgb,
    /// The colour of the page the glass lies on.
    pub surface: Rgb,
    /// How much the rim of tinted glass thins towards the surface.
    pub edge_clear: f32,
    pub border: Option<Rgb>,
    pub border_alpha: f32,
    pub border_width: f32,
    pub outline: Option<Outline>,
    /// `None`: tinted glass in its own colour.
    pub refraction: Option<Refraction>,
    /// The glass's height at rest when its rim mirrors what surrounds it (clear glass).
    pub reflection: Option<f32>,
    pub tune: Tune,
    /// Angle the rim light comes from (radians, y down), and how much it leans that way (0 to 1).
    pub light_angle: f32,
    pub light_mix: f32,
    pub glow: Option<Glow>,
    pub light: Option<PointerLight>,
    /// Width of the window in logical px: a radial bend is a share of it.
    pub window: (f32, f32),
}

/// What the rim mirrors of the page around the glass (Liquid Glass UI's MIRROR).
pub mod mirror {
    pub const LINE: f32 = 1.;
    pub const BAND: f32 = 0.7;
    pub const DEPTH: f32 = 0.58;
    pub const FALL: f32 = 1.;
    pub const SOFT: f32 = 1.;
    pub const GAIN: f32 = 1.8;
    pub const DIM: f32 = 0.65;
    pub const UNDER: f32 = 0.08;
    pub const UNDER_FULL: f32 = 0.24;
    pub const REACH: f32 = 0.55;
    pub const REACH_MIN: f32 = 24.;
    pub const REACH_MAX: f32 = 96.;
    pub const NEAR: f32 = 0.25;
    pub const MID: f32 = 0.35;
    pub const FAR: f32 = 0.4;
    pub const BOUNCE: f32 = 0.6;
    pub const TINT: f32 = 1.;
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0., 1.)
}

impl Lens {
    /// The shader's parameters, `PARAM_VEC4S` vec4 in a row, for a window at `scale` device
    /// pixels per logical pixel.
    pub fn params(&self, scale: f32) -> Vec<f32> {
        let mut p = vec![0f32; PARAM_VEC4S * 4];
        let mut set = |i: usize, v: [f32; 4]| p[i * 4..i * 4 + 4].copy_from_slice(&v);
        let unit = self.unit.max(1e-3);
        let du = |v: f32| v / unit;
        let r = self.refraction.as_ref();

        let radius_of = |c: f32| du(c.min(self.hx - 0.5).min(self.hy - 0.5).max(0.));
        let corners = self.corners.map(radius_of);
        let bezel = match r.map(|r| r.bend) {
            Some(Bend::Bezel { depth, bend, zoom, split, shine }) if depth > 0. => Some((depth, bend, zoom, split, shine)),
            _ => None,
        };
        let band = match (r, bezel) {
            (None, _) => 0.,
            (Some(_), Some((depth, ..))) => du(depth),
            (Some(_), None) => self.band.unwrap_or(0.),
        };
        let shortest = du((self.hx.min(self.hy) - 0.5).max(0.));
        let field = |c: f32| c.max(band).min(shortest);

        set(0, [unit * scale, 1. / unit, 1. / (unit * scale), if r.is_some() { 1. } else { 0. }]);
        set(1, [du(self.cx), du(self.cy), du(self.hx).max(0.5), du(self.hy).max(0.5)]);
        set(2, corners);
        set(3, corners.map(field));
        let drops = &self.droplets[..self.droplets.len().min(4)];
        set(4, [du(self.body_x), self.bevel.max(2.), band, drops.len() as f32]);
        let d = self.droplet.unwrap_or_default();
        set(5, [du(d.x), du(d.r), du(d.k), 0.]);
        for (i, d) in drops.iter().enumerate() {
            set(6 + i, [du(d.x), du(d.y), du(d.r), du(d.k)]);
        }
        let b = self.blob.unwrap_or_default();
        set(10, [du(b.x), du(b.y), du(b.hx), du(b.hy)]);
        let neck = b.neck.unwrap_or((0., 0.));
        set(11, [du(b.r), du(b.k), du(neck.0), du(neck.1)]);
        let fade = b.fade.unwrap_or((0., 0.5));
        let (sin, cos) = self.light_angle.sin_cos();
        set(12, [fade.0, fade.1, cos, sin]);

        let k = &self.tune;
        let s = self.strength;
        set(13, [0.55 * s * k.rim, 0.08 * s * k.caustic, 0.1 * s * k.inner, 0.3 * s * k.reflection]);
        set(14, [0.02 * s * k.reflection, k.rim_width.max(0.05), 0.02 * k.fresnel, self.light_mix]);
        set(15, [self.shadow * s, self.shadow_softness, self.shadow_offset, if self.shadow_flush { 1. } else { 0. }]);
        let [sr, sg, sb] = self.surface.0;
        set(16, [sr, sg, sb, self.edge_clear]);
        let outlined = match self.outline {
            Some(o) if o.alpha > 0. => o.width.max(0.),
            _ => 0.,
        };
        let [cr, cg, cb] = self.color.0;
        let line_width = if self.border.is_some() { du(self.border_width.max(0.) + outlined) } else { 0. };
        set(17, [cr, cg, cb, line_width]);
        let [br, bg, bb] = self.border.unwrap_or(self.color).0;
        set(18, [br, bg, bb, clamp01(self.border_alpha)]);
        let outline = self.outline.unwrap_or(Outline { color: self.color, alpha: 0., width: 0. });
        let [or, og, ob] = outline.color.0;
        set(19, [or, og, ob, if outlined > 0. { clamp01(outline.alpha) } else { 0. }]);

        let (refract, magnify, blur_center, blur_edge) = match r.map(|r| r.bend) {
            Some(Bend::Edge { refract, magnify, blur_center, blur_edge }) => (refract, magnify, blur_center, blur_edge),
            _ => (0., 0., 0., 0.),
        };
        set(20, [du(outlined), refract, magnify, r.map_or(0., |r| r.dispersion)]);
        // The blur level follows screen density (reference: 2.27 device px per design unit).
        let blur_shift = ((unit * scale) / 2.27).max(1e-3).log2();
        set(21, [blur_center, blur_edge, blur_shift, r.map_or(0., |r| r.frost)]);
        set(
            22,
            [du(r.map_or(0., |r| r.blur.max(0.))), clamp01(r.map_or(1., |r| r.blur_mix)), k.frost_edge.max(0.05), k.saturation.max(0.)],
        );
        let radial = match r.map(|r| r.bend) {
            Some(Bend::Radial { amount }) => amount.max(0.),
            _ => 0.,
        };
        set(23, [k.bend_curve.max(0.05), 0.35 * k.bend_depth.max(0.05), du(radial * self.window.0), du(radial * self.window.1)]);
        let (bezel_v, shine) = match bezel {
            Some((depth, bend, zoom, split, shine)) => ([du(depth), du(bend), zoom.clamp(0.25, 8.), split.max(0.)], clamp01(shine)),
            None => ([0., 0., 1., 0.], 0.),
        };
        set(24, bezel_v);
        let glow = self.glow.unwrap_or_default();
        let halo = match glow.halo {
            Some((true, amount)) => [1., clamp01(amount)],
            Some((false, amount)) if self.blob.is_some() => [2., clamp01(amount)],
            Some((false, amount)) => [1., clamp01(amount)],
            None => [0., 0.],
        };
        set(25, [shine, if self.glow.is_some() { clamp01(glow.blob) } else { 1. }, halo[0], halo[1]]);
        set(26, [du(glow.x), du(glow.y), du(glow.r), glow.amount.max(0.)]);
        let light = self.light.unwrap_or(PointerLight { r: 1., ..Default::default() });
        set(27, [du(light.x), du(light.y), du(light.r), light.white]);

        // What the rim mirrors: clear glass only.
        let clear = if r.is_some() { 1. } else { 0. };
        let reached =
            self.reflection.map_or(0., |h| (h * mirror::REACH).clamp(mirror::REACH_MIN, mirror::REACH_MIN.max(mirror::REACH_MAX)));
        let amount = if self.reflection.is_some() { k.mirror.max(0.) * clear } else { 0. };
        let deep = mirror::DEPTH.max(0.01) * self.hx.min(self.hy).min(if reached > 0. { reached } else { f32::INFINITY }).max(1.) / unit;
        set(28, [clamp01(mirror::LINE) * amount, mirror::BAND * amount, deep, clamp01(mirror::DIM)]);
        let shares = (mirror::NEAR + mirror::MID + mirror::FAR).max(1e-3);
        set(29, [mirror::NEAR / shares, mirror::MID / shares, mirror::FAR / shares, mirror::GAIN.max(0.)]);
        set(30, [mirror::BOUNCE.max(0.), clamp01(mirror::TINT) * clear, mirror::FALL.max(0.05), du(mirror::SOFT.max(0.) * reached)]);
        let nears = &self.nears[..self.nears.len().min(MAX_NEARS)];
        set(31, [mirror::UNDER.max(0.), mirror::UNDER_FULL.max(mirror::UNDER + 1e-3), du(reached), nears.len() as f32]);
        for (i, n) in nears.iter().enumerate() {
            set(32 + i, [du(n.x), du(n.y), du(n.hx.max(0.5)), du(n.hy.max(0.5))]);
            set(36 + i, [du(n.r.min(n.hx).min(n.hy).max(0.)), du(n.k.max(1e-3)), 0., 0.]);
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pill() -> Lens {
        Lens {
            width: 160.,
            height: 80.,
            unit: 40. / DESIGN_HEIGHT,
            cx: 80.,
            cy: 36.,
            hx: 60.,
            hy: 20.,
            corners: [20.; 4],
            body_x: 0.,
            droplet: None,
            droplets: vec![],
            blob: None,
            nears: vec![],
            bevel: 50.,
            band: None,
            shadow: 0.12,
            shadow_softness: 34.,
            shadow_offset: 22.,
            shadow_flush: false,
            strength: 1.,
            color: Rgb::WHITE,
            surface: Rgb::hex(0xf0f0f0),
            edge_clear: 0.2,
            border: None,
            border_alpha: 1.,
            border_width: 1.,
            outline: None,
            refraction: None,
            reflection: None,
            tune: Tune::default(),
            light_angle: -std::f32::consts::FRAC_PI_2,
            light_mix: 0.,
            glow: None,
            light: None,
            window: (800., 600.),
        }
    }

    #[test]
    fn params_fill_the_layout_the_shader_reads() {
        let p = pill().params(2.);
        assert_eq!(p.len(), PARAM_VEC4S * 4);
        assert!(p.iter().all(|v| v.is_finite()));
        // Device px per design unit, then the centre in design units.
        assert!((p[0] - 40. / 120. * 2.).abs() < 1e-5);
        assert!((p[4] - 80. / (40. / 120.)).abs() < 1e-3);
        // Tinted glass is not textured and mirrors nothing.
        assert_eq!(p[3], 0.);
        assert_eq!(p[28 * 4], 0.);
    }

    #[test]
    fn corners_never_exceed_the_half_size() {
        let mut lens = pill();
        lens.corners = [999.; 4];
        let p = lens.params(1.);
        let shortest = (20. - 0.5) / lens.unit;
        assert!(p[8..12].iter().all(|c| (*c - shortest).abs() < 1e-3));
    }
}

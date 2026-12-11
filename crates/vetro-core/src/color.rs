//! Colours as the shader takes them: gamma-encoded RGB, 0 to 1.

/// A gamma-encoded RGB colour, each channel 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub [f32; 3]);

impl Rgb {
    pub const WHITE: Rgb = Rgb([1., 1., 1.]);
    pub const BLACK: Rgb = Rgb([0., 0., 0.]);

    /// From `0xRRGGBB`.
    pub const fn hex(value: u32) -> Rgb {
        Rgb([((value >> 16) & 0xff) as f32 / 255., ((value >> 8) & 0xff) as f32 / 255., (value & 0xff) as f32 / 255.])
    }

    /// Luma of the gamma-encoded values (Rec. 709 weights), as the shader and Liquid Glass UI
    /// use it to tell a light page from a dark one.
    pub fn luma(self) -> f32 {
        let [r, g, b] = self.0;
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let [a, b, c] = self.0;
        let [x, y, z] = other.0;
        Rgb([a + (x - a) * t, b + (y - b) * t, c + (z - c) * t])
    }

    /// WCAG relative luminance (linear light).
    pub fn relative_luminance(self) -> f32 {
        let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        let [r, g, b] = self.0.map(lin);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// WCAG contrast ratio between two opaque colours, 1 to 21.
    pub fn contrast(self, other: Rgb) -> f32 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wcag_known_values() {
        assert!((Rgb::WHITE.contrast(Rgb::BLACK) - 21.).abs() < 0.01);
        // #767676 on white is the classic 4.54:1.
        assert!((Rgb::hex(0x767676).contrast(Rgb::WHITE) - 4.54).abs() < 0.02);
    }
}

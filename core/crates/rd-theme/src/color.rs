//! Colours as theme files write them: `#RRGGBB` or `#RRGGBBAA` (CSS order,
//! alpha last). In memory and across the bridge a colour is `0xAARRGGBB`,
//! the layout Flutter's `Color(int)` takes.

use std::fmt;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};

/// One colour, stored as `0xAARRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub const fn argb(self) -> u32 {
        self.0
    }

    pub const fn alpha(self) -> u8 {
        (self.0 >> 24) as u8
    }

    /// The same colour with its alpha multiplied by `factor` (clamped to 0–1).
    pub fn scale_alpha(self, factor: f64) -> Self {
        let a = (f64::from(self.alpha()) * factor.clamp(0.0, 1.0)).round() as u32;
        Self((self.0 & 0x00FF_FFFF) | (a.min(255) << 24))
    }

    /// The same colour with at least `opacity` (0–1) alpha.
    pub fn at_least_opacity(self, opacity: f64) -> Self {
        let min = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        let a = u32::from(self.alpha()).max(min);
        Self((self.0 & 0x00FF_FFFF) | (a << 24))
    }

    /// The same colour with exactly `opacity` (0–1) alpha.
    pub fn with_opacity(self, opacity: f64) -> Self {
        let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        Self((self.0 & 0x00FF_FFFF) | (a << 24))
    }

    /// `t` (0–1) of the way from this colour to `other`, in RGB; the alpha
    /// is this colour's.
    pub fn mix(self, other: Color, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let ch = |c: u32, shift: u32| f64::from((c >> shift) & 0xFF);
        let mut out = self.0 & 0xFF00_0000;
        for shift in [16, 8, 0] {
            let v = ch(self.0, shift) + (ch(other.0, shift) - ch(self.0, shift)) * t;
            out |= (v.round() as u32).min(255) << shift;
        }
        Self(out)
    }

    /// WCAG 2 relative luminance (alpha ignored).
    pub fn luminance(self) -> f64 {
        let lin = |shift: u32| {
            let c = f64::from((self.0 >> shift) & 0xFF) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(16) + 0.7152 * lin(8) + 0.0722 * lin(0)
    }

    /// WCAG 2 contrast ratio between two opaque colours (1–21).
    pub fn contrast(self, other: Color) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Parses `#RRGGBB` or `#RRGGBBAA`, either case.
    pub fn parse(s: &str) -> Result<Self, String> {
        let hex = s
            .strip_prefix('#')
            .ok_or_else(|| format!("colour {s:?} must start with #"))?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("colour {s:?} is not hexadecimal"));
        }
        let v = u32::from_str_radix(hex, 16).map_err(|e| format!("colour {s:?}: {e}"))?;
        match hex.len() {
            6 => Ok(Self(0xFF00_0000 | v)),
            8 => Ok(Self(v.rotate_right(8))),
            _ => Err(format!("colour {s:?} must be #RRGGBB or #RRGGBBAA")),
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rgba = self.0.rotate_left(8);
        if self.alpha() == 0xFF {
            write!(f, "#{:06X}", rgba >> 8)
        } else {
            write!(f, "#{rgba:08X}")
        }
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Color::parse(&s).map_err(de::Error::custom)
    }
}

/// A gradient: one or more colours, evenly spread. A single colour is a
/// solid fill. Theme files write a list (`["#3D6BFF", "#A95CFF"]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Gradient(pub Vec<Color>);

/// Gradients longer than this are cut (a theme typo, not a design).
pub const MAX_GRADIENT_STOPS: usize = 8;

impl Gradient {
    pub fn colors(&self) -> &[Color] {
        &self.0
    }

    /// The colour used where a single one is needed: the first stop.
    pub fn primary(&self) -> Color {
        self.0[0]
    }

    /// The middle stop (the first, for one or two colours).
    pub fn middle(&self) -> Color {
        self.0[(self.0.len() - 1) / 2]
    }

    pub fn last(&self) -> Color {
        self.0[self.0.len() - 1]
    }
}

impl<'de> Deserialize<'de> for Gradient {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let colors = Vec::<Color>::deserialize(d)?;
        if colors.is_empty() {
            return Err(de::Error::custom("a gradient needs at least one colour"));
        }
        if colors.len() > MAX_GRADIENT_STOPS {
            return Err(de::Error::custom(format!(
                "a gradient has at most {MAX_GRADIENT_STOPS} colours"
            )));
        }
        Ok(Self(colors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_hex_into_argb() {
        // (text, ARGB, written back)
        let table = [
            ("#3D6BFF", 0xFF3D_6BFF, "#3D6BFF"),
            ("#3d6bff", 0xFF3D_6BFF, "#3D6BFF"),
            ("#FFFFFF8C", 0x8CFF_FFFF, "#FFFFFF8C"),
            ("#00000000", 0x0000_0000, "#00000000"),
            ("#151A2D1F", 0x1F15_1A2D, "#151A2D1F"),
            ("#FF6B8BFF", 0xFFFF_6B8B, "#FF6B8B"),
        ];
        for (text, argb, back) in table {
            let c = Color::parse(text).unwrap();
            assert_eq!(c.argb(), argb, "{text}");
            assert_eq!(c.to_string(), back, "{text}");
        }
    }

    #[test]
    fn rejects_malformed_colours() {
        for bad in [
            "3D6BFF",
            "#3D6BF",
            "#3D6BFF0",
            "#GGGGGG",
            "#",
            "",
            "#+1234567",
        ] {
            assert!(Color::parse(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn alpha_helpers() {
        let c = Color(0x8000_0000);
        assert_eq!(c.scale_alpha(0.5).argb(), 0x4000_0000);
        assert_eq!(c.scale_alpha(2.0).argb(), 0x8000_0000);
        assert_eq!(c.at_least_opacity(1.0).argb(), 0xFF00_0000);
        assert_eq!(c.at_least_opacity(0.25).argb(), 0x8000_0000);
    }

    #[test]
    fn mixing_and_contrast() {
        let black = Color(0xFF00_0000);
        let white = Color(0xFFFF_FFFF);
        assert_eq!(black.mix(white, 0.5), Color(0xFF80_8080));
        assert_eq!(Color(0x8000_0000).mix(white, 1.0), Color(0x80FF_FFFF));
        assert_eq!(white.with_opacity(0.5).argb(), 0x80FF_FFFF);
        assert!((black.contrast(white) - 21.0).abs() < 1e-9);
        assert!((white.contrast(white) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn gradients_need_one_to_eight_colours() {
        let g: Gradient = serde_json::from_str(r##"["#000000", "#FF0000", "#00FF00"]"##).unwrap();
        assert_eq!(g.primary(), Color(0xFF00_0000));
        assert_eq!(g.middle(), Color(0xFFFF_0000));
        assert_eq!(g.last(), Color(0xFF00_FF00));
        assert!(serde_json::from_str::<Gradient>("[]").is_err());
        assert!(
            serde_json::from_str::<Gradient>(&format!("[{}]", ["\"#000000\""; 9].join(",")))
                .is_err()
        );
    }
}

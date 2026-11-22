use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::util::{hsl, oklab};

/// A non-premultiplied sRGB colour. Serialised as `#rrggbb` or `#rrggbbaa`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("`{0}` is not a #rgb, #rrggbb or #rrggbbaa colour")]
pub struct ColorParseError(String);

impl Rgba {
    pub const WHITE: Self = Self::hex(0xFFFFFF);
    pub const BLACK: Self = Self::hex(0x000000);

    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
            a: 255,
        }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn opacity(self) -> f32 {
        f32::from(self.a) / 255.0
    }

    pub fn to_hsl(self) -> [f32; 3] {
        hsl::from_rgb([self.r, self.g, self.b].map(|channel| f32::from(channel) / 255.0))
    }

    pub fn from_hsl(hue_saturation_lightness: [f32; 3], a: u8) -> Self {
        let [r, g, b] = hsl::to_rgb(hue_saturation_lightness)
            .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self { r, g, b, a }
    }

    pub fn to_hsv(self) -> [f32; 3] {
        crate::util::hsv::from_rgb(
            [self.r, self.g, self.b].map(|channel| f32::from(channel) / 255.0),
        )
    }

    pub fn from_hsv(hue_saturation_value: [f32; 3], a: u8) -> Self {
        let [r, g, b] = crate::util::hsv::to_rgb(hue_saturation_value)
            .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self { r, g, b, a }
    }

    /// `[lightness, chroma, hue°]` in OKLCH.
    pub fn to_oklch(self) -> oklab::Lch {
        oklab::to_lch(oklab::from_rgb(
            [self.r, self.g, self.b].map(|channel| f32::from(channel) / 255.0),
        ))
    }

    /// The sRGB colour nearest to `lch`, keeping its lightness and hue.
    pub fn from_oklch(lch: oklab::Lch, a: u8) -> Self {
        let [r, g, b] = oklab::fit_to_srgb(lch).map(|channel| (channel * 255.0).round() as u8);
        Self { r, g, b, a }
    }

    /// Moves lightness by `lightness` (`-1..=1`) and rotates hue by `hue` degrees.
    pub fn shade(self, lightness: f32, hue: f32) -> Self {
        let [h, s, l] = self.to_hsl();
        Self::from_hsl([h + hue, s, (l + lightness).clamp(0.0, 1.0)], self.a)
    }

    /// Spread between the strongest and weakest channel, in `0..=1`. Unlike
    /// HSL saturation it stays near zero for near-black and near-white.
    pub fn chroma(self) -> f32 {
        let (high, low) = (
            self.r.max(self.g).max(self.b),
            self.r.min(self.g).min(self.b),
        );
        f32::from(high - low) / 255.0
    }

    /// Relative luminance in `0..=1` (Rec. 709 weights on the encoded values).
    pub fn luminance(self) -> f32 {
        (0.2126 * f32::from(self.r) + 0.7152 * f32::from(self.g) + 0.0722 * f32::from(self.b))
            / 255.0
    }

    /// `#rrggbb` without alpha, for SVG 1.1 paint attributes.
    pub fn rgb_hex(self) -> RgbHex {
        RgbHex(self)
    }
}

pub struct RgbHex(Rgba);

impl fmt::Display for RgbHex {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Rgba { r, g, b, .. } = self.0;
        write!(formatter, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.rgb_hex())?;
        if self.a != 255 {
            write!(formatter, "{:02x}", self.a)?;
        }
        Ok(())
    }
}

impl FromStr for Rgba {
    type Err = ColorParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || ColorParseError(text.to_owned());
        let digits = text.trim().strip_prefix('#').ok_or_else(invalid)?;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let value = u32::from_str_radix(digits, 16).map_err(|_| invalid())?;
        match digits.len() {
            3 => {
                let expand = |nibble: u32| ((nibble & 0xF) * 0x11) as u8;
                Ok(Self {
                    r: expand(value >> 8),
                    g: expand(value >> 4),
                    b: expand(value),
                    a: 255,
                })
            }
            6 => Ok(Self::hex(value)),
            8 => Ok(Self::hex(value >> 8).with_alpha(value as u8)),
            _ => Err(invalid()),
        }
    }
}

impl TryFrom<String> for Rgba {
    type Error = ColorParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Rgba> for String {
    fn from(color: Rgba) -> Self {
        color.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_hex_forms() {
        assert_eq!("#fff".parse(), Ok(Rgba::WHITE));
        assert_eq!("#475AFA".parse(), Ok(Rgba::hex(0x475AFA)));
        assert_eq!("#475afa80".parse::<Rgba>().map(|c| c.a), Ok(0x80));
        assert!("475afa".parse::<Rgba>().is_err());
        assert!("#12345".parse::<Rgba>().is_err());
        assert_eq!(Rgba::hex(0x475AFA).to_string(), "#475afa");
        assert_eq!(
            Rgba::hex(0x475AFA).with_alpha(0x80).to_string(),
            "#475afa80"
        );
    }

    #[test]
    fn shading_moves_lightness_only() {
        let base = Rgba::hex(0x475AFA);
        assert!(base.shade(0.1, 0.0).luminance() > base.luminance());
        assert!(base.shade(-0.1, 0.0).luminance() < base.luminance());
        assert_eq!(base.shade(0.0, 0.0), base);
    }
}

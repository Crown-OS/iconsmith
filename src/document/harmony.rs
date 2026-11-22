//! An enclosure colour that belongs to the artwork, as in the reference
//! gallery: a lime glyph on deep green, a yellow face on orange, a navy
//! glyph on a pale tint of its own blue.
//!
//! The enclosure shares the artwork's dominant hue and steps its lightness
//! away from that of the artwork's coloured area. Stepping darker also turns the hue away from
//! yellow, the way painters shade, so yellows deepen to amber and limes
//! to green instead of to olive.

use serde::{Deserialize, Serialize};

use super::{Appearance, Document, Fill, Rgba, Swatch, Unit};

/// Below this share of coloured area the artwork is monochrome, and the
/// enclosure keeps whatever colour it has.
const MIN_COLORED_SHARE: f32 = 0.15;
/// Below this hue agreement the artwork is multicoloured, and only a neutral
/// enclosure flatters every hue.
const MIN_HUE_FOCUS: f32 = 0.55;
/// Artwork at least this light sits on a deeper enclosure, darker artwork on a paler one.
const LIGHT_ARTWORK: f32 = 0.55;
const MIN_STEP: f32 = 0.08;
const CONTRAST_STEP: f32 = 0.4;
/// Dark artwork needs a longer step to read against a pale tint.
const PALE_EXTRA_STEP: f32 = 0.3;
const PALE_CHROMA: f32 = 0.45;
const MIN_LIGHTNESS: f32 = 0.2;
const MAX_LIGHTNESS: f32 = 0.97;
const YELLOW_HUE: f32 = 100.0;
/// Degrees the hue turns away from yellow per unit of darkening: further
/// towards orange than towards green, since a dark yellow reads as brown
/// long before a dark lime reads as olive.
const WARM_TURN: f32 = 200.0;
const COOL_TURN: f32 = 120.0;
/// Steps beyond the default contrast only darken; turning further would
/// carry a yellow past orange into red.
const MAX_TURN_STEP: f32 = MIN_STEP + CONTRAST_STEP * 0.4;
const CHROMA_BOOST: f32 = 1.1;
const CHROMA_RANGE: (f32, f32) = (0.04, 0.22);
const NEUTRAL_CHROMA: f32 = 0.008;
const NEUTRAL_LIGHT: f32 = 0.965;
const NEUTRAL_DARK: f32 = 0.28;
/// Multicoloured artwork lighter than this gets the dark neutral.
const PALE_ARTWORK: f32 = 0.8;

/// How the enclosure follows the artwork. A background without one keeps
/// the colour it was given.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Harmony {
    /// How far the enclosure's lightness steps away from the artwork's.
    pub contrast: Unit,
    /// Degrees added to the derived hue.
    pub hue_shift: f32,
}

impl Harmony {
    pub const DEFAULT: Self = Self {
        contrast: Unit::new(0.4),
        hue_shift: 0.0,
    };

    /// The enclosure colour for artwork painting `swatch`, or `None` when
    /// the artwork has no colour to follow.
    pub fn enclosure(self, swatch: Swatch) -> Option<Rgba> {
        if swatch.coverage() <= 0.0 || swatch.colored_share() < MIN_COLORED_SHARE {
            return None;
        }
        let lightness = swatch.lightness();
        let hue = swatch.hue();
        if swatch.hue_focus() < MIN_HUE_FOCUS {
            let neutral = if lightness > PALE_ARTWORK {
                NEUTRAL_DARK
            } else {
                NEUTRAL_LIGHT
            };
            return Some(Rgba::from_oklch(
                [neutral, NEUTRAL_CHROMA, hue + self.hue_shift],
                255,
            ));
        }
        let lightness = swatch.colored_lightness();
        let step = MIN_STEP + CONTRAST_STEP * self.contrast.get();
        let chroma = (swatch.chroma() * CHROMA_BOOST).clamp(CHROMA_RANGE.0, CHROMA_RANGE.1);
        let lch = if lightness >= LIGHT_ARTWORK {
            [lightness - step, chroma, hue + turn_from_yellow(hue, step)]
        } else {
            [
                lightness + step + PALE_EXTRA_STEP,
                chroma * PALE_CHROMA,
                hue,
            ]
        };
        Some(Rgba::from_oklch(
            [
                lch[0].clamp(MIN_LIGHTNESS, MAX_LIGHTNESS),
                lch[1],
                lch[2] + self.hue_shift,
            ],
            255,
        ))
    }
}

impl Default for Harmony {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The hue turn that darkening by `step` earns: largest next to yellow,
/// fading quickly to nothing opposite it.
fn turn_from_yellow(hue: f32, step: f32) -> f32 {
    let from_yellow = (hue - YELLOW_HUE + 180.0).rem_euclid(360.0) - 180.0;
    let turn = if from_yellow < 0.0 {
        -WARM_TURN
    } else {
        COOL_TURN
    };
    turn * step.min(MAX_TURN_STEP) * (1.0 - from_yellow.abs() / 180.0).powi(2)
}

impl Document {
    /// The colours every visible layer paints in the default appearance.
    pub fn artwork_swatch(&self) -> Swatch {
        self.layers()
            .filter(|(group, layer)| !group.hidden && !layer.hidden)
            .filter_map(|(group, layer)| {
                let asset = self.assets.get(&layer.asset)?.swatch();
                let opacity = group.opacity.get() * layer.opacity.get();
                let painted = match layer.fill_for(Appearance::Default) {
                    None => asset,
                    Some(fill) => {
                        let (from, to, _) = fill.stops();
                        let half = asset.coverage() / 2.0;
                        Swatch::flat(from, half) + Swatch::flat(to, half)
                    }
                };
                Some(painted.scaled(opacity))
            })
            .fold(Swatch::default(), |sum, swatch| sum + swatch)
    }

    /// Recolours an automatic enclosure that follows the artwork. Other
    /// fills, and artwork without colour, leave it as it is.
    pub fn match_artwork(&mut self) {
        let background = &self.background;
        let (Some(harmony), Fill::Automatic(_, shading)) = (background.harmony, background.fill)
        else {
            return;
        };
        if let Some(color) = harmony.enclosure(self.artwork_swatch()) {
            self.background.fill = Fill::Automatic(color, shading);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enclosure_for(hex: u32) -> Rgba {
        Harmony::DEFAULT
            .enclosure(Swatch::flat(Rgba::hex(hex), 0.3))
            .expect("coloured artwork")
    }

    fn lightness(color: Rgba) -> f32 {
        color.to_oklch()[0]
    }

    #[test]
    fn the_enclosure_separates_from_the_artwork_in_both_directions() {
        for hex in [0xDDFF4A, 0xFFD60A, 0xFF375F, 0x30B0C7, 0x1E2A78, 0x5B2C00] {
            let artwork = lightness(Rgba::hex(hex));
            let enclosure = lightness(enclosure_for(hex));
            assert!(
                (artwork - enclosure).abs() > 0.15,
                "#{hex:06x}: artwork {artwork:.2}, enclosure {enclosure:.2}"
            );
        }
        assert!(lightness(enclosure_for(0x1E2A78)) > lightness(Rgba::hex(0x1E2A78)));
        assert!(lightness(enclosure_for(0xDDFF4A)) < lightness(Rgba::hex(0xDDFF4A)));
    }

    #[test]
    fn white_detail_does_not_lighten_a_dark_glyph() {
        let navy = Rgba::hex(0x1E2A78);
        let two_tone = Swatch::flat(navy, 0.2) + Swatch::flat(Rgba::WHITE, 0.15);
        let enclosure = Harmony::DEFAULT.enclosure(two_tone).expect("coloured");
        assert!(lightness(enclosure) > lightness(navy) + 0.15, "{enclosure}");
    }

    #[test]
    fn deeper_yellows_turn_to_amber_and_limes_to_green() {
        let hue = |color: Rgba| color.to_oklch()[2];
        assert!(hue(enclosure_for(0xFFD60A)) < hue(Rgba::hex(0xFFD60A)) - 30.0);
        assert!(hue(enclosure_for(0xDDFF4A)) > hue(Rgba::hex(0xDDFF4A)) + 10.0);
    }

    #[test]
    fn contrast_widens_the_step() {
        let lime = Swatch::flat(Rgba::hex(0xDDFF4A), 0.3);
        let soft = Harmony {
            contrast: Unit::ZERO,
            ..Harmony::DEFAULT
        };
        let strong = Harmony {
            contrast: Unit::FULL,
            ..Harmony::DEFAULT
        };
        let darkness = |harmony: Harmony| harmony.enclosure(lime).map(lightness);
        assert!(darkness(strong) < darkness(soft));
        let hue = |harmony: Harmony| {
            harmony
                .enclosure(Swatch::flat(Rgba::hex(0xFFD60A), 0.3))
                .map(|color| color.to_oklch()[2])
        };
        let drift = hue(strong)
            .zip(hue(Harmony::DEFAULT))
            .map(|(a, b)| (a - b).abs());
        assert!(drift < Some(6.0), "only darker, not redder: {drift:?}");
    }

    #[test]
    fn monochrome_artwork_has_nothing_to_follow_and_rainbows_get_a_neutral() {
        assert_eq!(
            Harmony::DEFAULT.enclosure(Swatch::flat(Rgba::hex(0x1C1C1E), 0.3)),
            None
        );
        let rainbow = [0xEA4335, 0x4285F4, 0x34A853, 0xFBBC05]
            .into_iter()
            .map(|hex| Swatch::flat(Rgba::hex(hex), 0.1))
            .fold(Swatch::default(), |sum, swatch| sum + swatch);
        let neutral = Harmony::DEFAULT.enclosure(rainbow).expect("coloured");
        assert!(neutral.chroma() < 0.05, "{neutral}");
    }
}

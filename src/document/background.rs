use serde::{Deserialize, Serialize};

use super::{Appearance, Effects, Fill, Harmony, Rgba, Shading, Variants};

const DARK_FILL: Fill = Fill::Automatic(Rgba::hex(0x2C2C31), Shading::DEFAULT);
const MONO_FILL: Fill = Fill::Automatic(Rgba::hex(0x4A4A50), Shading::DEFAULT);

/// The base shape's paint. Its effects light the enclosure itself: the drop
/// shadow under the icon, the rim around it and the grain across it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Background {
    pub fill: Fill,
    #[serde(default)]
    pub effects: Effects,
    #[serde(default, skip_serializing_if = "Variants::is_empty")]
    pub variants: Variants,
    /// Set while an automatic fill follows the artwork's colours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harmony: Option<Harmony>,
}

impl Background {
    pub fn new(fill: Fill, effects: Effects) -> Self {
        Self {
            fill,
            effects,
            variants: Variants::default(),
            harmony: None,
        }
    }

    /// Dark and mono fall back to neutral enclosures, not to the default fill.
    pub fn fill_for(&self, appearance: Appearance) -> Fill {
        let fallback = match appearance {
            Appearance::Default => self.fill,
            Appearance::Dark => DARK_FILL,
            Appearance::Mono => MONO_FILL,
        };
        self.variants
            .get(appearance)
            .and_then(|variant| variant.fill)
            .unwrap_or(fallback)
    }
}

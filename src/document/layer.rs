use serde::{Deserialize, Serialize};

use super::{Appearance, AssetName, Effects, Fill, Position, Unit, Variants};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub asset: AssetName,
    /// `None` paints the asset with its own colours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
    #[serde(default = "Unit::full")]
    pub opacity: Unit,
    #[serde(default)]
    pub blend: BlendMode,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub position: Position,
    #[serde(default)]
    pub effects: Effects,
    #[serde(default, skip_serializing_if = "Variants::is_empty")]
    pub variants: Variants,
}

impl Layer {
    pub fn new(name: impl Into<String>, asset: AssetName) -> Self {
        Self {
            name: name.into(),
            asset,
            fill: None,
            opacity: Unit::FULL,
            blend: BlendMode::default(),
            hidden: false,
            position: Position::default(),
            effects: Effects::default(),
            variants: Variants::default(),
        }
    }

    pub fn fill_for(&self, appearance: Appearance) -> Option<Fill> {
        self.variants
            .get(appearance)
            .and_then(|variant| variant.fill)
            .or(self.fill)
    }

    pub fn opacity_for(&self, appearance: Appearance) -> Unit {
        self.variants
            .get(appearance)
            .and_then(|variant| variant.opacity)
            .unwrap_or(self.opacity)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    SoftLight,
    HardLight,
}

impl BlendMode {
    pub const ALL: [Self; 8] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Darken,
        Self::Lighten,
        Self::SoftLight,
        Self::HardLight,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Multiply => "Multiply",
            Self::Screen => "Screen",
            Self::Overlay => "Overlay",
            Self::Darken => "Darken",
            Self::Lighten => "Lighten",
            Self::SoftLight => "Soft Light",
            Self::HardLight => "Hard Light",
        }
    }

    /// The CSS `mix-blend-mode` keyword.
    pub const fn css(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
            Self::SoftLight => "soft-light",
            Self::HardLight => "hard-light",
        }
    }
}

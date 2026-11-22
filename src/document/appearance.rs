use serde::{Deserialize, Serialize};

use super::{Fill, Unit};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Appearance {
    #[default]
    Default,
    Dark,
    Mono,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::Default, Self::Dark, Self::Mono];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Dark => "Dark",
            Self::Mono => "Mono",
        }
    }

    /// Appended to the icon name of exported files: `name`, `name-dark`, `name-mono`.
    pub const fn file_suffix(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::Dark => "-dark",
            Self::Mono => "-mono",
        }
    }
}

/// Values that replace the default ones in one appearance. `None` inherits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Override {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<Unit>,
}

impl Override {
    pub fn is_empty(&self) -> bool {
        self.fill.is_none() && self.opacity.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variants {
    #[serde(skip_serializing_if = "Override::is_empty")]
    pub dark: Override,
    #[serde(skip_serializing_if = "Override::is_empty")]
    pub mono: Override,
}

impl Variants {
    pub fn is_empty(&self) -> bool {
        self.dark.is_empty() && self.mono.is_empty()
    }

    /// The override for `appearance`; the default appearance has none.
    pub fn get(&self, appearance: Appearance) -> Option<&Override> {
        match appearance {
            Appearance::Default => None,
            Appearance::Dark => Some(&self.dark),
            Appearance::Mono => Some(&self.mono),
        }
    }

    pub fn get_mut(&mut self, appearance: Appearance) -> Option<&mut Override> {
        match appearance {
            Appearance::Default => None,
            Appearance::Dark => Some(&mut self.dark),
            Appearance::Mono => Some(&mut self.mono),
        }
    }
}

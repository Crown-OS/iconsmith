use serde::{Deserialize, Serialize};

/// The enclosure every layer is clipped to. Linux icon themes have no
/// system-wide mask, so the shape is baked into the icon itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BaseShape {
    /// Shapes older bundles may still name open as the squircle.
    #[default]
    #[serde(alias = "FullBleed", alias = "Transparent")]
    Squircle,
    Circle,
}

impl BaseShape {
    pub const ALL: [Self; 2] = [Self::Squircle, Self::Circle];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Squircle => "Squircle",
            Self::Circle => "Circle",
        }
    }
}

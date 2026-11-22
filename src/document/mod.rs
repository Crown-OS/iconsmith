//! The editable icon: everything `icon.ron` stores plus the SVG assets it names.

mod appearance;
mod asset;
mod background;
mod color;
mod effects;
mod fill;
mod group;
mod harmony;
mod layer;
mod shape;
mod swatch;
mod unit;

use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub use appearance::{Appearance, Override, Variants};
pub use asset::{Asset, AssetError, AssetName, AssetNameError, Assets};
pub use background::Background;
pub use color::{ColorParseError, RgbHex, Rgba};
pub use effects::{EffectKind, Effects};
pub use fill::{Fill, Shading};
pub use group::{Group, Position};
pub use harmony::Harmony;
pub use layer::{BlendMode, Layer};
pub use shape::BaseShape;
pub use swatch::Swatch;
pub use unit::Unit;

/// Side of the square every asset and effect distance is measured in.
pub const CANVAS: f32 = 1024.0;
pub const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub name: String,
    #[serde(default)]
    pub base: BaseShape,
    pub background: Background,
    /// Painted first to last: the last group is the top of the stack.
    pub groups: Vec<Group>,
    #[serde(skip)]
    pub assets: Assets,
}

impl Document {
    pub fn new(name: impl Into<String>, background: Background) -> Self {
        Self {
            version: FORMAT_VERSION,
            name: name.into(),
            base: BaseShape::default(),
            background,
            groups: Vec::new(),
            assets: Assets::new(),
        }
    }

    /// Every layer with its group, bottom of the stack first.
    pub fn layers(&self) -> impl Iterator<Item = (&Group, &Layer)> {
        self.groups
            .iter()
            .flat_map(|group| group.layers.iter().map(move |layer| (group, layer)))
    }

    /// Parses `source` as a new asset under a fresh name derived from `hint`.
    pub fn insert_asset(&mut self, hint: &str, source: String) -> Result<AssetName, AssetError> {
        let name = AssetName::unique(hint, &self.assets);
        let asset = Asset::parse(&name, source)?;
        self.assets.insert(name.clone(), Arc::new(asset));
        Ok(name)
    }

    /// Drops assets no layer refers to any more.
    pub fn prune_assets(&mut self) {
        let groups = &self.groups;
        self.assets.retain(|name, _| {
            groups
                .iter()
                .flat_map(|group| &group.layers)
                .any(|layer| &layer.asset == name)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifests_naming_retired_shapes_and_lights_still_open() {
        let saved = Document::new(
            "Old",
            Background::new(Fill::Solid(Rgba::WHITE), Effects::default()),
        );
        let manifest = ron::to_string(&saved).expect("serialises");
        for retired in ["FullBleed", "Transparent"] {
            let old = manifest.replacen("base:Squircle", &format!("base:{retired},light:Top"), 1);
            assert_ne!(old, manifest, "the manifest names its base");
            let opened: Document = ron::from_str(&old).expect("still parses");
            assert_eq!(opened.base, BaseShape::Squircle);
        }
    }
}

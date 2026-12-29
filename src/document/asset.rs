use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt::{self, Write};
use std::sync::Arc;

use resvg::tiny_skia::{Rect, Transform};
use resvg::usvg::{self, WriteOptions};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{CANVAS, Swatch};
use crate::util::{slug, svg::inner_markup};

pub type Assets = BTreeMap<AssetName, Arc<Asset>>;

/// The file stem of an asset under `Assets/`. Doubles as the id prefix of
/// everything the asset defines, so two assets can never clash in one SVG.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AssetName(String);

#[derive(Debug, Error)]
#[error("`{0}` is not an asset name (lowercase letters, digits and dashes)")]
pub struct AssetNameError(String);

impl AssetName {
    /// A name derived from `hint` that `taken` does not use yet.
    pub fn unique(hint: &str, taken: &Assets) -> Self {
        let mut candidate = slug::slugify(hint);
        if candidate.is_empty() {
            candidate.push_str("layer");
        }
        let base_len = candidate.len();
        let mut suffix = 2_usize;
        while taken.contains_key(candidate.as_str()) {
            candidate.truncate(base_len);
            _ = write!(candidate, "-{suffix}");
            suffix += 1;
        }
        Self(candidate)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for AssetName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for AssetName {
    type Error = AssetNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if slug::is_slug(&text) {
            Ok(Self(text))
        } else {
            Err(AssetNameError(text))
        }
    }
}

impl From<AssetName> for String {
    fn from(name: AssetName) -> Self {
        name.0
    }
}

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("invalid SVG: {0}")]
    Svg(#[from] usvg::Error),
    #[error("the SVG draws nothing")]
    Empty,
}

/// One layer's artwork in canvas space, kept both as the file it came from
/// and as normalised markup ready to be inlined into a composed icon.
pub struct Asset {
    source: String,
    body: String,
    bounds: Rect,
    scale: f32,
    tree: usvg::Tree,
    swatch: Swatch,
}

impl Asset {
    pub fn parse(name: &AssetName, source: String) -> Result<Self, AssetError> {
        let tree = usvg::Tree::from_str(&source, &usvg::Options::default())?;
        if !tree.root().has_children() {
            return Err(AssetError::Empty);
        }
        let size = tree.size();
        let scale = CANVAS / size.width().max(size.height());
        let written = tree.to_string(&WriteOptions {
            id_prefix: Some(format!("{name}_")),
            ..WriteOptions::default()
        });
        let inner = inner_markup(&written);
        let body = if (scale - 1.0).abs() < 1e-4 {
            inner.to_owned()
        } else {
            format!("<g transform=\"scale({scale})\">{inner}</g>")
        };
        let bounds = tree
            .root()
            .abs_stroke_bounding_box()
            .transform(Transform::from_scale(scale, scale))
            .ok_or(AssetError::Empty)?;
        Ok(Self {
            source,
            body,
            bounds,
            scale,
            swatch: Swatch::of_tree(&tree),
            tree,
        })
    }

    /// The standalone SVG written to `Assets/<name>.svg`.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Normalised content with prefixed ids, in canvas coordinates.
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Canvas-space bounds including strokes.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn tree(&self) -> &usvg::Tree {
        &self.tree
    }

    /// The colours the artwork paints, by area.
    pub fn swatch(&self) -> Swatch {
        self.swatch
    }

    /// Maps [`Self::tree`] coordinates onto the canvas.
    pub fn fit(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }
}

impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
    }
}

impl fmt::Debug for Asset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Asset")
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024">
        <defs><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs>
        <circle cx="512" cy="512" r="100" fill="url(#g)"/></svg>"#;

    #[test]
    fn prefixes_ids_and_measures_bounds() {
        let name = AssetName::try_from("dot".to_owned()).expect("valid slug");
        let asset = Asset::parse(&name, DOT.to_owned()).expect("parses");
        assert!(asset.body().contains("id=\"dot_"), "{}", asset.body());
        assert!(!asset.body().contains("<svg"));
        let bounds = asset.bounds();
        assert!((bounds.left() - 412.0).abs() < 0.5 && (bounds.width() - 200.0).abs() < 0.5);
    }

    #[test]
    fn rescales_assets_authored_on_another_canvas() {
        let name = AssetName::try_from("small".to_owned()).expect("valid slug");
        let small = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect x="0" y="0" width="12" height="12"/></svg>"#;
        let asset = Asset::parse(&name, small.to_owned()).expect("parses");
        assert!((asset.bounds().width() - CANVAS / 2.0).abs() < 0.5);
    }

    #[test]
    fn unique_names_skip_taken_ones() {
        let mut taken = Assets::new();
        let first = AssetName::unique("Petal!", &taken);
        assert_eq!(first.as_str(), "petal");
        let asset = Asset::parse(&first, DOT.to_owned()).expect("parses");
        taken.insert(first, Arc::new(asset));
        assert_eq!(AssetName::unique("petal", &taken).as_str(), "petal-2");
        assert_eq!(AssetName::unique("", &taken).as_str(), "layer");
    }

    #[test]
    fn duplicate_imports_reuse_the_first_free_suffix() -> anyhow::Result<()> {
        let mut taken = Assets::new();
        for hint in ["Layer", "layer-2", "layer-4", "Moon light", "moon-light-2"] {
            let name = AssetName::unique(hint, &taken);
            let asset = Asset::parse(&name, DOT.to_owned())?;
            taken.insert(name, Arc::new(asset));
        }
        assert_eq!(AssetName::unique("…", &taken).as_str(), "layer-3");
        let name = AssetName::unique("Moon  Light!", &taken);
        assert_eq!(name.as_str(), "moon-light-3");
        let asset = Asset::parse(&name, DOT.to_owned())?;
        assert!(asset.body().contains("id=\"moon-light-3_"));
        Ok(())
    }
}

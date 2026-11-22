//! Turns a path from the command line or a file dialog into a document.

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::bundle::{self, BundleError};
use crate::document::{AssetError, Document};
use crate::import::{ImportError, Part, split};
use crate::style::stylize;

const MANIFEST: &str = "icon.ron";
const UNNAMED_GLYPH: &str = "Icon";
const UNNAMED_LAYERS: &str = "Layers";

#[derive(Debug, Error)]
pub enum OpenError {
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot import {path}: {source}")]
    Import {
        path: PathBuf,
        #[source]
        source: ImportError,
    },
    #[error(transparent)]
    Style(#[from] AssetError),
}

/// A document and, when it came from a bundle, where to save it back.
#[derive(Debug)]
pub struct Opened {
    pub document: Document,
    pub bundle: Option<PathBuf>,
}

/// Opens a `.icon` bundle (or the `icon.ron` inside one), or imports and
/// auto-styles any other file as an SVG glyph.
pub fn open(path: &Path) -> Result<Opened, OpenError> {
    let path = bundle_or_file(path);
    if is_bundle(path) {
        return Ok(Opened {
            document: bundle::load(path)?,
            bundle: Some(path.to_owned()),
        });
    }
    let (name, parts) = glyph_parts(path, UNNAMED_GLYPH)?;
    Ok(Opened {
        document: stylize(&name, parts)?,
        bundle: None,
    })
}

/// Splits the SVG at `path` into parts named after the file.
pub fn import_layers(path: &Path) -> Result<(String, Vec<Part>), OpenError> {
    glyph_parts(path, UNNAMED_LAYERS)
}

fn glyph_parts(path: &Path, fallback: &str) -> Result<(String, Vec<Part>), OpenError> {
    let svg = std::fs::read(path).map_err(|source| OpenError::Read {
        path: path.to_owned(),
        source,
    })?;
    let parts = split(&svg).map_err(|source| OpenError::Import {
        path: path.to_owned(),
        source,
    })?;
    let name = path.file_stem().map_or_else(
        || fallback.to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    Ok((name, parts))
}

pub fn is_bundle(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == bundle::EXTENSION)
}

/// A picked `icon.ron` stands for the bundle directory around it.
fn bundle_or_file(path: &Path) -> &Path {
    match (path.file_name(), path.parent()) {
        (Some(name), Some(parent)) if name == MANIFEST => parent,
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOLT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M13 2 3 14h9l-1 8 10-12h-9l1-8z"/></svg>"#;

    fn scratch(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("iconsmith-open-{}", std::process::id()));
        std::fs::create_dir_all(&directory).ok();
        directory.join(name)
    }

    #[test]
    fn a_glyph_opens_styled_and_without_a_bundle_path() {
        let path = scratch("bolt.svg");
        std::fs::write(&path, BOLT).ok();
        let opened = open(&path).expect("opens");
        assert_eq!(opened.document.name, "bolt");
        assert!(opened.bundle.is_none());
        assert_eq!(opened.document.groups[0].layers.len(), 1);
    }

    #[test]
    fn a_bundle_opens_from_its_manifest_too() {
        let glyph = scratch("glyph.svg");
        std::fs::write(&glyph, BOLT).ok();
        let document = open(&glyph).expect("opens").document;
        let bundle_path = scratch("Bolt.icon");
        bundle::save(&document, &bundle_path).expect("saves");

        let from_manifest = open(&bundle_path.join(MANIFEST)).expect("opens");
        assert_eq!(from_manifest.bundle.as_deref(), Some(bundle_path.as_path()));
        assert_eq!(from_manifest.document, document);
    }

    #[test]
    fn a_missing_file_names_its_path() {
        let error = open(Path::new("/nonexistent/x.svg")).expect_err("fails");
        assert!(error.to_string().contains("/nonexistent/x.svg"));
    }
}

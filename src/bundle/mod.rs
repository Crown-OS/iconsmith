//! The `.icon` bundle: a directory holding `icon.ron` and `Assets/*.svg`.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ron::ser::PrettyConfig;
use thiserror::Error;

use crate::document::{Asset, AssetError, AssetName, Document, FORMAT_VERSION};

pub const EXTENSION: &str = "icon";
const MANIFEST: &str = "icon.ron";
const ASSETS: &str = "Assets";

#[derive(Debug, Error)]
pub enum BundleError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} is not a valid icon manifest: {source}")]
    Manifest {
        path: PathBuf,
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    #[error("cannot serialise the icon manifest: {0}")]
    Serialise(#[from] ron::Error),
    #[error("{path}: {source}")]
    Asset {
        path: PathBuf,
        #[source]
        source: AssetError,
    },
    #[error("format version {0} is newer than this iconsmith understands ({FORMAT_VERSION})")]
    Version(u32),
}

pub fn load(bundle: &Path) -> Result<Document, BundleError> {
    let manifest = bundle.join(MANIFEST);
    let text = read(&manifest)?;
    let mut document: Document = ron::from_str(&text).map_err(|source| BundleError::Manifest {
        path: manifest,
        source: Box::new(source),
    })?;
    if document.version > FORMAT_VERSION {
        return Err(BundleError::Version(document.version));
    }
    let names: BTreeSet<AssetName> = document
        .layers()
        .map(|(_, layer)| layer.asset.clone())
        .collect();
    for name in names {
        let path = asset_path(bundle, &name);
        let asset = Asset::parse(&name, read(&path)?)
            .map_err(|source| BundleError::Asset { path, source })?;
        document.assets.insert(name, Arc::new(asset));
    }
    Ok(document)
}

/// Writes `document` to `bundle`, replacing whatever was there. Asset files
/// no layer refers to any more are removed.
pub fn save(document: &Document, bundle: &Path) -> Result<(), BundleError> {
    let assets = bundle.join(ASSETS);
    fs::create_dir_all(&assets).map_err(|source| BundleError::Write {
        path: assets.clone(),
        source,
    })?;
    for (name, asset) in &document.assets {
        write(&asset_path(bundle, name), asset.source())?;
    }
    if let Ok(entries) = fs::read_dir(&assets) {
        for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
            let stale = path.extension().is_some_and(|extension| extension == "svg")
                && path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| !document.assets.contains_key(stem));
            if stale {
                fs::remove_file(&path).map_err(|source| BundleError::Write { path, source })?;
            }
        }
    }
    let manifest = ron::ser::to_string_pretty(document, PrettyConfig::default())?;
    write(&bundle.join(MANIFEST), &manifest)
}

fn asset_path(bundle: &Path, name: &AssetName) -> PathBuf {
    bundle.join(ASSETS).join(format!("{name}.svg"))
}

fn read(path: &Path) -> Result<String, BundleError> {
    fs::read_to_string(path).map_err(|source| BundleError::Read {
        path: path.to_owned(),
        source,
    })
}

fn write(path: &Path, contents: &str) -> Result<(), BundleError> {
    fs::write(path, contents).map_err(|source| BundleError::Write {
        path: path.to_owned(),
        source,
    })
}

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use thiserror::Error;

use super::{RenderError, encode_png, parse, rasterize};
use crate::compose::compose;
use crate::document::{Appearance, Document};
use crate::util::slug::slugify;

/// The fixed-size directories a freedesktop `hicolor` theme usually carries.
pub const HICOLOR_SIZES: [u32; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Render(#[from] RenderError),
}

/// Writes every appearance of `document` into a hicolor layout under `root`:
/// `scalable/apps/<name>[-dark|-mono].svg` plus `<n>x<n>/apps/…png` for each
/// of `sizes`. Sizes are rasterised in parallel, one thread each.
pub fn export_theme(
    document: &Document,
    root: &Path,
    sizes: &[u32],
) -> Result<Vec<PathBuf>, ExportError> {
    let stem = match slugify(&document.name) {
        name if name.is_empty() => "icon".to_owned(),
        name => name,
    };
    let mut written = Vec::with_capacity(Appearance::ALL.len() * (sizes.len() + 1));
    for appearance in Appearance::ALL {
        let name = format!("{stem}{}", appearance.file_suffix());
        let svg = compose(document, appearance);
        let svg_path = root.join("scalable/apps").join(format!("{name}.svg"));
        write(&svg_path, svg.as_bytes())?;
        written.push(svg_path);

        let tree = &parse(&svg)?;
        let pngs = thread::scope(|scope| {
            let jobs: Vec<_> = sizes
                .iter()
                .map(|&size| {
                    scope.spawn(move || (size, rasterize(tree, size).and_then(|p| encode_png(&p))))
                })
                .collect();
            jobs.into_iter()
                .filter_map(|job| job.join().ok())
                .collect::<Vec<_>>()
        });
        for (size, png) in pngs {
            let path = root
                .join(format!("{size}x{size}/apps"))
                .join(format!("{name}.png"));
            write(&path, &png?)?;
            written.push(path);
        }
    }
    Ok(written)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    let result = match path.parent() {
        Some(parent) => fs::create_dir_all(parent).and_then(|()| fs::write(path, bytes)),
        None => fs::write(path, bytes),
    };
    result.map_err(|source| ExportError::Write {
        path: path.to_owned(),
        source,
    })
}

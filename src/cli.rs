use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use iconsmith::bundle;
use iconsmith::open::open;
use iconsmith::render::export_theme;

pub fn build(inputs: &[PathBuf], output: &Path, sizes: &[u32], keep_bundles: bool) -> Result<()> {
    for input in inputs {
        let document = open(input)
            .with_context(|| format!("cannot open {}", input.display()))?
            .document;
        let written = export_theme(&document, output, sizes)
            .with_context(|| format!("cannot export {}", input.display()))?;
        if keep_bundles {
            let bundle_path =
                output
                    .join("bundles")
                    .join(format!("{}.{}", document.name, bundle::EXTENSION));
            bundle::save(&document, &bundle_path)?;
        }
        println!("{} → {} files", input.display(), written.len());
    }
    Ok(())
}

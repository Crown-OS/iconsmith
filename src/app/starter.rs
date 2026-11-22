use crownui::kit::icons;

use crate::document::{AssetError, Document};
use crate::import::{ImportError, split};
use crate::style::stylize;

pub const UNTITLED: &str = "Untitled";

#[derive(Debug, thiserror::Error)]
pub enum StarterError {
    #[error(transparent)]
    Import(#[from] ImportError),
    #[error(transparent)]
    Style(#[from] AssetError),
}

/// The document a fresh window starts with: a styled sparkle, so the canvas
/// shows the default look straight away.
pub fn starter_document() -> Result<Document, StarterError> {
    let svg = format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black""#,
            r#" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#
        ),
        icons::SPARKLES
    );
    Ok(stylize(UNTITLED, split(svg.as_bytes())?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_is_one_styled_glyph_group() {
        let document = starter_document().expect("builds");
        assert_eq!(document.name, UNTITLED);
        assert_eq!(document.groups.len(), 1);
        assert!(!document.groups[0].layers.is_empty());
    }
}

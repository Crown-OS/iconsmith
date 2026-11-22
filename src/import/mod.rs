//! Splits an arbitrary SVG into canvas-fitted parts, one per future layer.
//!
//! Parts are the top-level drawable elements, looking through wrapper
//! groups. Each part keeps the whole document around it (defs, styles,
//! wrapper transforms) and only drops its sibling parts, so gradients, CSS
//! and inherited attributes keep working.

mod tint;

use std::ops::Range;
use std::sync::{Arc, OnceLock};

use crownui::kit::{INTER_FAMILY, inter_font};
use resvg::usvg::{self, fontdb, roxmltree};
use thiserror::Error;

use crate::document::CANVAS;
use crate::util::svg::inner_markup;
pub use tint::Tint;

/// The longest side of an imported glyph on the 1024 canvas: comfortably
/// inside the 824 enclosure with room for shadows and rims.
pub const GLYPH_EXTENT: f32 = 540.0;
/// Icon Composer's limit, and past it layers stop reading as distinct depths.
pub const MAX_PARTS: usize = 4;

const NON_DRAWABLE: [&str; 14] = [
    "defs",
    "style",
    "title",
    "desc",
    "metadata",
    "clipPath",
    "mask",
    "linearGradient",
    "radialGradient",
    "pattern",
    "symbol",
    "filter",
    "marker",
    "script",
];

#[derive(Debug)]
pub struct Part {
    pub name: String,
    /// A standalone 1024×1024 SVG.
    pub source: String,
    pub tint: Tint,
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("the file is not UTF-8 text: {0}")]
    Utf8(#[from] std::str::Utf8Error),
    #[error("malformed XML: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("invalid SVG: {0}")]
    Svg(#[from] usvg::Error),
    #[error("the SVG draws nothing")]
    Empty,
}

pub fn split(svg: &[u8]) -> Result<Vec<Part>, ImportError> {
    let text = std::str::from_utf8(svg)?;
    let xml = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        },
    )?;
    let mut options = usvg::Options {
        font_family: INTER_FAMILY.to_owned(),
        ..usvg::Options::default()
    };
    if text.contains("<text") {
        options.fontdb = system_fonts();
    }
    let whole = usvg::Tree::from_xmltree(&xml, &options)?;
    let bounds = whole.root().abs_stroke_bounding_box();
    let extent = bounds.width().max(bounds.height());
    if !whole.root().has_children() || extent <= 0.0 {
        return Err(ImportError::Empty);
    }
    let scale = GLYPH_EXTENT / extent;
    let fit = format!(
        "matrix({scale} 0 0 {scale} {} {})",
        CANVAS / 2.0 - scale * (bounds.left() + bounds.width() / 2.0),
        CANVAS / 2.0 - scale * (bounds.top() + bounds.height() / 2.0),
    );

    let drawables = top_level(&xml);
    let per_part = drawables.len().div_ceil(MAX_PARTS).max(1);
    let chunks: Vec<&[roxmltree::Node]> = drawables.chunks(per_part).collect();
    let parts: Vec<Part> = chunks
        .iter()
        .enumerate()
        .filter_map(|(index, chunk)| {
            let siblings = chunks
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .flat_map(|(_, others)| others.iter().map(|node| node.range()));
            let isolated = without(text, siblings);
            let tree = usvg::Tree::from_str(&isolated, &options).ok()?;
            let first = chunk.first()?;
            tree.root().has_children().then(|| Part {
                name: part_name(first, index),
                source: canvas_svg(&tree, &fit),
                tint: Tint::of(&tree),
            })
        })
        .collect();
    if parts.is_empty() {
        return Err(ImportError::Empty);
    }
    Ok(parts)
}

fn system_fonts() -> Arc<fontdb::Database> {
    static FONTS: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut database = fontdb::Database::new();
            database.load_system_fonts();
            database.load_font_source(fontdb::Source::Binary(Arc::new(inter_font())));
            database.set_sans_serif_family(INTER_FAMILY);
            database.set_serif_family(INTER_FAMILY);
            database.set_monospace_family(INTER_FAMILY);
            database.set_cursive_family(INTER_FAMILY);
            database.set_fantasy_family(INTER_FAMILY);
            Arc::new(database)
        })
        .clone()
}

fn drawable_children<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
) -> Vec<roxmltree::Node<'a, 'input>> {
    node.children()
        .filter(|child| child.is_element() && !NON_DRAWABLE.contains(&child.tag_name().name()))
        .collect()
}

fn top_level<'a, 'input>(xml: &'a roxmltree::Document<'input>) -> Vec<roxmltree::Node<'a, 'input>> {
    let mut drawables = drawable_children(xml.root_element());
    while let [only] = drawables.as_slice()
        && only.tag_name().name() == "g"
    {
        let inner = drawable_children(*only);
        if inner.is_empty() {
            break;
        }
        drawables = inner;
    }
    drawables
}

fn without(text: &str, removed: impl Iterator<Item = Range<usize>>) -> String {
    let mut ranges: Vec<Range<usize>> = removed.collect();
    ranges.sort_by_key(|range| range.start);
    let mut kept = String::with_capacity(text.len());
    let mut cursor = 0;
    for range in ranges {
        kept.push_str(&text[cursor..range.start]);
        cursor = range.end;
    }
    kept.push_str(&text[cursor..]);
    kept
}

fn part_name(node: &roxmltree::Node, index: usize) -> String {
    const INKSCAPE: &str = "http://www.inkscape.org/namespaces/inkscape";
    node.attribute((INKSCAPE, "label"))
        .or_else(|| node.attribute("id"))
        .map_or_else(
            || {
                let tag = node.tag_name().name();
                let mut label: String = tag.chars().take(1).flat_map(char::to_uppercase).collect();
                label.push_str(tag.get(1..).unwrap_or_default());
                format!("{label} {}", index + 1)
            },
            str::to_owned,
        )
}

fn canvas_svg(tree: &usvg::Tree, fit: &str) -> String {
    let written = tree.to_string(&usvg::WriteOptions::default());
    format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#,
            r#" width="1024" height="1024" viewBox="0 0 1024 1024"><g transform="{}">{}</g></svg>"#
        ),
        fit,
        inner_markup(&written)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMERA: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path id="body" d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/>
        <circle cx="12" cy="13" r="3"/></svg>"#;

    #[test]
    fn splits_top_level_elements_into_fitted_parts() {
        let parts = split(CAMERA.as_bytes()).expect("imports");
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, "body");
        assert_eq!(parts[1].name, "Circle 2");
        assert!(parts.iter().all(|part| part.tint == Tint::Monochrome));
        let tree =
            usvg::Tree::from_str(&parts[0].source, &usvg::Options::default()).expect("part parses");
        let bounds = tree.root().abs_stroke_bounding_box();
        assert!((bounds.width().max(bounds.height()) - GLYPH_EXTENT).abs() < 1.0);
    }

    #[test]
    fn looks_through_wrapper_groups_and_caps_part_count() {
        let dots: String = (0..9)
            .map(|index| {
                format!(
                    r#"<circle cx="{}" cy="5" r="2" fill="red"/>"#,
                    index * 5 + 2
                )
            })
            .collect();
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="10"><g><g>{dots}</g></g></svg>"#
        );
        let parts = split(svg.as_bytes()).expect("imports");
        assert_eq!(parts.len(), 3);
        assert!(matches!(parts[0].tint, Tint::Colored(_)));
    }

    #[test]
    fn rejects_empty_documents() {
        let empty =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs/></svg>"#;
        assert!(matches!(split(empty.as_bytes()), Err(ImportError::Empty)));
    }
}

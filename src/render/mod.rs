//! Rasterisation through resvg, the same renderer the dock and launcher use.

mod export;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use thiserror::Error;

pub use export::{ExportError, HICOLOR_SIZES, export_theme};

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("the composed SVG did not parse: {0}")]
    Svg(#[from] usvg::Error),
    #[error("cannot allocate a {0}×{0} pixmap")]
    Size(u32),
    #[error("PNG encoding failed: {0}")]
    Png(String),
}

pub fn parse(svg: &str) -> Result<usvg::Tree, RenderError> {
    Ok(usvg::Tree::from_str(svg, &usvg::Options::default())?)
}

/// Renders `tree` into a square premultiplied RGBA pixmap `size` pixels wide.
pub fn rasterize(tree: &usvg::Tree, size: u32) -> Result<Pixmap, RenderError> {
    let mut pixmap = Pixmap::new(size, size).ok_or(RenderError::Size(size))?;
    let extent = tree.size().width().max(tree.size().height());
    let scale = size as f32 / extent;
    resvg::render(
        tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

pub fn encode_png(pixmap: &Pixmap) -> Result<Vec<u8>, RenderError> {
    pixmap
        .encode_png()
        .map_err(|error| RenderError::Png(error.to_string()))
}

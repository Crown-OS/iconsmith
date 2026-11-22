use std::path::Path;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::Tree;

use crate::compose::compose;
use crate::document::{Appearance, Asset, AssetName, Document};
use crate::render::{parse, rasterize};
use crate::util::frame::Frame;

pub const THUMBNAIL_PIXELS: u32 = 96;
pub const LAYER_THUMBNAIL_PIXELS: u32 = 40;
const LAYER_FILL: f32 = 0.8;
const WALLPAPER_EDGE: u32 = 1600;

pub fn preview(document: &Document, appearance: Appearance, pixels: u32) -> Option<Frame> {
    paint(&scene(document, appearance)?, pixels)
}

/// The composed icon parsed once, so every size it is painted at reuses it.
pub fn scene(document: &Document, appearance: Appearance) -> Option<Tree> {
    parse(&compose(document, appearance)).ok()
}

pub fn paint(scene: &Tree, pixels: u32) -> Option<Frame> {
    rasterize(scene, pixels).ok().map(Frame::from_pixmap)
}

/// Every appearance at thumbnail size, one thread each.
pub fn thumbnails(document: &Document) -> Vec<(Appearance, Frame)> {
    std::thread::scope(|scope| {
        let jobs = Appearance::ALL.map(|appearance| {
            scope.spawn(move || {
                preview(document, appearance, THUMBNAIL_PIXELS).map(|frame| (appearance, frame))
            })
        });
        jobs.into_iter()
            .filter_map(|job| job.join().ok().flatten())
            .collect()
    })
}

pub fn layer_thumbnails(document: &Document) -> Vec<(AssetName, Frame)> {
    document
        .assets
        .iter()
        .filter_map(|(name, asset)| Some((name.clone(), layer_thumbnail(asset)?)))
        .collect()
}

/// The asset alone, framed to its own bounds.
fn layer_thumbnail(asset: &Asset) -> Option<Frame> {
    let bounds = asset.bounds();
    let extent = bounds.width().max(bounds.height());
    if extent <= 0.0 {
        return None;
    }
    let side = LAYER_THUMBNAIL_PIXELS as f32;
    let scale = side * LAYER_FILL / extent;
    let frame = Transform::from_translate(
        side / 2.0 - scale * (bounds.left() + bounds.width() / 2.0),
        side / 2.0 - scale * (bounds.top() + bounds.height() / 2.0),
    )
    .pre_scale(scale, scale);
    let mut pixmap = Pixmap::new(LAYER_THUMBNAIL_PIXELS, LAYER_THUMBNAIL_PIXELS)?;
    resvg::render(
        asset.tree(),
        frame.pre_concat(asset.fit()),
        &mut pixmap.as_mut(),
    );
    Some(Frame::from_pixmap(pixmap))
}

/// The wallpaper shrunk to at most [`WALLPAPER_EDGE`] on its longer side.
pub fn wallpaper(path: &Path) -> Option<Frame> {
    let image = image::open(path)
        .ok()?
        .thumbnail(WALLPAPER_EDGE, WALLPAPER_EDGE)
        .into_rgba8();
    let (width, height) = image.dimensions();
    Some(Frame {
        width,
        height,
        rgba: image.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::starter::starter_document;

    #[test]
    fn a_preview_is_square_at_the_asked_size() {
        let document = starter_document().expect("builds");
        let frame = preview(&document, Appearance::Default, 64).expect("renders");
        assert_eq!((frame.width, frame.height), (64, 64));
        assert_eq!(frame.rgba.len(), 64 * 64 * 4);
        assert!(frame.rgba.chunks_exact(4).any(|pixel| pixel[3] > 0));
    }

    #[test]
    fn every_appearance_and_every_asset_gets_a_thumbnail() {
        let document = starter_document().expect("builds");
        assert_eq!(thumbnails(&document).len(), Appearance::ALL.len());
        let layers = layer_thumbnails(&document);
        assert_eq!(layers.len(), document.assets.len());
        assert!(
            layers
                .iter()
                .all(|(_, frame)| frame.width == LAYER_THUMBNAIL_PIXELS)
        );
    }

    #[test]
    fn a_missing_wallpaper_is_none() {
        assert!(wallpaper(Path::new("/nonexistent.png")).is_none());
    }
}

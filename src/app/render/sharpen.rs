use std::sync::Arc;
use std::time::Duration;

use resvg::usvg::Tree;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch::Receiver;
use tokio::time::timeout;

use super::queue::Render;
use super::raster;
use super::worker::{RenderEvent, blocking};
use crate::document::{AssetName, Document};

/// How long edits must pause before the full-size preview and thumbnails are
/// painted. Shorter than a slider step's gap reads as "still dragging".
const SETTLE: Duration = Duration::from_millis(80);

/// What the draft task last handed over.
#[derive(Clone, Default)]
pub struct Latest {
    pub received: u64,
    pub pixels: u32,
    pub scene: Option<Scene>,
}

#[derive(Clone)]
pub struct Scene {
    pub render: Render,
    pub tree: Arc<Tree>,
    /// The side the draft task already painted it at.
    pub drafted: u32,
}

/// Identifies the artwork behind each asset, so layer thumbnails are only
/// redrawn when an asset is added, removed or replaced.
type AssetKey = Vec<(AssetName, usize)>;

pub async fn run(events: UnboundedSender<RenderEvent>, mut latest: Receiver<Latest>) {
    let mut sharp = None;
    let mut thumbnails_of = None;
    let mut assets = AssetKey::new();
    while latest.changed().await.is_ok() {
        while let Ok(Ok(())) = timeout(SETTLE, latest.changed()).await {}
        let state = latest.borrow_and_update().clone();
        if let Some(scene) = &state.scene {
            let target = (scene.render.generation, state.pixels);
            if sharp != Some(target) && scene.drafted != state.pixels {
                let tree = Arc::clone(&scene.tree);
                let frame = blocking(move || raster::paint(&tree, target.1))
                    .await
                    .flatten();
                if latest.has_changed().unwrap_or(false) {
                    continue;
                }
                if let Some(frame) = frame
                    && events
                        .send(RenderEvent::Preview {
                            generation: target.0,
                            frame,
                        })
                        .is_err()
                {
                    return;
                }
            }
            sharp = Some(target);

            if thumbnails_of != Some(target.0) {
                thumbnails_of = Some(target.0);
                let document = Arc::clone(&scene.render.document);
                let frames = blocking(move || raster::thumbnails(&document)).await;
                if let Some(frames) = frames
                    && events.send(RenderEvent::Thumbnails(frames)).is_err()
                {
                    return;
                }
            }
            let key = asset_key(&scene.render.document);
            if key != assets {
                assets = key;
                let document = Arc::clone(&scene.render.document);
                let frames = blocking(move || raster::layer_thumbnails(&document)).await;
                if let Some(frames) = frames
                    && events.send(RenderEvent::Layers(frames)).is_err()
                {
                    return;
                }
            }
        }
        if !latest.has_changed().unwrap_or(false)
            && events.send(RenderEvent::Idle(state.received)).is_err()
        {
            return;
        }
    }
}

fn asset_key(document: &Document) -> AssetKey {
    document
        .assets
        .iter()
        .map(|(name, asset)| (name.clone(), Arc::as_ptr(asset) as usize))
        .collect()
}

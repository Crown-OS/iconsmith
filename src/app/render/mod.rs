//! The previews on screen and the worker that rasterises them.

mod pace;
mod queue;
mod raster;
mod sharpen;
mod worker;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crownui::prelude::{Cx, Runtime, Signal, Store};
use tokio::sync::mpsc::UnboundedSender;

pub use queue::Job;
pub use raster::{LAYER_THUMBNAIL_PIXELS, THUMBNAIL_PIXELS};
pub use worker::RenderEvent;

use crate::document::{Appearance, AssetName, Document};
use crate::util::texture::{Texture, replace_texture};
use crate::util::worker::spawn_worker;

/// Every rendered image the window shows, each on the GPU once.
#[derive(Clone, Copy)]
pub struct Previews {
    pub icon: Signal<Option<Texture>>,
    thumbnails: [Signal<Option<Texture>>; 3],
    pub layers: Signal<BTreeMap<AssetName, Texture>>,
    pub wallpaper: Signal<Option<Texture>>,
    generation: Store<u64>,
    /// The generation of the preview on screen. A preview that arrives after
    /// newer requests is still shown, so a drag shows every draft it outran.
    shown: Store<u64>,
    jobs: Store<Option<UnboundedSender<Job>>>,
    sent: Store<u64>,
    finished: Store<u64>,
}

impl Previews {
    pub fn new(cx: &mut Cx) -> Self {
        Self {
            icon: cx.signal(None),
            thumbnails: [cx.signal(None), cx.signal(None), cx.signal(None)],
            layers: cx.signal(BTreeMap::new()),
            wallpaper: cx.signal(None),
            generation: cx.store(0),
            shown: cx.store(0),
            jobs: cx.store(None),
            sent: cx.store(0),
            finished: cx.store(0),
        }
    }

    /// Starts the worker for as long as the calling component lives.
    pub fn start(self, cx: &mut Cx) {
        let sender = spawn_worker(cx, worker::run, move |cx, event| self.apply(cx, event));
        self.jobs.update(cx, |jobs| *jobs = Some(sender));
    }

    pub fn thumbnail(self, appearance: Appearance) -> Signal<Option<Texture>> {
        self.thumbnails[appearance as usize]
    }

    pub fn request(self, runtime: &mut Runtime, document: Arc<Document>, appearance: Appearance) {
        let generation = self.generation.update(runtime, |generation| {
            *generation += 1;
            *generation
        });
        self.send(
            runtime,
            Job::Render {
                generation,
                document,
                appearance,
            },
        );
    }

    pub fn resize(self, runtime: &mut Runtime, pixels: u32) {
        self.send(runtime, Job::Resize(pixels));
    }

    pub fn load_wallpaper(self, runtime: &mut Runtime, path: PathBuf) {
        self.send(runtime, Job::Wallpaper(path));
    }

    /// Whether the worker still has jobs it has not finished.
    pub fn is_rendering(self, runtime: &Runtime) -> bool {
        self.sent.with(runtime, |sent| *sent) != self.finished.with(runtime, |finished| *finished)
    }

    fn send(self, runtime: &mut Runtime, job: Job) {
        let sent = self.jobs.with(runtime, |jobs| {
            jobs.as_ref().is_some_and(|jobs| jobs.send(job).is_ok())
        });
        if sent {
            self.sent.update(runtime, |sent| *sent += 1);
        }
    }

    pub fn apply(self, cx: &mut Cx, event: RenderEvent) {
        match event {
            RenderEvent::Preview { generation, frame } => {
                if self.shown.with(cx, |shown| *shown <= generation) {
                    self.shown.update(cx, |shown| *shown = generation);
                    let texture = Texture::upload(cx, frame);
                    replace_texture(cx, self.icon, Some(texture));
                }
            }
            RenderEvent::Thumbnails(frames) => {
                for (appearance, frame) in frames {
                    let texture = Texture::upload(cx, frame);
                    replace_texture(cx, self.thumbnail(appearance), Some(texture));
                }
            }
            RenderEvent::Layers(frames) => {
                let uploaded = frames
                    .into_iter()
                    .map(|(name, frame)| (name, Texture::upload(cx, frame)))
                    .collect();
                let previous = self.layers.with_untracked(cx, |layers| {
                    layers
                        .values()
                        .map(|texture| texture.image)
                        .collect::<Vec<_>>()
                });
                self.layers.set(cx, uploaded);
                for image in previous {
                    cx.release_image(image);
                }
            }
            RenderEvent::Idle(done) => self.finished.update(cx, |finished| *finished = done),
            RenderEvent::Wallpaper(frame) => {
                let texture = frame.map(|frame| Texture::upload(cx, frame));
                replace_texture(cx, self.wallpaper, texture);
            }
        }
    }
}

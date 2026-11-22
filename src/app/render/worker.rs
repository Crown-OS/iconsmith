//! Rasterises previews off the UI thread in two tasks.
//!
//! The draft task answers every edit at once, folding requests that pile up
//! into the newest and painting it at whatever size [`Pace`] says fits its
//! budget. Several drafts paint at once on separate cores, so one lands every
//! frame even though each takes longer than a frame. The sharpening task waits
//! for edits to pause, then paints the full-size preview and the thumbnails,
//! so its long paints never hold up the next draft. Nothing polls: both sleep
//! until there is something to do.

use std::sync::Arc;
use std::time::{Duration, Instant};

use resvg::usvg::Tree;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::sync::watch::{self, Sender};
use tokio::task::{JoinSet, spawn_blocking};

use super::pace::Pace;
use super::queue::{Job, Queue, Render, initial_pixels};
use super::raster;
use super::sharpen::{self, Latest, Scene};
use crate::document::{Appearance, AssetName};
use crate::util::frame::Frame;

const DRAFTS_IN_FLIGHT: usize = 3;

/// The UI dropped its end of the event channel.
struct Disconnected;

#[derive(Debug)]
pub enum RenderEvent {
    Preview {
        generation: u64,
        frame: Frame,
    },
    Thumbnails(Vec<(Appearance, Frame)>),
    Layers(Vec<(AssetName, Frame)>),
    Wallpaper(Option<Frame>),
    /// Every job up to the given count is done and nothing else is queued.
    Idle(u64),
}

pub async fn run(events: UnboundedSender<RenderEvent>, jobs: UnboundedReceiver<Job>) {
    let (latest, watched) = watch::channel(Latest::default());
    let drafter = Drafter::new(events.clone(), latest);
    tokio::join!(
        async { _ = drafter.run(jobs).await },
        sharpen::run(events, watched)
    );
}

struct Drafted {
    render: Render,
    /// Jobs received by the time its render was queued.
    received: u64,
    side: u32,
    painted: Option<(Tree, Frame, Duration)>,
}

struct Drafter {
    events: UnboundedSender<RenderEvent>,
    latest: Sender<Latest>,
    pace: Pace,
    state: Latest,
    started: u64,
    shown: u64,
}

impl Drafter {
    fn new(events: UnboundedSender<RenderEvent>, latest: Sender<Latest>) -> Self {
        Self {
            events,
            latest,
            pace: Pace::default(),
            state: Latest {
                pixels: initial_pixels(),
                ..Latest::default()
            },
            started: 0,
            shown: 0,
        }
    }

    async fn run(mut self, mut jobs: UnboundedReceiver<Job>) -> Result<(), Disconnected> {
        let mut painting = JoinSet::new();
        loop {
            tokio::select! {
                job = jobs.recv(), if painting.len() < DRAFTS_IN_FLIGHT => {
                    let Some(job) = job else { break };
                    if let Some(render) = self.absorb(job, &mut jobs).await? {
                        self.started = render.generation;
                        let (side, received) = (self.pace.draft_side(self.state.pixels), self.state.received);
                        painting.spawn_blocking(move || paint(render, received, side));
                    }
                }
                Some(Ok(drafted)) = painting.join_next() => self.show(drafted)?,
            }
        }
        while let Some(done) = painting.join_next().await {
            if let Ok(drafted) = done {
                self.show(drafted)?;
            }
        }
        Ok(())
    }

    /// Folds `job` and everything queued behind it into the state and returns
    /// the render to draft, if any.
    async fn absorb(
        &mut self,
        job: Job,
        jobs: &mut UnboundedReceiver<Job>,
    ) -> Result<Option<Render>, Disconnected> {
        let mut queue = Queue::default();
        queue.absorb(job);
        self.state.received += 1;
        while let Ok(job) = jobs.try_recv() {
            queue.absorb(job);
            self.state.received += 1;
        }
        if let Some(path) = queue.wallpaper {
            let frame = blocking(move || raster::wallpaper(&path)).await.flatten();
            self.post(RenderEvent::Wallpaper(frame))?;
        }
        self.state.pixels = queue.pixels.unwrap_or(self.state.pixels);
        if queue.render.is_none() && self.started == self.shown {
            self.latest.send_replace(self.state.clone());
        }
        Ok(queue.render)
    }

    /// Posts a finished draft unless a newer one already landed.
    fn show(&mut self, drafted: Drafted) -> Result<(), Disconnected> {
        let Drafted {
            render,
            received,
            side,
            painted,
        } = drafted;
        if let Some((_, _, took)) = &painted {
            self.pace.record(side, *took);
        }
        if render.generation <= self.shown {
            return Ok(());
        }
        self.shown = render.generation;
        self.state.scene = match painted {
            Some((tree, frame, _)) => {
                let generation = render.generation;
                self.post(RenderEvent::Preview { generation, frame })?;
                Some(Scene {
                    render,
                    tree: Arc::new(tree),
                    drafted: side,
                })
            }
            None => None,
        };
        let mut handed_over = self.state.clone();
        if self.shown != self.started {
            handed_over.received = received;
        }
        self.latest.send_replace(handed_over);
        Ok(())
    }

    fn post(&self, event: RenderEvent) -> Result<(), Disconnected> {
        self.events.send(event).map_err(|_| Disconnected)
    }
}

fn paint(render: Render, received: u64, side: u32) -> Drafted {
    let painted = raster::scene(&render.document, render.appearance).and_then(|tree| {
        let started = Instant::now();
        let frame = raster::paint(&tree, side)?;
        Some((tree, frame, started.elapsed()))
    });
    Drafted {
        render,
        received,
        side,
        painted,
    }
}

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    spawn_blocking(work).await.ok()
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;
    use crate::app::starter::starter_document;

    fn render(generation: u64) -> Job {
        Job::Render {
            generation,
            document: Arc::new(starter_document().expect("builds")),
            appearance: Appearance::Default,
        }
    }

    fn drain(events: &mut UnboundedReceiver<RenderEvent>) -> Vec<RenderEvent> {
        std::iter::from_fn(|| events.try_recv().ok()).collect()
    }

    async fn worked(jobs: Vec<Job>) -> Vec<RenderEvent> {
        let (job_sender, job_receiver) = unbounded_channel();
        let (event_sender, mut event_receiver) = unbounded_channel();
        for job in jobs {
            job_sender.send(job).ok();
        }
        drop(job_sender);
        run(event_sender, job_receiver).await;
        drain(&mut event_receiver)
    }

    fn previews(events: &[RenderEvent]) -> Vec<(u64, u32)> {
        events
            .iter()
            .filter_map(|event| match event {
                RenderEvent::Preview { generation, frame } => Some((*generation, frame.width)),
                _ => None,
            })
            .collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn queued_renders_collapse_into_the_newest_with_a_draft_first() {
        let events = worked(vec![render(1), render(2), Job::Resize(800)]).await;
        assert_eq!(previews(&events), [(2, 400), (2, 800)]);
        assert!(matches!(events[2], RenderEvent::Thumbnails(ref frames) if frames.len() == 3));
        assert!(matches!(events[3], RenderEvent::Layers(_)));
        assert!(matches!(events[4], RenderEvent::Idle(3)));
    }

    #[test]
    fn a_draft_overtaken_by_a_newer_one_is_dropped() {
        let (event_sender, mut events) = unbounded_channel();
        let (latest, watched) = watch::channel(Latest::default());
        let mut drafter = Drafter::new(event_sender, latest);
        drafter.started = 3;
        let document = Arc::new(starter_document().expect("builds"));
        let drafted = |generation, received| {
            let document = Arc::clone(&document);
            let appearance = Appearance::Default;
            paint(
                Render {
                    generation,
                    document,
                    appearance,
                },
                received,
                64,
            )
        };
        assert!(drafter.show(drafted(2, 2)).is_ok());
        assert!(drafter.show(drafted(1, 1)).is_ok());
        assert_eq!(previews(&drain(&mut events)), [(2, 64)]);
        assert_eq!(
            watched.borrow().received,
            2,
            "jobs behind the draft still painting are not handed over as done"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn small_previews_skip_the_draft() {
        let events = worked(vec![render(1), Job::Resize(256)]).await;
        assert_eq!(previews(&events), [(1, 256)]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_resize_rerenders_sharp_without_redrawing_thumbnails() {
        let (job_sender, job_receiver) = unbounded_channel();
        let (event_sender, mut event_receiver) = unbounded_channel();
        let worker = tokio::spawn(run(event_sender, job_receiver));
        job_sender.send(render(1)).ok();
        job_sender.send(Job::Resize(256)).ok();
        while drain_until_idle(&mut event_receiver).await {}
        job_sender.send(Job::Resize(300)).ok();
        drop(job_sender);
        worker.await.ok();
        let events = drain(&mut event_receiver);
        assert_eq!(previews(&events), [(1, 300)]);
        assert!(
            matches!(events[1], RenderEvent::Idle(3)),
            "no thumbnails or layers again"
        );
        assert_eq!(events.len(), 2);
    }

    async fn drain_until_idle(events: &mut UnboundedReceiver<RenderEvent>) -> bool {
        !matches!(events.recv().await, Some(RenderEvent::Idle(_)) | None)
    }
}

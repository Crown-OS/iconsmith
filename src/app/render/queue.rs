use std::path::PathBuf;
use std::sync::Arc;

use crate::document::{Appearance, Document};

const DEFAULT_PIXELS: u32 = 768;
const MIN_PIXELS: u32 = 128;
const MAX_PIXELS: u32 = 2048;

pub enum Job {
    Render {
        generation: u64,
        document: Arc<Document>,
        appearance: Appearance,
    },
    /// The device pixels the icon covers on screen.
    Resize(u32),
    Wallpaper(PathBuf),
}

#[derive(Clone)]
pub struct Render {
    pub generation: u64,
    pub document: Arc<Document>,
    pub appearance: Appearance,
}

/// What the worker should do next, after folding every queued job into it:
/// only the newest render, size and wallpaper survive.
#[derive(Default)]
pub struct Queue {
    pub render: Option<Render>,
    pub pixels: Option<u32>,
    pub wallpaper: Option<PathBuf>,
}

impl Queue {
    pub fn absorb(&mut self, job: Job) {
        match job {
            Job::Render {
                generation,
                document,
                appearance,
            } => {
                self.render = Some(Render {
                    generation,
                    document,
                    appearance,
                });
            }
            Job::Resize(pixels) => self.pixels = Some(clamp_pixels(pixels)),
            Job::Wallpaper(path) => self.wallpaper = Some(path),
        }
    }
}

pub const fn initial_pixels() -> u32 {
    DEFAULT_PIXELS
}

fn clamp_pixels(pixels: u32) -> u32 {
    match pixels {
        0 => DEFAULT_PIXELS,
        pixels => pixels.clamp(MIN_PIXELS, MAX_PIXELS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::starter::starter_document;

    fn render(generation: u64) -> Job {
        Job::Render {
            generation,
            document: Arc::new(starter_document().expect("builds")),
            appearance: Appearance::Default,
        }
    }

    #[test]
    fn only_the_newest_of_each_job_survives() {
        let mut queue = Queue::default();
        for job in [
            render(1),
            Job::Resize(300),
            render(2),
            Job::Resize(400),
            Job::Wallpaper("a".into()),
            Job::Wallpaper("b".into()),
        ] {
            queue.absorb(job);
        }
        assert_eq!(queue.render.map(|render| render.generation), Some(2));
        assert_eq!(queue.pixels, Some(400));
        assert_eq!(queue.wallpaper, Some(PathBuf::from("b")));
    }

    #[test]
    fn sizes_are_clamped_and_zero_means_the_default() {
        let mut queue = Queue::default();
        queue.absorb(Job::Resize(5));
        assert_eq!(queue.pixels, Some(MIN_PIXELS));
        queue.absorb(Job::Resize(99_999));
        assert_eq!(queue.pixels, Some(MAX_PIXELS));
        queue.absorb(Job::Resize(0));
        assert_eq!(queue.pixels, Some(DEFAULT_PIXELS));
    }
}

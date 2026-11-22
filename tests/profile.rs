//! Frame times, allocations, heap and preview latency of the whole window on
//! Impeller's offscreen target, with the real render worker running.
//!
//! `cargo test --profile profiling --test profile -- --ignored --nocapture`

mod support;

use std::io::Write;
use std::time::{Duration, Instant};

use crowntest::{Query, Role, role};
use crownui::ext::InlineApp;
use crownui::ext::TextSystem;
use crownui::kit::{INTER_FAMILY, inter_font};
use crownui::prelude::{Point, Rect, Size};
use iconsmith::app::Studio;
use iconsmith::app::backdrop::Backdrop;
use iconsmith::app::selection::Selection;
use iconsmith::document::{Appearance, Unit};
use iconsmith::util::alloc_count::{
    AllocationTally, CountingAllocator, live_bytes, peak_bytes, reset_peak,
};
use iconsmith::util::texture::replace_texture;
use impeller::{ImpellerBackend, Offscreen};
use semantics::UiAction;
use support::{HEIGHT, Tasks, WIDTH, untitled, window};
use taffy_layout::TaffyEngine;

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

const FRAME: Duration = Duration::from_micros(16_667);
const IDLE_FRAMES: usize = 120;
const DRAG_STEPS: usize = 40;

type OffscreenApp = InlineApp<ImpellerBackend, TaffyEngine>;

struct Profiler {
    app: OffscreenApp,
    tasks: Tasks,
    studio: Studio,
    now: Duration,
}

#[derive(Default)]
struct Sample {
    frames: Vec<Duration>,
    allocations: AllocationTally,
    ui_allocations: AllocationTally,
    latency: Duration,
}

impl Profiler {
    fn new() -> Self {
        let surface = Offscreen {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            scale: 1.0,
        };
        let (root, held) = window(untitled(), true);
        let mut app = OffscreenApp::with_surface(
            root,
            TaffyEngine::new(),
            Size::new(WIDTH, HEIGHT),
            1.0,
            &surface,
        )
        .expect("an offscreen renderer");
        app.text_cache()
            .system_mut()
            .register_font(inter_font().to_vec(), Some(INTER_FAMILY))
            .expect("Inter registers");
        let tasks = Tasks::install(app.ui());
        Self {
            app,
            tasks,
            studio: held.get().expect("the window mounts"),
            now: Duration::ZERO,
        }
    }

    /// One frame; whether a worker delivered something before it.
    fn frame(&mut self, frames: &mut Vec<Duration>) -> bool {
        self.now += FRAME;
        let started = Instant::now();
        let delivered = self.tasks.deliver(self.app.ui());
        self.app.frame_at(self.now).expect("a frame renders");
        frames.push(started.elapsed());
        delivered
    }

    fn busy(&mut self) -> bool {
        let rendering = self.studio.previews.is_rendering(self.app.ui().cx());
        let ui = self.app.ui();
        rendering || ui.needs_frame() || ui.wants_animation_frame()
    }

    /// Frames until nothing animates and the workers are quiet.
    fn settle(&mut self, frames: &mut Vec<Duration>) -> Duration {
        support::settle(|| {
            let delivered = self.frame(frames);
            delivered || self.busy()
        })
    }

    fn find(&mut self, query: Query) -> Option<semantics::SemanticNode> {
        query
            .find_all(self.app.ui().semantic_tree())
            .into_iter()
            .next()
            .cloned()
    }

    fn act(&mut self, query: Query, action: UiAction, sample: &mut Sample) -> bool {
        let Some(node) = self.find(query) else {
            return false;
        };
        let performed = self.app.ui().perform(node.id, &action).is_ok();
        sample.latency += self.settle(&mut sample.frames);
        performed
    }

    fn drag_across(&mut self, query: Query, sample: &mut Sample) -> bool {
        let Some(node) = self.find(query) else {
            return false;
        };
        let track: Rect = node.bounds;
        for step in 0..=DRAG_STEPS {
            let x = track.min_x() + track.size.width * step as f32 / DRAG_STEPS as f32;
            let to = Point::new(x, track.center().y);
            _ = self.app.ui().perform(node.id, &UiAction::Drag { to });
            self.frame(&mut sample.frames);
        }
        sample.latency = self.settle(&mut sample.frames);
        true
    }

    fn free_textures(&mut self) {
        let previews = self.studio.previews;
        let cx = self.app.ui().cx();
        for slot in [previews.icon, previews.wallpaper]
            .into_iter()
            .chain(Appearance::ALL.map(|appearance| previews.thumbnail(appearance)))
        {
            replace_texture(cx, slot, None);
        }
        let layers = previews.layers.with_untracked(cx, |layers| {
            layers
                .values()
                .map(|texture| texture.image)
                .collect::<Vec<_>>()
        });
        previews.layers.set(cx, Default::default());
        layers.into_iter().for_each(|image| cx.release_image(image));
        self.settle(&mut Vec::new());
    }

    /// UI-thread allocations of the frame after `change`, averaged.
    fn frame_after(
        &mut self,
        label: &str,
        mut change: impl FnMut(&mut crownui::prelude::Cx, usize),
    ) {
        let mut total = 0;
        for step in 0..DRAG_STEPS {
            change(self.app.ui().cx(), step);
            self.app.ui().update(self.now);
            let start = AllocationTally::this_thread();
            self.frame(&mut Vec::new());
            total += AllocationTally::this_thread().since(start).count;
        }
        self.settle(&mut Vec::new());
        println!("frame after {label}: {} allocs", total / DRAG_STEPS as u64);
    }

    /// UI-thread allocations of one opacity edit, stage by stage.
    fn breakdown(&mut self) {
        let studio = self.studio;
        let (mut edit, mut update, mut frame) = (0, 0, 0);
        for step in 0..DRAG_STEPS {
            let value = Unit::new(step as f32 / DRAG_STEPS as f32);
            let start = AllocationTally::this_thread();
            studio.editor.update(self.app.ui().cx(), |editor| {
                editor.set_layer_opacity(Appearance::Default, value);
            });
            let edited = AllocationTally::this_thread();
            self.app.ui().update(self.now);
            let updated = AllocationTally::this_thread();
            self.frame(&mut Vec::new());
            let framed = AllocationTally::this_thread();
            edit += edited.since(start).count;
            update += updated.since(edited).count;
            frame += framed.since(updated).count;
        }
        self.settle(&mut Vec::new());
        let per = |total: u64| total / DRAG_STEPS as u64;
        println!(
            "one opacity edit: {} allocs to edit, {} to update views, {} to frame",
            per(edit),
            per(update),
            per(frame)
        );
    }

    fn measure(&mut self, label: &str, scenario: impl FnOnce(&mut Self, &mut Sample) -> bool) {
        reset_peak();
        let before = AllocationTally::now();
        let ui_before = AllocationTally::this_thread();
        let mut sample = Sample::default();
        if !scenario(self, &mut sample) {
            println!("{label:<30} skipped: nothing to drive yet");
            return;
        }
        sample.allocations = AllocationTally::now().since(before);
        sample.ui_allocations = AllocationTally::this_thread().since(ui_before);
        sample.report(label);
    }
}

impl Sample {
    fn report(mut self, label: &str) {
        if self.frames.is_empty() {
            return;
        }
        self.frames.sort_unstable();
        let count = self.frames.len();
        let millis = |duration: Duration| duration.as_secs_f64() * 1e3;
        let percentile =
            |fraction: f64| millis(self.frames[((count - 1) as f64 * fraction) as usize]);
        let mean = millis(self.frames.iter().sum::<Duration>()) / count as f64;
        println!(
            "{label:<30} {count:>5} {mean:>6.2} {:>6.2} {:>6.2} {:>6.2} {:>8.0} {:>8.1} {:>8.0} {:>8.0} {:>8} {:>8}",
            percentile(0.5),
            percentile(0.95),
            percentile(1.0),
            self.ui_allocations.count as f64 / count as f64,
            self.ui_allocations.bytes as f64 / count as f64 / 1024.0,
            self.allocations.count as f64 / count as f64,
            millis(self.latency),
            live_bytes() / 1024,
            peak_bytes() / 1024,
        );
    }
}

fn resident_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("VmRSS:"))
                .and_then(|value| value.trim().trim_end_matches(" kB").parse().ok())
        })
        .unwrap_or(0)
}

#[test]
#[ignore = "needs a GPU; prints a frame profile"]
fn profile_frames() {
    println!(
        "{:<30} {:>5} {:>6} {:>6} {:>6} {:>6} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "scenario",
        "frames",
        "mean",
        "p50",
        "p95",
        "max",
        "ui all/f",
        "ui KiB/f",
        "all/f",
        "lat ms",
        "live KiB",
        "peak KiB"
    );
    let mut profiler = Profiler::new();
    profiler.measure("startup to sharp preview", |profiler, sample| {
        sample.latency = profiler.settle(&mut sample.frames);
        true
    });
    profiler.measure("forced redraw", |profiler, sample| {
        (0..IDLE_FRAMES).for_each(|_| {
            profiler.frame(&mut sample.frames);
        });
        true
    });
    let wakeups = (0..IDLE_FRAMES)
        .filter(|_| {
            profiler.frame(&mut Vec::new());
            profiler.busy()
        })
        .count();
    println!("idle frames the UI asked for: {wakeups} of {IDLE_FRAMES}");
    profiler.measure("select every row", |profiler, sample| {
        let rows = role(Role::ListItem).find_all(profiler.app.ui().semantic_tree());
        let names: Vec<String> = rows
            .into_iter()
            .filter_map(|row| row.name.clone())
            .collect();
        for name in &names {
            profiler.act(role(Role::ListItem).name(name), UiAction::Click, sample);
        }
        !names.is_empty()
    });
    let studio = profiler.studio;
    studio.select(
        profiler.app.ui().cx(),
        Selection::Layer { group: 0, layer: 0 },
    );
    profiler.settle(&mut Vec::new());
    profiler.measure("drag layer Opacity", |profiler, sample| {
        profiler.drag_across(role(Role::Slider).name("Opacity"), sample)
    });
    profiler.breakdown();
    profiler.frame_after("nothing", |_, _| {});
    profiler.frame_after("status text", |cx, step| {
        studio.status.set(cx, Some(format!("{step}")))
    });
    profiler.frame_after("backdrop repaint", |cx, step| {
        studio.backdrop.set(cx, Backdrop::from_index(step % 2));
    });
    profiler.measure("drag colour picker", |profiler, sample| {
        profiler.drag_across(role(Role::Slider).name("Saturation and brightness"), sample)
    });
    profiler.measure("preview Dark appearance", |profiler, sample| {
        profiler.act(role(Role::Button).name("Dark"), UiAction::Click, sample)
    });
    profiler.measure("wallpaper backdrop", |profiler, sample| {
        profiler.act(
            role(Role::RadioButton).name("Wallpaper backdrop"),
            UiAction::Click,
            sample,
        )
    });
    profiler.measure("zoom 100%", |profiler, sample| {
        profiler.act(
            role(Role::RadioButton).name("100%"),
            UiAction::Click,
            sample,
        )
    });
    profiler.measure("undo everything", |profiler, sample| {
        let mut undone = false;
        while profiler
            .find(role(Role::Button).name("Undo"))
            .is_some_and(|undo| !undo.states.disabled)
        {
            undone |= profiler.act(role(Role::Button).name("Undo"), UiAction::Click, sample);
        }
        undone
    });
    println!(
        "live heap {} KiB, resident {} KiB",
        live_bytes() / 1024,
        resident_kib()
    );
    profiler.free_textures();
    std::io::stdout().flush().ok();
    // The NVIDIA EGL driver crashes destroying the headless context, on drop and at exit alike.
    // SAFETY: `_exit` ends the process at once; nothing runs after it.
    unsafe { libc::_exit(0) };
}

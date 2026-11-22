//! The real window rendered by Impeller offscreen, in a few states, written
//! to `$ICONSMITH_RENDER_DIR/<state>.png` for looking at.
//!
//! `ICONSMITH_RENDER_DIR=/tmp/shots cargo test --test screenshots -- --ignored`

mod support;

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use crowntest::{Role, role};
use crownui::ext::{InlineApp, TextSystem};
use crownui::kit::Theme;
use crownui::kit::{INTER_FAMILY, inter_font};
use crownui::prelude::{Point, Size};
use iconsmith::app::Studio;
use iconsmith::app::selection::Selection;
use iconsmith::document::Appearance;
use impeller::{ImpellerBackend, Offscreen, encode_png};
use input::{PointerButton, PointerEvent};
use support::{HEIGHT, Tasks, WIDTH, themed_window, untitled};
use taffy_layout::TaffyEngine;
use windowing::WindowEvent;

const FRAME: Duration = Duration::from_micros(16_667);
const SCALE: f32 = 2.0;

type OffscreenApp = InlineApp<ImpellerBackend, TaffyEngine>;

fn settle(app: &mut OffscreenApp, tasks: &Tasks, studio: Studio, now: &mut Duration) {
    support::settle(|| {
        *now += FRAME;
        let delivered = tasks.deliver(app.ui());
        app.frame_at(*now).expect("a frame renders");
        let rendering = studio.previews.is_rendering(app.ui().cx());
        delivered || rendering || app.needs_frame()
    });
}

/// A secondary click on the sidebar row named `name`, opening its menu.
fn right_click(app: &mut OffscreenApp, name: &str) {
    let rows = role(Role::ListItem)
        .name(name)
        .find_all(app.ui().semantic_tree());
    let row = rows.first();
    let Some(bounds) = row.map(|row| row.bounds) else {
        panic!("no row named {name}");
    };
    let press = PointerEvent {
        button: Some(PointerButton::Secondary),
        timestamp: app.now(),
        ..PointerEvent::mouse(Point::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        ))
    };
    for event in [
        WindowEvent::PointerDown(press),
        WindowEvent::PointerUp(press),
    ] {
        app.handle(&event).expect("the click lands");
    }
}

fn shoot(app: &OffscreenApp, directory: &Path, state: &str) {
    let pixels = app.renderer().read_pixels().expect("pixels read back");
    let png = encode_png(&pixels).expect("PNG encodes");
    std::fs::write(directory.join(format!("{state}.png")), png).expect("PNG writes");
}

#[test]
#[ignore = "needs a GPU and ICONSMITH_RENDER_DIR; writes PNGs"]
fn render_states() {
    let Some(directory) = std::env::var_os("ICONSMITH_RENDER_DIR") else {
        return;
    };
    let directory = Path::new(&directory);
    std::fs::create_dir_all(directory).expect("the render directory exists");
    let surface = Offscreen {
        width: (WIDTH * SCALE) as u32,
        height: (HEIGHT * SCALE) as u32,
        scale: SCALE,
    };
    let (root, held) = themed_window(untitled());
    let mut app = OffscreenApp::with_surface(
        root,
        TaffyEngine::new(),
        Size::new(WIDTH, HEIGHT),
        SCALE,
        &surface,
    )
    .expect("an offscreen renderer");
    app.text_cache()
        .system_mut()
        .register_font(inter_font().to_vec(), Some(INTER_FAMILY))
        .expect("Inter registers");
    let tasks = Tasks::install(app.ui());
    let (studio, theme) = held.get().expect("the window mounts");
    let mut now = Duration::ZERO;

    settle(&mut app, &tasks, studio, &mut now);
    shoot(&app, directory, "icon");

    studio.select(app.ui().cx(), Selection::Layer { group: 0, layer: 0 });
    settle(&mut app, &tasks, studio, &mut now);
    shoot(&app, directory, "layer");

    theme.set(app.ui().cx(), Theme::dark());
    settle(&mut app, &tasks, studio, &mut now);
    shoot(&app, directory, "layer-dark-theme");

    studio.appearance.set(app.ui().cx(), Appearance::Dark);
    settle(&mut app, &tasks, studio, &mut now);
    shoot(&app, directory, "layer-dark");

    studio.appearance.set(app.ui().cx(), Appearance::Default);
    studio.editor.update(app.ui().cx(), |editor| {
        editor.toggle_marked(Selection::Layer { group: 0, layer: 1 });
    });
    settle(&mut app, &tasks, studio, &mut now);
    right_click(&mut app, "Path 2");
    settle(&mut app, &tasks, studio, &mut now);
    shoot(&app, directory, "row-menu");

    std::io::stdout().flush().ok();
    // The NVIDIA EGL driver crashes destroying the headless context, on drop and at exit alike.
    // SAFETY: `_exit` ends the process at once; nothing runs after it.
    unsafe { libc::_exit(0) };
}

//! The whole window, driven headlessly the way a person drives it, with the
//! real render and file workers running.

mod support;

use std::path::PathBuf;

use crowntest::{Role, TestApp, role, text};
use crownui::prelude::Point;
use iconsmith::app::selection::Selection;
use iconsmith::app::{Studio, Zoom};
use iconsmith::bundle;
use iconsmith::document::{Appearance, Rgba, Unit};
use iconsmith::import::split;
use iconsmith::style::stylize;
use semantics::UiAction;
use support::{HEIGHT, Tasks, WIDTH, untitled, window, window_at};

struct Window {
    app: TestApp,
    tasks: Tasks,
    studio: Studio,
}

impl Window {
    fn open() -> Self {
        Self::mount(window(untitled(), true))
    }

    fn mount(
        (root, held): (
            impl crownui::prelude::View,
            std::rc::Rc<std::cell::Cell<Option<Studio>>>,
        ),
    ) -> Self {
        let mut app = TestApp::with_size(root, WIDTH, HEIGHT);
        let tasks = Tasks::install(app.ui());
        let studio = held.get().expect("the window mounts");
        let mut window = Self { app, tasks, studio };
        window.settle();
        window
    }

    /// Frames until the workers are idle and nothing animates.
    fn settle(&mut self) {
        let Self { app, tasks, studio } = self;
        support::settle(|| {
            let delivered = tasks.deliver(app.ui());
            app.settle();
            let cx = app.ui().cx();
            delivered || studio.previews.is_rendering(cx) || studio.busy.get(cx)
        });
    }

    fn icon_width(&mut self) -> Option<u32> {
        self.studio
            .previews
            .icon
            .get(self.app.ui().cx())
            .map(|icon| icon.width)
    }

    fn layer_opacity(&mut self) -> Unit {
        self.studio.editor.with(self.app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0].opacity
        })
    }

    fn first_layer_name(&mut self) -> String {
        self.studio.editor.with(self.app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0].name.clone()
        })
    }

    fn select_first_layer(&mut self) {
        let name = self.first_layer_name();
        self.app.click(role(Role::ListItem).name(&name));
        self.settle();
    }

    fn layer_count(&mut self) -> usize {
        self.studio.editor.with(self.app.ui().cx(), |editor| {
            editor.document().groups[0].layers.len()
        })
    }
}

#[test]
fn opening_renders_the_preview_every_thumbnail_and_every_layer() {
    let mut window = Window::open();
    let assets = window.studio.editor.with(window.app.ui().cx(), |editor| {
        editor.document().assets.len()
    });
    let cx = window.app.ui().cx();
    assert!(window.studio.previews.icon.get(cx).is_some());
    for appearance in Appearance::ALL {
        assert!(
            window
                .studio
                .previews
                .thumbnail(appearance)
                .get(cx)
                .is_some(),
            "{appearance:?}"
        );
    }
    assert_eq!(
        window
            .studio
            .previews
            .layers
            .with(cx, |layers| layers.len()),
        assets
    );
    assert_eq!(
        window.app.inline().renderer().image_count(),
        1 + Appearance::ALL.len() + assets
    );
}

#[test]
fn the_preview_is_rendered_at_its_size_on_screen() {
    let mut window = Window::open();
    let fitted = window.icon_width().expect("a preview");
    assert!(
        fitted > 128 && fitted < 1024,
        "fitted to the canvas: {fitted}"
    );
    window
        .app
        .click(role(Role::RadioButton).name(Zoom::Actual.label()));
    window.settle();
    assert_eq!(window.icon_width(), Some(1024));
}

#[test]
fn an_inspector_edit_rerenders_and_undo_restores_it() {
    let mut window = Window::open();
    window.select_first_layer();
    let before = window.studio.previews.icon.get(window.app.ui().cx());
    window
        .app
        .focus(role(Role::Slider).name("Opacity"))
        .press_key("Home");
    window.settle();
    assert_eq!(window.layer_opacity(), Unit::ZERO);
    assert_ne!(
        window.studio.previews.icon.get(window.app.ui().cx()),
        before,
        "a new preview"
    );
    assert!(window.app.exists(text("Untitled.icon •")));

    window.app.click(role(Role::Button).name("Undo"));
    window.settle();
    assert_eq!(window.layer_opacity(), Unit::FULL);
    assert_eq!(
        window
            .app
            .find(role(Role::Slider).name("Opacity"))
            .value
            .as_deref(),
        Some("1")
    );
}

#[test]
fn shortcuts_duplicate_delete_and_undo() {
    let mut window = Window::open();
    window.select_first_layer();
    let layers = window.layer_count();
    window.app.press_key("Ctrl+D");
    assert_eq!(window.layer_count(), layers + 1);
    window.app.press_key("Delete");
    assert_eq!(window.layer_count(), layers);
    window.app.press_key("Ctrl+Z");
    assert_eq!(window.layer_count(), layers + 1);
    window.app.press_key("Ctrl+Shift+Z");
    assert_eq!(window.layer_count(), layers);
}

#[test]
fn keys_typed_into_a_field_never_reach_the_document() {
    let mut window = Window::open();
    window.select_first_layer();
    let layers = window.layer_count();
    let name = window.first_layer_name();
    window
        .app
        .focus(role(Role::TextField).name("Name"))
        .press_key("End")
        .press_key("Backspace");
    window.app.press_key("Home").press_key("Delete");
    assert_eq!(
        window.layer_count(),
        layers,
        "Delete edited the text, not the layers"
    );
    assert_eq!(window.first_layer_name(), name[1..name.len() - 1]);
}

#[test]
fn previewing_dark_turns_edits_into_dark_overrides() {
    let mut window = Window::open();
    window.select_first_layer();
    window.app.click(role(Role::Button).name("Dark"));
    window.settle();
    assert!(window.app.exists(role(Role::Heading).name("Appearance")));
    window
        .app
        .focus(role(Role::Slider).name("Opacity"))
        .press_key("Home");
    window.settle();
    let layer = window.studio.editor.with(window.app.ui().cx(), |editor| {
        editor.document().groups[0].layers[0].clone()
    });
    assert_eq!(layer.opacity, Unit::FULL);
    assert_eq!(layer.opacity_for(Appearance::Dark), Unit::ZERO);
    window.app.click(role(Role::Button).name("Use Default"));
    let cx = window.app.ui().cx();
    let overridden = window
        .studio
        .editor
        .with(cx, |editor| editor.has_override(Appearance::Dark));
    assert!(!overridden);
}

#[test]
fn saving_writes_a_bundle_that_opens_again() {
    let path: PathBuf =
        std::env::temp_dir().join(format!("iconsmith-window-{}.icon", std::process::id()));
    let mut window = Window::mount(window_at(untitled(), Some(path.clone()), true));
    window.app.click(role(Role::ListItem).name("Glyph"));
    assert_eq!(
        window.studio.selection(window.app.ui().cx()),
        Selection::Group(0)
    );
    window.app.press_key("Ctrl+D");
    window.app.press_key("Ctrl+S");
    window.settle();
    assert!(window.app.exists(text(format!("Saved {}", path.display()))));
    assert!(
        window.app.exists(text("Untitled.icon")),
        "saved: no unsaved marker"
    );
    let saved = bundle::load(&path).expect("the bundle loads");
    let current = window
        .studio
        .editor
        .with(window.app.ui().cx(), |editor| editor.document().clone());
    assert_eq!(saved, current);
    std::fs::remove_dir_all(&path).ok();
}

#[test]
fn replaced_previews_never_pile_up_on_the_gpu() {
    let mut window = Window::open();
    let settled = window.app.inline().renderer().image_count();
    window.select_first_layer();
    for _ in 0..5 {
        window
            .app
            .focus(role(Role::Slider).name("Opacity"))
            .press_key("ArrowLeft");
        window.settle();
    }
    window.app.click(role(Role::Button).name("Mono"));
    window.settle();
    assert_eq!(window.app.inline().renderer().image_count(), settled);
}

fn enclosure(window: &mut Window) -> Rgba {
    window.studio.editor.with(window.app.ui().cx(), |editor| {
        editor.document().background.fill.key_color()
    })
}

#[test]
fn dragging_contrast_recolours_the_enclosure_live() {
    const STEPS: u16 = 12;
    let lime = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="#ddff4a"/></svg>"##;
    let document = stylize("Lime", split(lime.as_bytes()).expect("imports")).expect("styles");
    let mut window = Window::mount(window(document, true));
    let matched = enclosure(&mut window);
    let slider = window.app.find(role(Role::Slider).name("Contrast"));
    let mut previews = Vec::new();
    for step in 0..=STEPS {
        let x =
            slider.bounds.min_x() + slider.bounds.size.width * f32::from(step) / f32::from(STEPS);
        let to = Point::new(x, slider.bounds.center().y);
        _ = window.app.ui().perform(slider.id, &UiAction::Drag { to });
        std::thread::sleep(std::time::Duration::from_millis(30));
        window.tasks.deliver(window.app.ui());
        window.app.settle();
        let icon = window.studio.previews.icon.get(window.app.ui().cx());
        if previews.last() != Some(&icon) {
            previews.push(icon);
        }
    }
    window.settle();
    let deepest = enclosure(&mut window);
    assert!(
        deepest.to_oklch()[0] < matched.to_oklch()[0],
        "{matched} → {deepest}"
    );
    assert!(
        previews.len() > 3,
        "the preview followed the drag only {} times",
        previews.len()
    );
}

//! Captures every editor state for the CrownOS-Design Figma file. Run both appearances with
//! `../crownui/capture/scripts/capture-app.sh .`; output lands in `$CROWN_DESIGN_DIR`.

#[path = "../tests/support/mod.rs"]
mod support;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{Context, Result, anyhow};
use capture::{CaptureApp, Carrier};
use crowntest::{Query, Role, role};
use crownui::ext::Modifiers;
use crownui::kit::{icons, provide_configured_theme};
use crownui::prelude::{Point, component};
use iconsmith::app::backdrop::{Backdrop, Wallpapers};
use iconsmith::app::files::FileEvent;
use iconsmith::app::{Studio, app_config, starter_document};
use iconsmith::document::{Document, Position};
use iconsmith::import::split;
use iconsmith::style::{add_parts, stylize};
use iconsmith::ui::shell;
use input::{PointerButton, PointerEvent};
use support::Tasks;
use windowing::WindowEvent;

const SUN_AND_CLOUD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="15.5" cy="7" r="4.5" fill="#FFB020"/><path fill="#4C9BFF" d="M7 18h9.5a4.5 4.5 0 0 0 .5-8.97A6 6 0 0 0 5.6 9.2 4.5 4.5 0 0 0 7 18z"/></svg>"##;
const RAIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#4C9BFF" stroke-width="2" stroke-linecap="round"><path d="M8 20v2"/><path d="M12 20v2"/><path d="M16 20v2"/></svg>"##;
const WEATHER_LAYERS: [&[&str]; 2] = [&["Sun", "Cloud"], &["Drop 1", "Drop 2", "Drop 3"]];
const WEATHER_POSITIONS: [Position; 2] = [
    Position {
        x: 0.0,
        y: -70.0,
        scale: 1.0,
    },
    Position {
        x: 10.0,
        y: 250.0,
        scale: 0.45,
    },
];
const SOLID_SWATCH: &str = "#30b0c7";
const CENTRE_SCALE: f32 = 0.7;
const BADGE_SCALE: f32 = 0.3;
const BADGE_SPOTS: [(f32, f32); 5] = [
    (-250.0, -250.0),
    (250.0, -250.0),
    (-250.0, 250.0),
    (250.0, 250.0),
    (0.0, 290.0),
];
const WALLPAPER_SIZE: (u32, u32) = (1920, 1080);
const WALLPAPER_TONES: [([u8; 3], [u8; 3]); 2] = [
    ([46, 72, 160], [214, 120, 170]),
    ([20, 110, 120], [230, 200, 120]),
];
const SAVED_BUNDLE: &str = "/home/user/Icons/Weather.icon";
const THEME_FOLDER: &str = "/home/user/.local/share/icons/hicolor";
const EXPORTED_FILES: usize = 30;
const IMPORT_FAILURE: &str = "cannot import /home/user/Downloads/logo.svg: the SVG draws nothing";
/// Long enough apart that two right-clicks never read as a double-click.
const CLICK_GAP_MS: u64 = 1000;

fn stroked(body: &str) -> String {
    format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black""#,
            r#" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#
        ),
        body
    )
}

fn weather() -> Result<Document> {
    let mut document = stylize("Weather", split(SUN_AND_CLOUD.as_bytes())?)?;
    add_parts(&mut document, "Rain", split(RAIN.as_bytes())?)?;
    for ((group, names), position) in document
        .groups
        .iter_mut()
        .zip(WEATHER_LAYERS)
        .zip(WEATHER_POSITIONS)
    {
        group.position = position;
        for (layer, name) in group.layers.iter_mut().zip(names) {
            layer.name = (*name).to_owned();
        }
    }
    Ok(document)
}

fn many_groups() -> Result<Document> {
    let mut document = stylize("Camera", split(stroked(icons::CAMERA).as_bytes())?)?;
    for (name, glyph) in [
        ("Heart", icons::HEART),
        ("Music", icons::MUSIC),
        ("Leaf", icons::LEAF),
        ("Compass", icons::COMPASS),
        ("Rocket", icons::ROCKET),
    ] {
        add_parts(&mut document, name, split(stroked(glyph).as_bytes())?)?;
    }
    let (centre, badges) = document
        .groups
        .split_first_mut()
        .context("the camera group exists")?;
    centre.position.scale = CENTRE_SCALE;
    for (group, (x, y)) in badges.iter_mut().zip(BADGE_SPOTS) {
        group.position = Position {
            x,
            y,
            scale: BADGE_SCALE,
        };
    }
    Ok(document)
}

fn empty() -> Result<Document> {
    let mut document = starter_document()?;
    document.groups.clear();
    Ok(document)
}

/// Soft two-tone gradients standing in for desktop wallpapers.
fn fixture_wallpapers(directory: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(directory)?;
    WALLPAPER_TONES
        .iter()
        .enumerate()
        .map(|(index, (from, to))| {
            let path = directory.join(format!("wallpaper-{index}.png"));
            let (width, height) = WALLPAPER_SIZE;
            let image = image::RgbImage::from_fn(width, height, |x, y| {
                let share = (x as f32 / width as f32 + y as f32 / height as f32) / 2.0;
                image::Rgb(std::array::from_fn(|channel| {
                    let (start, end) = (f32::from(from[channel]), f32::from(to[channel]));
                    (start + (end - start) * share).round() as u8
                }))
            });
            image.save(&path)?;
            Ok(path)
        })
        .collect()
}

struct Window {
    app: CaptureApp,
    tasks: Tasks,
    studio: Studio,
}

impl Window {
    fn open(document: Document, wallpapers: Vec<PathBuf>) -> Result<Self> {
        let held = Rc::new(Cell::new(None));
        let hold = Rc::clone(&held);
        let root = component(move |cx| {
            provide_configured_theme(cx);
            let studio = Studio::new(cx, document, None, Wallpapers::new(wallpapers));
            studio.start(cx);
            hold.set(Some(studio));
            shell(cx, studio)
        });
        let mut app = capture::mount_app(root, &app_config(), None)?;
        let tasks = Tasks::install(app.ui());
        let studio = held
            .get()
            .ok_or_else(|| anyhow!("the window did not mount"))?;
        let mut window = Self { app, tasks, studio };
        window.settle();
        Ok(window)
    }

    /// Frames until the workers are idle, the wallpaper (if shown) is loaded and nothing animates.
    fn settle(&mut self) {
        let Self { app, tasks, studio } = self;
        support::settle(|| {
            let delivered = tasks.deliver(app.ui());
            app.settle();
            let cx = app.ui().cx();
            let wallpaper_pending = studio.backdrop.get(cx) == Backdrop::Wallpaper
                && studio
                    .wallpapers
                    .with(cx, |wallpapers| !wallpapers.paths.is_empty())
                && studio.previews.wallpaper.get(cx).is_none();
            delivered || studio.previews.is_rendering(cx) || wallpaper_pending
        });
    }

    fn shoot(&mut self, carrier: &mut Carrier, group: &str, name: &str, about: &str) -> Result<()> {
        self.settle();
        carrier.capture_state(&mut self.app, group, name, about)?;
        Ok(())
    }

    fn click(&mut self, query: Query) -> &mut Self {
        self.app.click(query);
        self.settle();
        self
    }

    fn layer_name(&mut self, group: usize, layer: usize) -> Result<String> {
        self.studio
            .editor
            .with(self.app.ui().cx(), |editor| {
                editor
                    .document()
                    .groups
                    .get(group)
                    .and_then(|group| group.layers.get(layer))
                    .map(|layer| layer.name.clone())
            })
            .ok_or_else(|| anyhow!("no layer {layer} in group {group}"))
    }

    fn row_centre(&mut self, name: &str) -> Result<Point> {
        let rows = role(Role::ListItem)
            .name(name)
            .find_all(self.app.ui().semantic_tree());
        let bounds = rows
            .first()
            .map(|row| row.bounds)
            .with_context(|| format!("no row named {name}"))?;
        Ok(Point::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        ))
    }

    fn click_row(&mut self, name: &str, modifiers: Modifiers) {
        self.app.advance_ms(CLICK_GAP_MS);
        self.app
            .hold_modifiers(modifiers)
            .click(role(Role::ListItem).name(name))
            .hold_modifiers(Modifiers::NONE);
        self.settle();
    }

    /// A secondary-button click on the row, as a mouse opens its menu.
    fn right_click_row(&mut self, name: &str) -> Result<()> {
        let centre = self.row_centre(name)?;
        self.app.advance_ms(CLICK_GAP_MS);
        let press = PointerEvent {
            button: Some(PointerButton::Secondary),
            timestamp: self.app.inline().now(),
            ..PointerEvent::mouse(centre)
        };
        self.app
            .deliver(WindowEvent::PointerDown(press))
            .deliver(WindowEvent::PointerUp(press));
        self.settle();
        Ok(())
    }

    fn report(&mut self, event: FileEvent) {
        self.studio.on_file_event(self.app.ui().cx(), event);
    }
}

const CTRL: Modifiers = Modifiers {
    ctrl_key: true,
    ..Modifiers::NONE
};

fn radio(name: &str) -> Query {
    role(Role::RadioButton).name(name)
}

fn button(name: &str) -> Query {
    role(Role::Button).name(name)
}

fn main_window(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Main window";
    let mut window = Window::open(starter_document()?, Vec::new())?;
    window.shoot(
        carrier,
        GROUP,
        "Starter icon",
        "A fresh window: the styled sparkle, Icon page",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    window.shoot(
        carrier,
        GROUP,
        "Colour artwork",
        "A two-group colour glyph on tinted glass",
    )?;
    window.click(radio("Circle"));
    window.shoot(
        carrier,
        GROUP,
        "Unsaved edit",
        "Circle base shape; title marked, Undo enabled",
    )?;
    Ok(())
}

fn inspector_pages(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Inspector pages";
    let mut window = Window::open(weather()?, Vec::new())?;
    window
        .app
        .scroll(role(Role::ScrollView).name("Inspector"), 2000.0);
    window.shoot(
        carrier,
        GROUP,
        "Icon page, scrolled",
        "The Enclosure glass sliders at the foot",
    )?;

    window.click_row("Glyph", Modifiers::NONE);
    window.shoot(
        carrier,
        GROUP,
        "Group page",
        "Group name, visibility, opacity and composition",
    )?;

    let layer = window.layer_name(0, 1)?;
    window.click_row(&layer, Modifiers::NONE);
    window.shoot(
        carrier,
        GROUP,
        "Layer page",
        "Layer name, opacity, blend mode and fill",
    )?;
    window
        .app
        .scroll(role(Role::ScrollView).name("Inspector"), 2000.0);
    window.shoot(
        carrier,
        GROUP,
        "Layer page, scrolled",
        "Glass effects and composition",
    )?;
    Ok(())
}

fn fills(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Fills";
    let mut window = Window::open(weather()?, Vec::new())?;
    window.click(role(Role::Switch).name("Match Artwork"));
    window.shoot(
        carrier,
        GROUP,
        "Background auto, unmatched",
        "Auto enclosure colour, Match Artwork off",
    )?;
    window.click(radio("Solid")).click(button(SOLID_SWATCH));
    window.shoot(
        carrier,
        GROUP,
        "Background solid",
        "A flat enclosure colour with picker and swatches",
    )?;
    window.click(radio("Gradient")).click(radio("End"));
    window.shoot(
        carrier,
        GROUP,
        "Background gradient",
        "Two-stop gradient, editing the End stop",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    let layer = window.layer_name(0, 1)?;
    window.click_row(&layer, Modifiers::NONE);
    window.click(radio("Original"));
    window.shoot(
        carrier,
        GROUP,
        "Layer original",
        "The artwork keeps its own colours",
    )?;
    window.click(radio("Solid"));
    window.shoot(carrier, GROUP, "Layer solid", "A flat layer colour")?;
    window.click(radio("Gradient"));
    window.shoot(
        carrier,
        GROUP,
        "Layer gradient",
        "A two-stop layer gradient with its angle",
    )?;
    window.click(radio("Auto"));
    window.shoot(
        carrier,
        GROUP,
        "Layer auto",
        "An automatic shade with depth and angle",
    )?;
    Ok(())
}

fn appearances(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Appearances";
    let mut window = Window::open(weather()?, Vec::new())?;
    window.click(button("Dark"));
    window.shoot(
        carrier,
        GROUP,
        "Dark preview",
        "Previewing Dark: the banner explains overrides",
    )?;
    window.click(button("Mono"));
    window.shoot(carrier, GROUP, "Mono preview", "Previewing Mono")?;

    window.click(button("Dark"));
    let layer = window.layer_name(0, 1)?;
    window.click_row(&layer, Modifiers::NONE);
    window
        .app
        .focus(role(Role::Slider).name("Opacity"))
        .press_key("PageDown")
        .press_key("PageDown");
    window.shoot(
        carrier,
        GROUP,
        "Dark override",
        "An opacity override in Dark, Use Default offered",
    )?;
    Ok(())
}

fn canvas(carrier: &mut Carrier, wallpapers: &[PathBuf]) -> Result<()> {
    const GROUP: &str = "Canvas";
    let mut window = Window::open(weather()?, wallpapers.to_vec())?;
    window.click(radio("Light backdrop"));
    window.shoot(
        carrier,
        GROUP,
        "Light backdrop",
        "The icon on the light studio backdrop",
    )?;
    window.click(radio("Dark backdrop"));
    window.shoot(
        carrier,
        GROUP,
        "Dark backdrop",
        "The icon on the dark studio backdrop",
    )?;
    window.click(radio("Wallpaper backdrop"));
    window.shoot(
        carrier,
        GROUP,
        "Wallpaper backdrop",
        "Over a wallpaper, with Next wallpaper",
    )?;
    window.click(button("Next wallpaper"));
    window.shoot(
        carrier,
        GROUP,
        "Next wallpaper",
        "The second wallpaper in the collection",
    )?;

    let matching_backdrop = match capture::Theme::current() {
        capture::Theme::Light => "Light backdrop",
        capture::Theme::Dark => "Dark backdrop",
    };
    window.click(radio(matching_backdrop)).click(radio("50%"));
    window.shoot(
        carrier,
        GROUP,
        "Zoom 50%",
        "The icon at half its 1024-point size",
    )?;
    window.click(radio("100%"));
    window.shoot(
        carrier,
        GROUP,
        "Zoom 100%",
        "The icon at full size, cropped by the canvas",
    )?;
    Ok(())
}

fn sidebar(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Sidebar";
    let mut window = Window::open(weather()?, Vec::new())?;
    window.click(button("Collapse Rain"));
    window.shoot(
        carrier,
        GROUP,
        "Collapsed group",
        "The Rain group folded away",
    )?;

    window.click(button("Expand Rain"));
    let hidden = window.layer_name(1, 1)?;
    window.click(button(&format!("Hide {hidden}")));
    window.shoot(
        carrier,
        GROUP,
        "Hidden layer",
        "A dimmed row with its eye crossed out",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    let (first, second) = (window.layer_name(1, 2)?, window.layer_name(1, 1)?);
    window.click_row(&first, Modifiers::NONE);
    window.click_row(&second, CTRL);
    window.shoot(
        carrier,
        GROUP,
        "Picked layers",
        "Two layers Ctrl-picked for grouping",
    )?;

    drop(window);
    let mut window = Window::open(many_groups()?, Vec::new())?;
    window.shoot(
        carrier,
        GROUP,
        "Many groups",
        "A tall stack of groups and layers",
    )?;
    window
        .app
        .scroll(role(Role::ScrollView).name("Layers"), 2000.0);
    window.shoot(
        carrier,
        GROUP,
        "Many groups, scrolled",
        "The layer tree scrolled to its end",
    )?;
    Ok(())
}

fn menus(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Menus & popovers";
    let mut window = Window::open(weather()?, Vec::new())?;
    window.right_click_row("Weather")?;
    window.shoot(
        carrier,
        GROUP,
        "Icon row menu",
        "Right-click on the icon row",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    window.right_click_row("Rain")?;
    window.shoot(
        carrier,
        GROUP,
        "Group row menu",
        "Right-click on a group row",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    let layer = window.layer_name(0, 1)?;
    window.right_click_row(&layer)?;
    window.shoot(
        carrier,
        GROUP,
        "Layer row menu",
        "Right-click on a layer row",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    let (first, second) = (window.layer_name(1, 2)?, window.layer_name(1, 1)?);
    window.click_row(&first, Modifiers::NONE);
    window.click_row(&second, CTRL);
    window.right_click_row(&second)?;
    window.shoot(
        carrier,
        GROUP,
        "Group layers menu",
        "Right-click on picked layers offers grouping",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    let layer = window.layer_name(0, 1)?;
    window.click_row(&layer, Modifiers::NONE);
    window.click(role(Role::ComboBox).name("Blend Mode"));
    window.shoot(
        carrier,
        GROUP,
        "Blend mode list",
        "The blend mode select, open",
    )?;
    Ok(())
}

fn toolbar_status(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Toolbar status";
    let mut window = Window::open(weather()?, Vec::new())?;
    window.studio.busy.set(window.app.ui().cx(), true);
    window.shoot(
        carrier,
        GROUP,
        "Working",
        "A file dialog or export in flight: the spinner",
    )?;

    window.report(FileEvent::Saved(PathBuf::from(SAVED_BUNDLE)));
    window.shoot(
        carrier,
        GROUP,
        "Saved",
        "Saved to a bundle, the title unmarked",
    )?;

    window.report(FileEvent::Exported {
        directory: PathBuf::from(THEME_FOLDER),
        files: EXPORTED_FILES,
    });
    window.shoot(carrier, GROUP, "Exported", "An icon theme folder written")?;
    Ok(())
}

fn empty_and_error(carrier: &mut Carrier) -> Result<()> {
    const GROUP: &str = "Empty & error states";
    let mut window = Window::open(empty()?, Vec::new())?;
    window.shoot(
        carrier,
        GROUP,
        "No layers",
        "Every group deleted: only the enclosure remains",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    window.report(FileEvent::Failed(IMPORT_FAILURE.to_owned()));
    window.shoot(
        carrier,
        GROUP,
        "Import failed",
        "A file error reported in the title bar",
    )?;

    drop(window);
    let mut window = Window::open(weather()?, Vec::new())?;
    window.click(radio("Wallpaper backdrop"));
    window.shoot(
        carrier,
        GROUP,
        "No wallpapers",
        "Wallpaper backdrop with none found",
    )?;

    Ok(())
}

fn main() -> Result<()> {
    let output = std::env::var_os("CROWN_DESIGN_DIR")
        .map_or_else(|| PathBuf::from("target/design"), PathBuf::from);
    let wallpapers = fixture_wallpapers(&output.join(".fixtures"))?;
    let mut carrier = Carrier::new(
        "Iconsmith",
        "iconsmith: the layered glass icon editor (layer sidebar, canvas, inspector, menus and \
         file status), captured headlessly from the current source.",
    );
    main_window(&mut carrier)?;
    inspector_pages(&mut carrier)?;
    fills(&mut carrier)?;
    appearances(&mut carrier)?;
    canvas(&mut carrier, &wallpapers)?;
    sidebar(&mut carrier)?;
    menus(&mut carrier)?;
    toolbar_status(&mut carrier)?;
    empty_and_error(&mut carrier)?;

    let path = carrier.write(None)?;
    println!("{}", path.display());
    capture::finish()
}

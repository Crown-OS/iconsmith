//! The window, framed like CrownOS Files: the layer sidebar and the toolbar
//! around a content card holding the canvas alone, and the inspector as a
//! column mirroring the sidebar on the right, under the window controls. The
//! frame is frosted glass over the desktop.

#[cfg(test)]
mod fixtures;
mod glass;
mod inspector;
mod layers;
mod parts;
mod stage;
mod toolbar;
mod widgets;

use std::path::PathBuf;

use crownui::ext::KeyboardEvent;
use crownui::kit::{
    INTER_FAMILY, icons, provide_configured_theme, sidebar_brand, sidebar_with_header,
    title_bar_spacer, window_controls,
};
use crownui::prelude::{Cx, Event, Listeners, Styled, View, component, hstack, vstack, zstack};

use crate::app::backdrop::Wallpapers;
use crate::app::{Shortcut, Studio};
use crate::document::Document;
use crate::util::tint::tint;
use glass::{FROSTED, provide_frosted_theme};
use layers::{RowMenu, row_menu_layer};

const INSPECTOR_WIDTH: f32 = 300.0;
/// The kit's sidebar layout inset, which the inspector's title bar mirrors.
const LAYOUT_PADDING: f32 = 6.0;

/// The editor window on `document`, following the desktop theme.
pub fn window(document: Document, path: Option<PathBuf>) -> impl View {
    component(move |cx| {
        provide_configured_theme(cx);
        let studio = Studio::new(cx, document, path, Wallpapers::discover());
        studio.start(cx);
        shell(cx, studio)
    })
}

/// Everything the window draws, over whatever studio it is given.
pub fn shell(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let theme = provide_frosted_theme(cx);
    let menu = RowMenu::new(cx);
    let layout = sidebar_with_header(
        (
            sidebar_brand("Iconsmith", icons::PEN_TOOL),
            layers::panel(cx, studio, menu),
        ),
        (toolbar::toolbar(cx, studio),),
        (stage::stage(cx, studio),),
    )
    .flex_1()
    .min_w(0.0);
    let title_bar = hstack((title_bar_spacer(), window_controls()))
        .shrink(0.0)
        .pt(LAYOUT_PADDING)
        .pr(LAYOUT_PADDING);
    let inspector = vstack((title_bar, inspector::page(cx, studio)))
        .w(INSPECTOR_WIDTH)
        .shrink(0.0)
        .bg(tint(theme, |theme| theme.sidebar.bg));
    zstack((
        hstack((layout, inspector)).w_full().h_full(),
        row_menu_layer(studio, menu),
    ))
    .material(FROSTED)
    .font_family(INTER_FAMILY)
    .w_full()
    .h_full()
    .on_pointer_down(move |cx, event| menu.track_pointer(cx, event.position))
    .on_key_down(move |cx, event| run_shortcut(cx, studio, event))
}

/// Keys a focused text field already used never reach the document.
fn run_shortcut(cx: &mut Cx, studio: Studio, event: &mut Event<KeyboardEvent>) {
    if event.is_default_prevented() {
        return;
    }
    if let Some(shortcut) = Shortcut::of(event.key, event.modifiers) {
        event.prevent_default();
        studio.run(cx, shortcut);
    }
}

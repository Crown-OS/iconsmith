//! One sidebar row, a design tool's compact layer row in CrownUI's sidebar
//! pill: the row's picture, its name, and its visibility and disclosure
//! controls. Ctrl- or Shift-click picks layers to group together.

use crownui::ext::ClickEvent;
use crownui::kit::{
    ButtonKind, ButtonOptions, ButtonVariant, TEXT_SIZE, icon, icon_button, icons, use_theme,
};
use crownui::prelude::{
    AnyView, Color, CursorIcon, Cx, Element, IntoProp, Listeners, Rect, Role, Semantic, Signal,
    Styled, TRANSPARENT, View, bind, canvas, hstack, rgb, show, text, vstack,
};

use super::menu::RowMenu;
use crate::app::Studio;
use crate::app::selection::Selection;
use crate::document::Document;
use crate::util::bridge::derived;
use crate::util::texture::Texture;
use crate::util::tint::tint;

const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = ROW_HEIGHT / 2.0;
const ROW_INSET: f32 = 10.0;
const TRAILING_INSET: f32 = 4.0;
const LAYER_INDENT: f32 = 18.0;
const LEADING: f32 = 22.0;
const LEADING_GAP: f32 = 8.0;
const GLYPH: f32 = 16.0;
const TRAILING_BUTTON: f32 = 24.0;
const TITLE_SIZE: f32 = TEXT_SIZE - 1.0;
const HIDDEN_OPACITY: f32 = 0.45;
const THUMBNAIL_INSET: f32 = 2.0;
const THUMBNAIL_RADIUS: f32 = 6.0;
/// Light even in the dark theme, so a dark glyph stays visible, but dimmer.
const LIGHT_TILE: Color = rgb(0xF4F4F7);
const DARK_TILE: Color = rgb(0xC9C9CF);

fn name_of(document: &Document, target: Selection) -> String {
    match target {
        Selection::Document => Some(&document.name),
        Selection::Group(_) => target.group_in(document).map(|group| &group.name),
        Selection::Layer { .. } => target.layer_in(document).map(|layer| &layer.name),
    }
    .cloned()
    .unwrap_or_default()
}

fn hidden_of(document: &Document, target: Selection) -> bool {
    match target {
        Selection::Document => false,
        Selection::Layer { .. } => target.layer_in(document).is_some_and(|layer| layer.hidden),
        Selection::Group(_) => target.group_in(document).is_some_and(|group| group.hidden),
    }
}

/// The row for `target`; a group's row also folds its layers away through `open`.
pub fn tree_row(
    cx: &mut Cx,
    studio: Studio,
    menu: RowMenu,
    target: Selection,
    open: Option<Signal<bool>>,
) -> impl View + use<> {
    let theme = use_theme(cx);
    let name = derived(cx, move |runtime| {
        studio
            .editor
            .with(runtime, |editor| name_of(editor.document(), target))
    });
    let hidden = derived(cx, move |runtime| {
        studio
            .editor
            .with(runtime, |editor| hidden_of(editor.document(), target))
    });
    let selected = derived(cx, move |runtime| {
        studio
            .editor
            .with(runtime, |editor| editor.is_selected(target))
    });
    let hover = theme.with(cx, |theme| theme.sidebar.hover_bg);
    let title = text(name)
        .text_size(TITLE_SIZE)
        .font_medium()
        .text_color(bind(move |runtime| {
            let chosen = selected.get(runtime);
            theme.with(runtime, |theme| {
                if chosen {
                    theme.sidebar.selected_text
                } else {
                    theme.sidebar.text
                }
            })
        }))
        .truncate()
        .flex_1()
        .min_w(0.0);
    let eye =
        (target != Selection::Document).then(|| visibility_toggle(studio, target, name, hidden));
    let indent = match target {
        Selection::Layer { .. } => LAYER_INDENT,
        _ => 0.0,
    };
    hstack((
        leading(cx, studio, target),
        title,
        eye,
        open.map(|open| disclosure(name, open)),
    ))
    .gap(LEADING_GAP)
    .items_center()
    .w_full()
    .h(ROW_HEIGHT)
    .shrink(0.0)
    .pl(ROW_INSET + indent)
    .pr(TRAILING_INSET)
    .rounded(ROW_RADIUS)
    .bg(bind(move |runtime| {
        if selected.get(runtime) {
            theme.with(runtime, |theme| theme.sidebar.selected_bg)
        } else {
            TRANSPARENT
        }
    }))
    .hover(move |style| style.bg(hover))
    .opacity(dimmed(hidden))
    .cursor(CursorIcon::Pointer)
    .role(Role::ListItem)
    .label(name)
    .focusable(true)
    .on_click(move |cx, event| pick(cx, studio, target, event))
    .on_context_menu(move |cx, event| {
        event.stop_propagation();
        let picked = studio.editor.with(cx, |editor| editor.is_selected(target));
        if !picked {
            studio.select(cx, target);
        }
        menu.open(cx, target);
    })
}

fn pick(cx: &mut Cx, studio: Studio, target: Selection, event: &ClickEvent) {
    if event.modifiers.ctrl_key || event.modifiers.shift_key {
        studio
            .editor
            .update(cx, |editor| editor.toggle_marked(target));
    } else {
        studio.select(cx, target);
    }
}

fn dimmed(hidden: Signal<bool>) -> impl IntoProp<f32> {
    bind(move |runtime| {
        if hidden.get(runtime) {
            HIDDEN_OPACITY
        } else {
            1.0
        }
    })
}

fn leading(cx: &mut Cx, studio: Studio, target: Selection) -> AnyView {
    let glyph = |body: &'static str| {
        vstack(icon(body).size(GLYPH))
            .size(LEADING)
            .items_center()
            .justify_center()
            .shrink(0.0)
            .boxed()
    };
    match target {
        Selection::Document => glyph(icons::SQUIRCLE),
        Selection::Group(_) => glyph(icons::LAYERS),
        Selection::Layer { .. } => thumbnail(cx, studio, target).boxed(),
    }
}

/// The layer's artwork alone, on a light tile so dark glyphs stay visible.
fn thumbnail(cx: &mut Cx, studio: Studio, target: Selection) -> impl View + use<> {
    let theme = use_theme(cx);
    let texture = derived(cx, move |runtime| {
        runtime.with2(studio.editor, studio.previews.layers, |editor, layers| {
            let asset = &target.layer_in(editor.document())?.asset;
            layers.get(asset).copied()
        })
    });
    canvas(move |runtime, size, list| {
        if let Some(Texture { image, .. }) = texture.get(runtime) {
            let side = size.width.min(size.height) - THUMBNAIL_INSET * 2.0;
            list.image(
                image,
                Rect::from_xywh(THUMBNAIL_INSET, THUMBNAIL_INSET, side, side),
            );
        }
    })
    .size(LEADING)
    .bg(tint(theme, |theme| {
        if theme.mode.is_dark() {
            DARK_TILE
        } else {
            LIGHT_TILE
        }
    }))
    .border(1.0)
    .border_color(tint(theme, |theme| theme.surface.hairline))
    .rounded(THUMBNAIL_RADIUS)
    .shrink(0.0)
}

fn ghost(body: &'static str, label: impl IntoProp<String>) -> Element<ButtonKind> {
    icon_button(body, label)
        .variant(ButtonVariant::Ghost)
        .size(TRAILING_BUTTON)
}

fn visibility_toggle(
    studio: Studio,
    target: Selection,
    name: Signal<String>,
    hidden: Signal<bool>,
) -> impl View {
    let eye = move |body: &'static str, verb: &'static str| {
        ghost(
            body,
            bind(move |runtime| name.with(runtime, |name| format!("{verb} {name}"))),
        )
        .on_click(move |cx, event| {
            event.stop_propagation();
            studio
                .editor
                .update(cx, |editor| editor.toggle_hidden(target));
        })
    };
    show(
        bind(move |runtime| hidden.get(runtime)),
        move || eye(icons::EYE_OFF, "Show"),
        move || eye(icons::EYE, "Hide"),
    )
}

fn disclosure(name: Signal<String>, open: Signal<bool>) -> impl View {
    let chevron = move |body: &'static str, verb: &'static str| {
        ghost(
            body,
            bind(move |runtime| name.with(runtime, |name| format!("{verb} {name}"))),
        )
        .on_click(move |cx, event| {
            event.stop_propagation();
            open.update(cx, |open| *open = !*open);
        })
    };
    show(
        bind(move |runtime| open.get(runtime)),
        move || chevron(icons::CHEVRON_DOWN, "Collapse"),
        move || chevron(icons::CHEVRON_RIGHT, "Expand"),
    )
}

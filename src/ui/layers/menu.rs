//! The menu a right-click opens on a sidebar row: the edits that used to sit
//! in the sidebar's foot, acting on whatever the click selected.

use std::borrow::Cow;

use crownui::kit::{MenuRowOptions, context_menu_at, icons, menu_item, menu_separator};
use crownui::prelude::{AnyView, Cx, Listeners, Point, Signal, Styled, View, keyed, vstack};

use crate::app::selection::Selection;
use crate::app::{Shortcut, Studio};

struct Entry {
    action: Shortcut,
    label: &'static str,
    icon: &'static str,
    hint: &'static str,
    starts_section: bool,
}

const GROUP: Entry = Entry {
    action: Shortcut::Group,
    label: "Group Layer",
    icon: icons::GROUP,
    hint: "Ctrl+G",
    starts_section: false,
};
const DUPLICATE: Entry = Entry {
    action: Shortcut::Duplicate,
    label: "Duplicate",
    icon: icons::COPY,
    hint: "Ctrl+D",
    starts_section: true,
};
const MOVE_UP: Entry = Entry {
    action: Shortcut::MoveUp,
    label: "Move Up",
    icon: icons::ARROW_UP,
    hint: "Ctrl+↑",
    starts_section: false,
};
const MOVE_DOWN: Entry = Entry {
    action: Shortcut::MoveDown,
    label: "Move Down",
    icon: icons::ARROW_DOWN,
    hint: "Ctrl+↓",
    starts_section: false,
};
const DELETE: Entry = Entry {
    action: Shortcut::Delete,
    label: "Delete",
    icon: icons::TRASH_2,
    hint: "Del",
    starts_section: true,
};
const IMPORT: Entry = Entry {
    action: Shortcut::Import,
    label: "Add Layers from SVG…",
    icon: icons::IMAGE_PLUS,
    hint: "Ctrl+I",
    starts_section: false,
};

const LAYER_ENTRIES: &[Entry] = &[GROUP, DUPLICATE, MOVE_UP, MOVE_DOWN, DELETE];
const GROUP_ENTRIES: &[Entry] = &[DUPLICATE, MOVE_UP, MOVE_DOWN, DELETE];
const ICON_ENTRIES: &[Entry] = &[IMPORT];

/// Where the menu is open, and for which row.
#[derive(Clone, Copy)]
pub struct RowMenu {
    position: Signal<Option<Point>>,
    pointer: Signal<Point>,
    target: Signal<Selection>,
}

impl RowMenu {
    pub fn new(cx: &mut Cx) -> Self {
        Self {
            position: cx.signal(None),
            pointer: cx.signal(Point::ZERO),
            target: cx.signal(Selection::Document),
        }
    }

    /// Fed from the window root, so the menu opens where the pointer went down.
    pub fn track_pointer(self, cx: &mut Cx, position: Point) {
        self.pointer.set(cx, position);
    }

    pub fn open(self, cx: &mut Cx, target: Selection) {
        let at = self.pointer.get(cx);
        self.target.set(cx, target);
        self.position.set(cx, Some(at));
    }
}

/// The open menu, above everything else in the window.
pub fn row_menu_layer(studio: Studio, menu: RowMenu) -> impl View {
    context_menu_at(menu.position, move || {
        keyed(
            move |runtime| {
                let target = menu.target.get(runtime);
                let picked = studio
                    .editor
                    .with(runtime, |editor| editor.picked_layers().len());
                (target, picked)
            },
            move |_, (target, picked)| vstack(rows(studio, target, picked)).items_stretch(),
        )
        .flex_col()
        .items_stretch()
    })
}

fn entries(target: Selection) -> &'static [Entry] {
    match target {
        Selection::Document => ICON_ENTRIES,
        Selection::Group(_) => GROUP_ENTRIES,
        Selection::Layer { .. } => LAYER_ENTRIES,
    }
}

fn rows(studio: Studio, target: Selection, picked: usize) -> Vec<AnyView> {
    let entries = entries(target);
    let mut rows = Vec::with_capacity(entries.len() + 2);
    for entry in entries {
        if entry.starts_section && !rows.is_empty() {
            rows.push(menu_separator().boxed());
        }
        let action = entry.action;
        rows.push(
            menu_item(label(entry, picked))
                .leading_icon(entry.icon)
                .shortcut_hint(entry.hint)
                .on_click(move |cx, _| studio.run(cx, action))
                .boxed(),
        );
    }
    rows
}

fn label(entry: &Entry, picked: usize) -> Cow<'static, str> {
    match entry.action {
        Shortcut::Group if picked > 1 => Cow::Owned(format!("Group {picked} Layers")),
        _ => Cow::Borrowed(entry.label),
    }
}

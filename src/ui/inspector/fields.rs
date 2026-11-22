//! Kit controls bound both ways to a value of the open document.

use crownui::kit::{
    TextInputOptions, ToggleGroupKind, ToggleItem, text_input, toggle, toggle_group,
};
use crownui::prelude::{Cx, Element, Runtime, Semantic, View};

use crate::app::Studio;
use crate::app::selection::Selection;
use crate::document::{Document, Group, Layer};
use crate::util::bridge::bridge;

const FIELD_WIDTH: f32 = 180.0;

pub fn name_field<R, W>(cx: &mut Cx, read: R, write: W) -> impl View + use<R, W>
where
    R: FnMut(&mut Runtime) -> String + 'static,
    W: FnMut(&mut Runtime, String) + 'static,
{
    text_input(bridge(cx, read, write))
        .width(FIELD_WIDTH)
        .label("Name")
}

pub fn segments<R, W>(
    cx: &mut Cx,
    label: &'static str,
    items: impl IntoIterator<Item = ToggleItem>,
    read: R,
    write: W,
) -> Element<ToggleGroupKind>
where
    R: FnMut(&mut Runtime) -> usize + 'static,
    W: FnMut(&mut Runtime, usize) + 'static,
{
    let selected = bridge(cx, read, write);
    toggle_group(items, selected).label(label)
}

pub fn switch<R, W>(cx: &mut Cx, label: &'static str, read: R, write: W) -> impl View + use<R, W>
where
    R: FnMut(&mut Runtime) -> bool + 'static,
    W: FnMut(&mut Runtime, bool) + 'static,
{
    toggle(bridge(cx, read, write)).label(label)
}

/// Reads from the selected group, or `fallback` when there is none.
pub fn read_group<T>(
    runtime: &mut Runtime,
    studio: Studio,
    fallback: T,
    read: impl FnOnce(&Group) -> T,
) -> T {
    studio.editor.with(runtime, |editor| {
        editor
            .selection
            .group_in(editor.document())
            .map_or(fallback, read)
    })
}

/// Reads from the selected layer, or `fallback` when there is none.
pub fn read_layer<T>(
    runtime: &mut Runtime,
    studio: Studio,
    fallback: T,
    read: impl FnOnce(&Layer) -> T,
) -> T {
    studio.editor.with(runtime, |editor| {
        editor
            .selection
            .layer_in(editor.document())
            .map_or(fallback, read)
    })
}

/// Edits the selected group; consecutive edits of one `field` undo together.
pub fn edit_group(
    runtime: &mut Runtime,
    studio: Studio,
    field: &'static str,
    change: impl FnOnce(&mut Group),
) {
    edit_selected(runtime, studio, field, |document, selection| {
        if let Some(group) = selection.group_mut(document) {
            change(group);
        }
    });
}

/// Edits the selected layer; consecutive edits of one `field` undo together.
pub fn edit_layer(
    runtime: &mut Runtime,
    studio: Studio,
    field: &'static str,
    change: impl FnOnce(&mut Layer),
) {
    edit_selected(runtime, studio, field, |document, selection| {
        if let Some(layer) = selection.layer_mut(document) {
            change(layer);
        }
    });
}

pub fn edit_selected(
    runtime: &mut Runtime,
    studio: Studio,
    field: &'static str,
    change: impl FnOnce(&mut Document, Selection),
) {
    studio
        .editor
        .update(runtime, |editor| editor.edit(field, change));
}

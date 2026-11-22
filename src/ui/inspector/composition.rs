//! Position and scale of the selected group or layer.

use crownui::prelude::{AnyView, Cx, Runtime, View};

use super::super::parts::{edited_slider, percent, section};
use crate::app::Studio;
use crate::app::selection::Selection;
use crate::document::{Document, Position};

const TRAVEL: (f32, f32) = (-512.0, 512.0);
const SCALE_RANGE: (f32, f32) = (0.1, 2.0);

fn position_in(document: &Document, selection: Selection) -> Option<Position> {
    match selection {
        Selection::Layer { .. } => selection.layer_in(document).map(|layer| layer.position),
        _ => selection.group_in(document).map(|group| group.position),
    }
}

fn position_mut(document: &mut Document, selection: Selection) -> Option<&mut Position> {
    match selection {
        Selection::Layer { .. } => selection
            .layer_mut(document)
            .map(|layer| &mut layer.position),
        _ => selection
            .group_mut(document)
            .map(|group| &mut group.position),
    }
}

fn points(value: f32) -> String {
    format!("{value:.0} pt")
}

fn axis(
    cx: &mut Cx,
    studio: Studio,
    name: &'static str,
    range: (f32, f32),
    readout: fn(f32) -> String,
    field: fn(&mut Position) -> &mut f32,
) -> AnyView {
    let read = move |runtime: &mut Runtime| {
        studio.editor.with(runtime, |editor| {
            position_in(editor.document(), editor.selection)
                .map_or(0.0, |mut position| *field(&mut position))
        })
    };
    let write = move |runtime: &mut Runtime, value: f32| {
        studio.editor.update(runtime, |editor| {
            editor.edit(name, |document, selection| {
                if let Some(position) = position_mut(document, selection) {
                    *field(position) = value;
                }
            });
        });
    };
    edited_slider(cx, name, range, readout, read, write)
}

pub fn section_view(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    section(
        "Composition",
        [
            axis(cx, studio, "X", TRAVEL, points, |position| &mut position.x),
            axis(cx, studio, "Y", TRAVEL, points, |position| &mut position.y),
            axis(cx, studio, "Scale", SCALE_RANGE, percent, |position| {
                &mut position.scale
            }),
        ],
    )
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role, text};

    use super::*;
    use crate::ui::fixtures::mount;

    #[test]
    fn sliders_move_and_scale_the_selection() {
        let (mut app, studio) = mount(|cx, studio| {
            studio.select(cx, Selection::Layer { group: 0, layer: 0 });
            section_view(cx, studio)
        });
        assert!(app.exists(text("100%")));
        app.focus(role(Role::Slider).name("X")).press_key("End");
        app.focus(role(Role::Slider).name("Scale"))
            .press_key("Home");
        let position = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0].position
        });
        assert_eq!((position.x, position.scale), (512.0, 0.1));
        assert!(app.exists(text("512 pt")) && app.exists(text("10%")));
    }

    #[test]
    fn a_group_selection_moves_the_group() {
        let (mut app, studio) = mount(|cx, studio| {
            studio.select(cx, Selection::Group(0));
            section_view(cx, studio)
        });
        app.focus(role(Role::Slider).name("Y")).press_key("Home");
        let y = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].position.y
        });
        assert_eq!(y, -512.0);
    }
}

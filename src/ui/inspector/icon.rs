//! The whole icon: its name and base shape.

use crownui::kit::{ToggleItem, icons};
use crownui::prelude::{Cx, Runtime, View};

use super::super::parts::{row, section};
use super::fields::{edit_selected, name_field, segments};
use crate::app::Studio;
use crate::document::{BaseShape, Document};

const SHAPE_ICONS: [&str; 2] = [icons::SQUIRCLE, icons::CIRCLE];

fn read<T>(runtime: &mut Runtime, studio: Studio, read: impl FnOnce(&Document) -> T) -> T {
    studio
        .editor
        .with(runtime, |editor| read(editor.document()))
}

fn position<T: PartialEq>(all: &[T], value: &T) -> usize {
    all.iter()
        .position(|candidate| candidate == value)
        .unwrap_or(0)
}

pub fn section_view(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let name = name_field(
        cx,
        move |runtime| read(runtime, studio, |document| document.name.clone()),
        move |runtime, name| {
            edit_selected(runtime, studio, "name", |document, _| document.name = name)
        },
    );
    let shapes = BaseShape::ALL
        .into_iter()
        .zip(SHAPE_ICONS)
        .map(|(shape, body)| ToggleItem::icon(body, shape.label()));
    let shape = segments(
        cx,
        "Shape",
        shapes,
        move |runtime| {
            read(runtime, studio, |document| {
                position(&BaseShape::ALL, &document.base)
            })
        },
        move |runtime, index| {
            if let Some(shape) = BaseShape::ALL.get(index).copied() {
                edit_selected(runtime, studio, "shape", |document, _| {
                    document.base = shape
                });
            }
        },
    );
    section("Icon", [row("Name", name), row("Shape", shape)])
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role};

    use super::*;
    use crate::ui::fixtures::mount;

    #[test]
    fn typing_renames_the_icon_and_undoes_in_one_step() {
        let (mut app, studio) = mount(section_view);
        app.focus(role(Role::TextField).name("Name"));
        app.press_key("End").type_text("ful");
        let name = |app: &mut crowntest::TestApp| {
            studio
                .editor
                .with(app.ui().cx(), |editor| editor.document().name.clone())
        };
        assert_eq!(name(&mut app), "Untitledful");
        studio.editor.update(app.ui().cx(), |editor| editor.undo());
        assert_eq!(name(&mut app), "Untitled");
        app.settle();
        assert_eq!(
            app.find(role(Role::TextField).name("Name"))
                .value
                .as_deref(),
            Some("Untitled")
        );
    }

    #[test]
    fn the_shape_segments_offer_squircle_and_circle_only() {
        let (mut app, studio) = mount(section_view);
        let offered = role(Role::RadioButton)
            .find_all(app.ui().semantic_tree())
            .len();
        assert_eq!(offered, BaseShape::ALL.len());
        app.click(role(Role::RadioButton).name(BaseShape::Circle.label()));
        let base = studio
            .editor
            .with(app.ui().cx(), |editor| editor.document().base);
        assert_eq!(base, BaseShape::Circle);
    }
}

//! The selected group: name, visibility and opacity.

use crownui::prelude::{Cx, View};

use super::super::parts::{edited_slider, percent, row, section};
use super::fields::{edit_group, name_field, read_group, switch};
use crate::app::Studio;
use crate::document::Unit;

pub fn section_view(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let name = name_field(
        cx,
        move |runtime| read_group(runtime, studio, String::new(), |group| group.name.clone()),
        move |runtime, name| edit_group(runtime, studio, "name", |group| group.name = name),
    );
    let visible = switch(
        cx,
        "Visible",
        move |runtime| read_group(runtime, studio, true, |group| !group.hidden),
        move |runtime, visible| {
            edit_group(runtime, studio, "hidden", |group| group.hidden = !visible)
        },
    );
    let opacity = edited_slider(
        cx,
        "Opacity",
        (0.0, 1.0),
        percent,
        move |runtime| read_group(runtime, studio, 1.0, |group| group.opacity.get()),
        move |runtime, value| {
            edit_group(runtime, studio, "group opacity", |group| {
                group.opacity = Unit::new(value)
            });
        },
    );
    section(
        "Group",
        [row("Name", name), row("Visible", visible), opacity],
    )
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role};

    use super::*;
    use crate::app::selection::Selection;
    use crate::ui::fixtures::mount;

    #[test]
    fn the_controls_edit_the_selected_group() {
        let (mut app, studio) = mount(|cx, studio| {
            studio.select(cx, Selection::Group(0));
            section_view(cx, studio)
        });
        app.click(role(Role::Switch).name("Visible"));
        app.focus(role(Role::Slider).name("Opacity"))
            .press_key("Home");
        app.focus(role(Role::TextField).name("Name"))
            .press_key("End")
            .type_text("!");
        let group = studio
            .editor
            .with(app.ui().cx(), |editor| editor.document().groups[0].clone());
        assert!(group.hidden);
        assert_eq!(group.opacity, Unit::ZERO);
        assert_eq!(group.name, "Glyph!");
    }

    #[test]
    fn hiding_from_the_layer_list_turns_the_switch_off() {
        let (mut app, studio) = mount(|cx, studio| {
            studio.select(cx, Selection::Group(0));
            section_view(cx, studio)
        });
        assert_eq!(
            app.find(role(Role::Switch).name("Visible")).states.checked,
            Some(true)
        );
        studio.editor.update(app.ui().cx(), |editor| {
            editor.toggle_hidden(Selection::Group(0))
        });
        app.settle();
        assert_eq!(
            app.find(role(Role::Switch).name("Visible")).states.checked,
            Some(false)
        );
    }
}

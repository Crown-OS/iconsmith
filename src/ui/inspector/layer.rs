//! The selected layer: name, visibility, opacity in the previewed
//! appearance, and blend mode.

use crownui::kit::select;
use crownui::prelude::{Cx, Semantic, View, vstack};

use super::super::parts::{edited_slider, percent, row, section, stacked_row};
use super::fields::{edit_layer, name_field, read_layer, switch};
use crate::app::Studio;
use crate::document::{BlendMode, Unit};
use crate::util::bridge::bridge;

pub fn section_view(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let name = name_field(
        cx,
        move |runtime| read_layer(runtime, studio, String::new(), |layer| layer.name.clone()),
        move |runtime, name| edit_layer(runtime, studio, "name", |layer| layer.name = name),
    );
    let visible = switch(
        cx,
        "Visible",
        move |runtime| read_layer(runtime, studio, true, |layer| !layer.hidden),
        move |runtime, visible| {
            edit_layer(runtime, studio, "hidden", |layer| layer.hidden = !visible)
        },
    );
    let opacity = edited_slider(
        cx,
        "Opacity",
        (0.0, 1.0),
        percent,
        move |runtime| {
            let appearance = studio.appearance.get(runtime);
            read_layer(runtime, studio, 1.0, |layer| {
                layer.opacity_for(appearance).get()
            })
        },
        move |runtime, value| {
            let appearance = studio.appearance.get(runtime);
            studio.editor.update(runtime, |editor| {
                editor.set_layer_opacity(appearance, Unit::new(value))
            });
        },
    );
    let modes = cx.signal(BlendMode::ALL.map(|mode| mode.label().to_owned()).to_vec());
    let blend = bridge(
        cx,
        move |runtime| {
            read_layer(runtime, studio, None, |layer| {
                BlendMode::ALL.iter().position(|mode| *mode == layer.blend)
            })
        },
        move |runtime, index: Option<usize>| {
            if let Some(mode) = index.and_then(|index| BlendMode::ALL.get(index)).copied() {
                edit_layer(runtime, studio, "blend", |layer| layer.blend = mode);
            }
        },
    );
    section(
        "Layer",
        [
            row("Name", name),
            row("Visible", visible),
            opacity,
            stacked_row(
                cx,
                "Blend Mode",
                vstack(()),
                select(modes, blend).label("Blend Mode"),
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role};

    use super::*;
    use crate::app::selection::Selection;
    use crate::document::Appearance;
    use crate::ui::fixtures::mount;

    fn layer_selected() -> (crowntest::TestApp, Studio) {
        mount(|cx, studio| {
            studio.select(cx, Selection::Layer { group: 0, layer: 0 });
            section_view(cx, studio)
        })
    }

    #[test]
    fn opacity_in_a_dark_preview_becomes_a_dark_override() {
        let (mut app, studio) = layer_selected();
        studio.appearance.set(app.ui().cx(), Appearance::Dark);
        app.settle();
        app.focus(role(Role::Slider).name("Opacity"))
            .press_key("Home");
        let layer = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0].clone()
        });
        assert_eq!(layer.opacity, Unit::FULL);
        assert_eq!(layer.opacity_for(Appearance::Dark), Unit::ZERO);

        studio.appearance.set(app.ui().cx(), Appearance::Default);
        app.settle();
        assert_eq!(
            app.find(role(Role::Slider).name("Opacity"))
                .value
                .as_deref(),
            Some("1")
        );
    }

    #[test]
    fn picking_a_blend_mode_edits_the_layer() {
        let (mut app, studio) = layer_selected();
        let mode = BlendMode::ALL[2];
        app.click(role(Role::ComboBox).name("Blend Mode"));
        app.click(role(Role::ListItem).name(mode.label()));
        let blend = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0].blend
        });
        assert_eq!(blend, mode);
    }

    #[test]
    fn the_visible_switch_hides_the_layer() {
        let (mut app, studio) = layer_selected();
        app.click(role(Role::Switch).name("Visible"));
        assert!(studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0].hidden
        }));
    }
}

//! The material sliders: every effect, for a layer or for the enclosure.

use crownui::prelude::{AnyView, Cx, Runtime, View};

use super::super::parts::{edited_slider, percent, section};
use crate::app::Studio;
use crate::app::selection::Selection;
use crate::document::{Document, EffectKind, Effects, Unit};

fn effects_in(document: &Document, selection: Selection) -> Option<Effects> {
    match selection {
        Selection::Document => Some(document.background.effects),
        _ => selection.layer_in(document).map(|layer| layer.effects),
    }
}

fn effects_mut(document: &mut Document, selection: Selection) -> Option<&mut Effects> {
    match selection {
        Selection::Document => Some(&mut document.background.effects),
        _ => selection
            .layer_mut(document)
            .map(|layer| &mut layer.effects),
    }
}

/// The enclosure has nothing behind it to blur or refract, and its depth
/// reads as a drop shadow.
fn label(kind: EffectKind, enclosure: bool) -> &'static str {
    match (kind, enclosure) {
        (EffectKind::OcclusionDistance, true) => "Drop Shadow",
        _ => kind.label(),
    }
}

fn effect_slider(cx: &mut Cx, studio: Studio, kind: EffectKind, enclosure: bool) -> AnyView {
    let read = move |runtime: &mut Runtime| {
        studio.editor.with(runtime, |editor| {
            effects_in(editor.document(), editor.selection)
                .map_or(0.0, |effects| effects.get(kind).get())
        })
    };
    let write = move |runtime: &mut Runtime, value: f32| {
        studio.editor.update(runtime, |editor| {
            editor.edit(kind.label(), |document, selection| {
                if let Some(effects) = effects_mut(document, selection) {
                    effects.set(kind, Unit::new(value));
                }
            });
        });
    };
    edited_slider(cx, label(kind, enclosure), (0.0, 1.0), percent, read, write)
}

pub fn section_view(cx: &mut Cx, studio: Studio, enclosure: bool) -> impl View + use<> {
    let rows: Vec<_> = EffectKind::ALL
        .into_iter()
        .filter(|kind| !(enclosure && kind.needs_backdrop()))
        .map(|kind| effect_slider(cx, studio, kind, enclosure))
        .collect();
    section(if enclosure { "Enclosure" } else { "Glass" }, rows)
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role};

    use super::*;
    use crate::ui::fixtures::mount;

    #[test]
    fn the_enclosure_hides_backdrop_effects_and_names_its_shadow() {
        let (mut app, studio) = mount(|cx, studio| section_view(cx, studio, true));
        assert!(app.exists(role(Role::Slider).name("Drop Shadow")));
        for kind in EffectKind::ALL
            .into_iter()
            .filter(|kind| kind.needs_backdrop())
        {
            assert!(
                !app.exists(role(Role::Slider).name(kind.label())),
                "{}",
                kind.label()
            );
        }
        app.focus(role(Role::Slider).name("Drop Shadow"))
            .press_key("Home");
        let shadow = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().background.effects.occlusion_distance
        });
        assert_eq!(shadow, Unit::ZERO);
    }

    #[test]
    fn glass_sliders_edit_the_selected_layer() {
        let (mut app, studio) = mount(|cx, studio| {
            studio.select(cx, Selection::Layer { group: 0, layer: 0 });
            section_view(cx, studio, false)
        });
        assert_eq!(app.count(role(Role::Slider)), EffectKind::ALL.len());
        let blur = EffectKind::Blur.label();
        app.focus(role(Role::Slider).name(blur)).press_key("End");
        let value = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].layers[0]
                .effects
                .get(EffectKind::Blur)
        });
        assert_eq!(value, Unit::FULL);
    }
}

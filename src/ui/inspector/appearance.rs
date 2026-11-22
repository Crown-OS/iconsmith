//! Shown while previewing Dark or Mono: edits there become overrides.

use crownui::kit::{ButtonOptions, ButtonSize, ButtonVariant, TEXT_SIZE, button, use_theme};
use crownui::prelude::{Cx, Listeners, Styled, View, bind, hstack, show, spacer, text, vstack};

use super::super::parts::{section, wide};
use crate::app::Studio;
use crate::document::Appearance;
use crate::util::tint::tint;

const NOTE_SIZE: f32 = TEXT_SIZE - 1.0;
const NOTE_GAP: f32 = 12.0;

fn explanation(appearance: Appearance) -> &'static str {
    match appearance {
        Appearance::Dark => "Fill and opacity edits apply to Dark only.",
        _ => "Fill and opacity edits apply to Mono only.",
    }
}

pub fn banner(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let theme = use_theme(cx);
    let note = text(bind(move |runtime| {
        explanation(studio.appearance.get(runtime)).to_owned()
    }))
    .text_size(NOTE_SIZE)
    .text_color(tint(theme, |theme| theme.text.muted))
    .shrink(1.0);
    let overridden = bind(move |runtime| {
        let appearance = studio.appearance.get(runtime);
        studio
            .editor
            .with(runtime, |editor| editor.has_override(appearance))
    });
    let reset = show(
        overridden,
        move || {
            button("Use Default")
                .variant(ButtonVariant::Ghost)
                .control_size(ButtonSize::Small)
                .on_click(move |cx, _| {
                    let appearance = studio.appearance.get(cx);
                    studio
                        .editor
                        .update(cx, |editor| editor.clear_override(appearance));
                })
        },
        || vstack(()).display_none(),
    );
    section(
        "Appearance",
        [wide(
            hstack((note, spacer(), reset))
                .items_center()
                .gap(NOTE_GAP)
                .w_full(),
        )],
    )
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role, text};

    use super::*;
    use crate::app::selection::Selection;
    use crate::document::Unit;
    use crate::ui::fixtures::mount;

    #[test]
    fn use_default_appears_with_an_override_and_clears_it() {
        let (mut app, studio) = mount(|cx, studio| {
            studio.appearance.set(cx, Appearance::Dark);
            studio.select(cx, Selection::Layer { group: 0, layer: 0 });
            banner(cx, studio)
        });
        assert!(app.exists(text("Fill and opacity edits apply to Dark only.")));
        assert!(!app.exists(role(Role::Button).name("Use Default")));

        let cx = app.ui().cx();
        studio.editor.update(cx, |editor| {
            editor.set_layer_opacity(Appearance::Dark, Unit::new(0.4))
        });
        app.settle();
        app.click(role(Role::Button).name("Use Default"));
        assert!(!studio.editor.with(app.ui().cx(), |editor| {
            editor.has_override(Appearance::Dark)
        }));
        assert!(!app.exists(role(Role::Button).name("Use Default")));
    }

    #[test]
    fn the_note_names_the_appearance_being_edited() {
        let (mut app, studio) = mount(banner);
        studio.appearance.set(app.ui().cx(), Appearance::Mono);
        app.settle();
        assert!(app.exists(text("Fill and opacity edits apply to Mono only.")));
    }
}

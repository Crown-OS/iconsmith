//! Whether the enclosure's colour follows the artwork, and how.

use crownui::prelude::{AnyView, Cx, Runtime, Styled, View, keyed, vstack};

use super::super::parts::{edited_slider, percent, row};
use super::fields::switch;
use crate::app::Studio;
use crate::document::{Appearance, Harmony, Unit};

const HUE_SHIFT_RANGE: (f32, f32) = (-60.0, 60.0);

fn harmony(runtime: &mut Runtime, studio: Studio) -> Option<Harmony> {
    studio
        .editor
        .with(runtime, |editor| editor.document().background.harmony)
}

fn tune(
    runtime: &mut Runtime,
    studio: Studio,
    field: &'static str,
    change: impl FnOnce(&mut Harmony),
) {
    studio.editor.update(runtime, |editor| {
        editor.edit(field, |document, _| {
            if let Some(harmony) = document.background.harmony.as_mut() {
                change(harmony);
            }
        });
    });
}

fn signed_degrees(degrees: f32) -> String {
    format!("{degrees:+.0}°")
}

fn tuning(cx: &mut Cx, studio: Studio) -> [AnyView; 2] {
    let contrast = edited_slider(
        cx,
        "Contrast",
        (0.0, 1.0),
        percent,
        move |runtime| harmony(runtime, studio).map_or(0.0, |harmony| harmony.contrast.get()),
        move |runtime, contrast| {
            tune(runtime, studio, "harmony contrast", |harmony| {
                harmony.contrast = Unit::new(contrast);
            });
        },
    );
    let hue_shift = edited_slider(
        cx,
        "Hue Shift",
        HUE_SHIFT_RANGE,
        signed_degrees,
        move |runtime| harmony(runtime, studio).map_or(0.0, |harmony| harmony.hue_shift),
        move |runtime, shift| {
            tune(runtime, studio, "harmony hue", |harmony| {
                harmony.hue_shift = shift;
            });
        },
    );
    [contrast, hue_shift]
}

/// The switch and, while it is on, the sliders that tune the derived colour.
/// Only the default appearance follows the artwork.
pub fn rows(studio: Studio) -> impl View {
    keyed(
        move |runtime| studio.appearance.get(runtime) == Appearance::Default,
        move |cx, default_appearance| {
            if !default_appearance {
                return vstack(()).display_none().boxed();
            }
            let matching = switch(
                cx,
                "Match Artwork",
                move |runtime| harmony(runtime, studio).is_some(),
                move |runtime, on| {
                    studio.editor.update(runtime, |editor| {
                        editor.set_harmony(on.then_some(Harmony::DEFAULT));
                    });
                },
            );
            let sliders = keyed(
                move |runtime| harmony(runtime, studio).is_some(),
                move |cx, on| {
                    if on {
                        vstack(Vec::from(tuning(cx, studio))).w_full().boxed()
                    } else {
                        vstack(()).display_none().boxed()
                    }
                },
            );
            vstack((row("Match Artwork", matching), sliders))
                .w_full()
                .boxed()
        },
    )
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role};

    use super::super::fill::{FillTarget, section_view};
    use super::*;
    use crate::document::{Document, Rgba};
    use crate::import::split;
    use crate::style::stylize;
    use crate::ui::fixtures::mount_document;

    const LIME: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="#ddff4a"/></svg>"##;

    fn lime() -> Document {
        stylize("Lime", split(LIME.as_bytes()).expect("imports")).expect("styles")
    }

    fn enclosure(app: &mut TestApp, studio: Studio) -> Rgba {
        studio.editor.with(app.ui().cx(), |editor| {
            editor.document().background.fill.key_color()
        })
    }

    #[test]
    fn contrast_retunes_the_enclosure_and_the_switch_hides_the_sliders() {
        let (mut app, studio) = mount_document(lime(), |cx, studio| {
            section_view(cx, studio, FillTarget::Background)
        });
        assert!(app.exists(role(Role::Slider).name("Depth")));
        let matched = enclosure(&mut app, studio);
        app.focus(role(Role::Slider).name("Contrast"))
            .press_key("End");
        let deeper = enclosure(&mut app, studio);
        assert!(deeper.to_oklch()[0] < matched.to_oklch()[0]);

        app.click(role(Role::Switch).name("Match Artwork"));
        assert!(!app.exists(role(Role::Slider).name("Contrast")));
        assert_eq!(enclosure(&mut app, studio), deeper);
    }

    #[test]
    fn other_appearances_do_not_offer_matching() {
        let (mut app, studio) = mount_document(lime(), |cx, studio| {
            section_view(cx, studio, FillTarget::Background)
        });
        studio.appearance.set(app.ui().cx(), Appearance::Dark);
        app.settle();
        assert!(!app.exists(role(Role::Switch).name("Match Artwork")));
    }
}

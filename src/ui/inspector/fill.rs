//! Fill editing shared by layers and the enclosure: kind, colour, gradient.

use crownui::kit::{TextInputOptions, ToggleGroupOptions, ToggleItem, text_input};
use crownui::prelude::{
    AnyView, Color, Cx, Listeners, Role, Runtime, Semantic, Styled, View, hstack, keyed, rgba,
    vstack,
};

use super::super::parts::{edited_slider, row, titled_section, wide};
use super::super::widgets::color_picker::color_picker;
use super::fields::segments;
use super::{harmony, shading};
use crate::app::Studio;
use crate::document::{Fill, Rgba, Shading};
use crate::util::bridge::{bridge, derived};

const SWATCH: f32 = 20.0;
const SWATCH_GAP: f32 = 4.0;
const SWATCH_RING: Color = rgba(0x00000028);
const HEX_WIDTH: f32 = 120.0;
pub(super) const ANGLE_RANGE: (f32, f32) = (0.0, 360.0);
const SWATCHES: [Rgba; 12] = [
    Rgba::hex(0xFFFFFF),
    Rgba::hex(0x1C1C1E),
    Rgba::hex(0x475AFA),
    Rgba::hex(0x0A84FF),
    Rgba::hex(0x30B0C7),
    Rgba::hex(0x34C759),
    Rgba::hex(0xFFD60A),
    Rgba::hex(0xFF9F0A),
    Rgba::hex(0xFF453A),
    Rgba::hex(0xFF375F),
    Rgba::hex(0xBF5AF2),
    Rgba::hex(0x8E8E93),
];
/// A new gradient runs from the current colour to a deeper, cooler shade.
const GRADIENT_DEPTH: f32 = -0.16;
const GRADIENT_HUE: f32 = -8.0;
const GRADIENT_ANGLE: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillTarget {
    Layer,
    Background,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Original,
    Solid,
    Gradient,
    Automatic,
}

impl Kind {
    const fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Solid => "Solid",
            Self::Gradient => "Gradient",
            Self::Automatic => "Auto",
        }
    }

    fn of(fill: Option<Fill>) -> Self {
        match fill {
            None => Self::Original,
            Some(Fill::Solid(_)) => Self::Solid,
            Some(Fill::Linear { .. }) => Self::Gradient,
            Some(Fill::Automatic(..)) => Self::Automatic,
        }
    }

    fn convert(self, fill: Option<Fill>) -> Option<Fill> {
        let color = fill.map_or(Rgba::WHITE, Fill::key_color);
        match self {
            Self::Original => None,
            Self::Solid => Some(Fill::Solid(color)),
            Self::Automatic => Some(match fill {
                Some(automatic @ Fill::Automatic(..)) => automatic,
                _ => Fill::Automatic(color, Shading::DEFAULT),
            }),
            Self::Gradient => Some(match fill {
                Some(linear @ Fill::Linear { .. }) => linear,
                _ => Fill::Linear {
                    from: color,
                    to: color.shade(GRADIENT_DEPTH, GRADIENT_HUE),
                    angle: GRADIENT_ANGLE,
                },
            }),
        }
    }
}

const LAYER_KINDS: [Kind; 4] = [Kind::Original, Kind::Solid, Kind::Gradient, Kind::Automatic];
const BACKGROUND_KINDS: [Kind; 3] = [Kind::Solid, Kind::Gradient, Kind::Automatic];

fn kinds(target: FillTarget) -> &'static [Kind] {
    match target {
        FillTarget::Layer => &LAYER_KINDS,
        FillTarget::Background => &BACKGROUND_KINDS,
    }
}

pub(super) fn current(runtime: &mut Runtime, studio: Studio, target: FillTarget) -> Option<Fill> {
    let appearance = studio.appearance.get(runtime);
    studio.editor.with(runtime, |editor| match target {
        FillTarget::Layer => editor.layer_fill(appearance),
        FillTarget::Background => Some(editor.document().background.fill_for(appearance)),
    })
}

pub(super) fn apply(runtime: &mut Runtime, studio: Studio, target: FillTarget, fill: Option<Fill>) {
    let appearance = studio.appearance.get(runtime);
    studio
        .editor
        .update(runtime, |editor| match (target, fill) {
            (FillTarget::Layer, fill) => editor.set_layer_fill(appearance, fill),
            (FillTarget::Background, Some(fill)) => editor.set_background_fill(appearance, fill),
            (FillTarget::Background, None) => {}
        });
}

/// The colour the picker edits: a gradient's second stop when that stop is
/// chosen, the key colour otherwise.
fn edited_color(fill: Fill, stop: usize) -> Rgba {
    match (fill, stop) {
        (Fill::Linear { to, .. }, 1) => to,
        (fill, _) => fill.key_color(),
    }
}

fn recolor(fill: Fill, stop: usize, color: Rgba) -> Fill {
    match (fill, stop) {
        (Fill::Linear { from, angle, .. }, 1) => Fill::Linear {
            from,
            to: color,
            angle,
        },
        (fill, _) => fill.with_key_color(color),
    }
}

fn set_color(runtime: &mut Runtime, studio: Studio, target: FillTarget, color: Rgba) {
    if let Some(fill) = current(runtime, studio, target) {
        let stop = studio.gradient_stop.get(runtime);
        apply(runtime, studio, target, Some(recolor(fill, stop, color)));
    }
}

fn color_of(runtime: &mut Runtime, studio: Studio, target: FillTarget) -> Rgba {
    let stop = studio.gradient_stop.get(runtime);
    current(runtime, studio, target).map_or(Rgba::WHITE, |fill| edited_color(fill, stop))
}

pub fn section_view(cx: &mut Cx, studio: Studio, target: FillTarget) -> impl View + use<> {
    let choices = kinds(target);
    let kind = segments(
        cx,
        "Fill",
        choices.iter().map(|kind| ToggleItem::text(kind.label())),
        move |runtime| {
            let kind = Kind::of(current(runtime, studio, target));
            choices
                .iter()
                .position(|choice| *choice == kind)
                .unwrap_or(0)
        },
        move |runtime, index| {
            if let Some(kind) = choices.get(index) {
                let converted = kind.convert(current(runtime, studio, target));
                studio.gradient_stop.set(runtime, 0);
                apply(runtime, studio, target, converted);
            }
        },
    )
    .stretch();
    let body = keyed(
        move |runtime| Kind::of(current(runtime, studio, target)),
        move |cx, kind| match kind {
            Kind::Original => vstack(()).display_none().boxed(),
            kind => color_body(cx, studio, target, kind).boxed(),
        },
    );
    let title = match target {
        FillTarget::Layer => "Color",
        FillTarget::Background => "Background",
    };
    titled_section(title, (wide(kind), body))
}

pub(super) fn degrees(angle: f32) -> String {
    format!("{angle:.0}°")
}

fn color_body(cx: &mut Cx, studio: Studio, target: FillTarget, kind: Kind) -> impl View + use<> {
    let matching = (kind == Kind::Automatic && target == FillTarget::Background)
        .then(|| harmony::rows(studio).boxed());
    let grade: Vec<AnyView> = match kind {
        Kind::Gradient => gradient_rows(cx, studio, target).into(),
        Kind::Automatic => shading::rows(cx, studio, target).into(),
        Kind::Original | Kind::Solid => Vec::new(),
    };
    let color = bridge(
        cx,
        move |runtime| color_of(runtime, studio, target),
        move |runtime, color| set_color(runtime, studio, target, color),
    );
    let hex = derived(cx, move |runtime| color.get(runtime).to_string());
    let hex_field = text_input(hex)
        .width(HEX_WIDTH)
        .label("Hex")
        .on_submit(move |cx, event| {
            if let Ok(color) = event.value.parse::<Rgba>() {
                set_color(cx, studio, target, color);
            }
        });
    let rows = matching.into_iter().chain(grade).chain([
        wide(color_picker(cx, color)),
        row("Hex", hex_field),
        wide(swatches(studio, target)),
    ]);
    vstack(rows.collect::<Vec<_>>()).w_full()
}

fn gradient_rows(cx: &mut Cx, studio: Studio, target: FillTarget) -> [AnyView; 2] {
    let stop = segments(
        cx,
        "Gradient stop",
        [ToggleItem::text("Start"), ToggleItem::text("End")],
        move |runtime| studio.gradient_stop.get(runtime),
        move |runtime, stop| studio.gradient_stop.set(runtime, stop),
    )
    .stretch();
    let angle = edited_slider(
        cx,
        "Angle",
        ANGLE_RANGE,
        degrees,
        move |runtime| match current(runtime, studio, target) {
            Some(Fill::Linear { angle, .. }) => angle,
            _ => GRADIENT_ANGLE,
        },
        move |runtime, angle| {
            if let Some(Fill::Linear { from, to, .. }) = current(runtime, studio, target) {
                apply(
                    runtime,
                    studio,
                    target,
                    Some(Fill::Linear { from, to, angle }),
                );
            }
        },
    );
    [wide(stop), angle]
}

fn swatches(studio: Studio, target: FillTarget) -> impl View {
    let buttons: Vec<_> = SWATCHES
        .into_iter()
        .map(|color| {
            vstack(())
                .size(SWATCH)
                .rounded(SWATCH / 2.0)
                .bg(Color::from_rgba8(color.r, color.g, color.b, color.a))
                .border(1.0)
                .border_color(SWATCH_RING)
                .role(Role::Button)
                .label(color.to_string())
                .focusable(true)
                .on_click(move |cx, _| set_color(cx, studio, target, color))
        })
        .collect();
    hstack(buttons)
        .gap(SWATCH_GAP)
        .flex_wrap()
        .justify_between()
        .w_full()
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role};

    use super::*;
    use crate::app::selection::Selection;
    use crate::document::Appearance;
    use crate::ui::fixtures::mount;

    fn layer_fill(app: &mut TestApp, studio: Studio) -> Option<Fill> {
        studio.editor.with(app.ui().cx(), |editor| {
            editor.layer_fill(Appearance::Default)
        })
    }

    fn mounted(target: FillTarget) -> (TestApp, Studio) {
        mount(move |cx, studio| {
            studio.select(cx, Selection::Layer { group: 0, layer: 0 });
            section_view(cx, studio, target)
        })
    }

    #[test]
    fn kinds_convert_the_fill_and_reshape_the_section() {
        let (mut app, studio) = mounted(FillTarget::Layer);
        assert!(app.exists(role(Role::Slider).name("Hue")));
        app.click(role(Role::RadioButton).name("Original"));
        assert_eq!(layer_fill(&mut app, studio), None);
        assert!(
            !app.exists(role(Role::Slider).name("Hue")),
            "no colour to pick"
        );

        app.click(role(Role::RadioButton).name("Solid"));
        assert!(matches!(
            layer_fill(&mut app, studio),
            Some(Fill::Solid(Rgba::WHITE))
        ));
        app.click(role(Role::RadioButton).name("Gradient"));
        assert!(app.exists(role(Role::Slider).name("Angle")));
        assert!(matches!(
            layer_fill(&mut app, studio),
            Some(Fill::Linear {
                from: Rgba::WHITE,
                ..
            })
        ));
    }

    #[test]
    fn the_end_stop_recolours_only_the_end() {
        let (mut app, studio) = mounted(FillTarget::Layer);
        app.click(role(Role::RadioButton).name("Gradient"));
        app.click(role(Role::RadioButton).name("End"));
        app.click(role(Role::Button).name(Rgba::hex(0xFF453A).to_string()));
        let Some(Fill::Linear { from, to, .. }) = layer_fill(&mut app, studio) else {
            panic!("still a gradient");
        };
        assert_eq!(to, Rgba::hex(0xFF453A));
        assert_ne!(from, to);
    }

    #[test]
    fn a_submitted_hex_sets_the_colour_and_garbage_is_ignored() {
        let (mut app, studio) = mounted(FillTarget::Background);
        let background = |app: &mut TestApp| {
            studio.editor.with(app.ui().cx(), |editor| {
                editor.document().background.fill.key_color()
            })
        };
        let before = background(&mut app);
        let field = || role(Role::TextField).name("Hex");
        app.focus(field())
            .press_key("Ctrl+A")
            .type_text("nonsense")
            .press_key("Enter");
        assert_eq!(background(&mut app), before);
        app.focus(field())
            .press_key("Ctrl+A")
            .type_text("#34C759")
            .press_key("Enter");
        assert_eq!(background(&mut app), Rgba::hex(0x34C759));
        assert_eq!(
            app.find(field()).value,
            Some(Rgba::hex(0x34C759).to_string())
        );
    }

    #[test]
    fn the_background_cannot_lose_its_fill() {
        let (mut app, _) = mounted(FillTarget::Background);
        assert!(!app.exists(role(Role::RadioButton).name("Original")));
        assert_eq!(app.count(role(Role::RadioButton)), BACKGROUND_KINDS.len());
    }

    #[test]
    fn conversions_keep_the_key_colour() {
        let blue = Some(Fill::Solid(Rgba::hex(0x0A84FF)));
        assert_eq!(
            Kind::Automatic.convert(blue),
            Some(Fill::Automatic(Rgba::hex(0x0A84FF), Shading::DEFAULT))
        );
        let Some(Fill::Linear { from, to, angle }) = Kind::Gradient.convert(blue) else {
            panic!("a gradient");
        };
        assert_eq!((from, angle), (Rgba::hex(0x0A84FF), GRADIENT_ANGLE));
        assert_ne!(to, from);
        assert_eq!(Kind::Original.convert(blue), None);
    }
}

//! The inspector's section and row chrome, as a design tool lays out its
//! properties panel: flat sections under a semibold title, compact rows, and
//! a full-width hairline between one section and the next.

use std::iter::once;

use crownui::kit::{SliderOptions, TEXT_SIZE, divider, slider, use_theme};
use crownui::prelude::{
    AnyView, Cx, Role, Runtime, Semantic, Signal, Styled, View, ViewSeq, bind, component, hstack,
    spacer, text, vstack,
};

use crate::util::bridge::bridge;
use crate::util::tint::tint;

const ROW_PADDING_H: f32 = 16.0;
const ROW_PADDING_V: f32 = 6.0;
const ROW_GAP: f32 = 12.0;
const STACKED_GAP: f32 = 6.0;
const TITLE_SIZE: f32 = TEXT_SIZE - 1.0;
const TITLE_HEIGHT: f32 = 40.0;
const SECTION_PADDING_BOTTOM: f32 = 10.0;
const LABEL_SIZE: f32 = TEXT_SIZE - 1.0;
const READOUT_SIZE: f32 = TEXT_SIZE - 2.0;

/// A titled section of `rows`.
pub fn section(title: &'static str, rows: impl IntoIterator<Item = AnyView>) -> impl View {
    titled_section(title, rows.into_iter().collect::<Vec<_>>())
}

/// A semibold title over `rows` as they are.
pub fn titled_section(title: &'static str, rows: impl ViewSeq + 'static) -> impl View {
    component(move |cx| {
        let theme = use_theme(cx);
        let caption = text(title)
            .role(Role::Heading)
            .text_size(TITLE_SIZE)
            .font_semibold()
            .text_color(tint(theme, |theme| theme.text.primary));
        let header = hstack((caption,))
            .items_center()
            .h(TITLE_HEIGHT)
            .shrink(0.0)
            .px(ROW_PADDING_H);
        vstack((header, vstack(rows).w_full()))
            .w_full()
            .pb(SECTION_PADDING_BOTTOM)
    })
}

/// `views` with a hairline between each pair and nowhere else.
pub fn separated(views: impl IntoIterator<Item = AnyView>) -> Vec<AnyView> {
    views
        .into_iter()
        .enumerate()
        .flat_map(|(index, view)| (index > 0).then(hairline).into_iter().chain(once(view)))
        .collect()
}

/// A hairline across the whole panel.
pub fn hairline() -> AnyView {
    divider().boxed()
}

/// A label on the left, a control on the right.
pub fn row(name: &'static str, control: impl View) -> AnyView {
    component(move |cx| {
        let label = label(cx, name).grow(1.0).shrink(1.0);
        hstack((label, control))
            .items_center()
            .gap(ROW_GAP)
            .w_full()
            .px(ROW_PADDING_H)
            .py(ROW_PADDING_V)
            .label(name)
    })
    .boxed()
}

fn label(cx: &mut Cx, name: &'static str) -> impl Styled + View + use<> {
    let theme = use_theme(cx);
    text(name)
        .text_size(LABEL_SIZE)
        .text_color(tint(theme, |theme| theme.text.muted))
}

/// A row whose content spans the panel, with a row's padding.
pub fn wide(content: impl View) -> AnyView {
    vstack(content)
        .w_full()
        .px(ROW_PADDING_H)
        .py(ROW_PADDING_V)
        .boxed()
}

/// A control too wide to sit beside its label, under it instead, with
/// `trailing` at the end of the label's line.
pub fn stacked_row(
    cx: &mut Cx,
    name: &'static str,
    trailing: impl View,
    control: impl View,
) -> AnyView {
    let label = label(cx, name);
    vstack((
        hstack((label, spacer(), trailing)).items_center().w_full(),
        control,
    ))
    .gap(STACKED_GAP)
    .w_full()
    .px(ROW_PADDING_H)
    .py(ROW_PADDING_V)
    .boxed()
}

/// A slider under its label, its value printed at the trailing edge.
pub fn slider_row(
    cx: &mut Cx,
    name: &'static str,
    (min, max): (f32, f32),
    value: Signal<f32>,
    readout: fn(f32) -> String,
) -> AnyView {
    let theme = use_theme(cx);
    let printed = text(bind(move |runtime| readout(value.get(runtime))))
        .text_size(READOUT_SIZE)
        .text_color(tint(theme, |theme| theme.text.body));
    let control = slider(value).range(min, max).label(name).w_full();
    stacked_row(cx, name, printed, control)
}

/// A slider row bound both ways to a value of the open document.
pub fn edited_slider<R, W>(
    cx: &mut Cx,
    name: &'static str,
    range: (f32, f32),
    readout: fn(f32) -> String,
    read: R,
    write: W,
) -> AnyView
where
    R: FnMut(&mut Runtime) -> f32 + 'static,
    W: FnMut(&mut Runtime, f32) + 'static,
{
    let value = bridge(cx, read, write);
    slider_row(cx, name, range, value, readout)
}

pub fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::fixtures::mount;
    use crowntest::{Role, role, text as label};

    #[test]
    fn percent_rounds_to_whole_numbers() {
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.456), "46%");
        assert_eq!(percent(1.0), "100%");
    }

    #[test]
    fn a_slider_row_names_its_slider_and_prints_its_value() {
        let (mut app, _) = mount(|cx, _| {
            let value = cx.signal(0.5_f32);
            section(
                "Glass",
                [slider_row(cx, "Blur", (0.0, 1.0), value, percent)],
            )
        });
        assert!(app.exists(role(Role::Heading).name("Glass")));
        assert!(app.exists(role(Role::Slider).name("Blur")));
        assert!(app.exists(label("50%")));
        app.focus(role(Role::Slider).name("Blur")).press_key("End");
        assert!(app.exists(label("100%")));
    }

    #[test]
    fn a_row_puts_its_label_before_its_control() {
        let (mut app, _) = mount(|_, _| vstack((row("Name", text("control")),)).w(300.0));
        let name = app.find(role(Role::Text).name("Name")).bounds;
        let control = app.find(label("control")).bounds;
        assert!(name.max_x() <= control.min_x());
    }

    #[test]
    fn hairlines_only_separate_rows() {
        let rows = |count| separated((0..count).map(|_| vstack(()).boxed())).len();
        assert_eq!([rows(0), rows(1), rows(3)], [0, 1, 5]);
    }
}

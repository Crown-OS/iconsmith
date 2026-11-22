//! The title bar over the canvas: file actions on the left, the document
//! title and file status centred, undo/redo and exporting as the one primary
//! action on the right, with the space between them moving the window.

use crownui::kit::{
    ButtonKind, ButtonOptions, ButtonSize, ButtonVariant, button, icon_button, icons, spinner,
    title_bar_spacer, use_theme,
};
use crownui::prelude::{
    Cx, Element, IntoProp, Listeners, Runtime, Semantic, Styled, View, bind, hstack, show, text,
    vstack,
};

use crate::app::editor::Editor;
use crate::app::{Shortcut, Studio};
use crate::util::tint::tint;

const TITLE_SIZE: f32 = 14.0;
const STATUS_SIZE: f32 = 12.0;
const SPINNER: f32 = 14.0;
const TITLE_GAP: f32 = 8.0;
const GROUP_GAP: f32 = 12.0;
const BUTTON_GAP: f32 = 4.0;
const UNAVAILABLE_OPACITY: f32 = 0.4;
const EXPORT: &str = "Export icon theme";

const FILE_ACTIONS: [(&str, &str, Shortcut); 3] = [
    (icons::FOLDER_OPEN, "Open", Shortcut::Open),
    (icons::IMAGE_PLUS, "Add layers from SVG", Shortcut::Import),
    (icons::SAVE, "Save", Shortcut::Save),
];

fn action(body: &'static str, name: &'static str) -> Element<ButtonKind> {
    icon_button(body, name).variant(ButtonVariant::Ghost)
}

fn history_action(
    studio: Studio,
    body: &'static str,
    shortcut: Shortcut,
    possible: fn(&Editor) -> bool,
) -> impl View {
    let name = match shortcut {
        Shortcut::Undo => "Undo",
        _ => "Redo",
    };
    let unavailable = move |runtime: &mut Runtime| !studio.editor.with(runtime, possible);
    action(body, name)
        .disabled(bind(unavailable))
        .opacity(faded(unavailable))
        .on_click(move |cx, _| studio.run(cx, shortcut))
}

fn faded(mut unavailable: impl FnMut(&mut Runtime) -> bool + 'static) -> impl IntoProp<f32> {
    bind(move |runtime| {
        if unavailable(runtime) {
            UNAVAILABLE_OPACITY
        } else {
            1.0
        }
    })
}

fn heading(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let theme = use_theme(cx);
    let title = text(bind(move |runtime| studio.title(runtime)))
        .text_size(TITLE_SIZE)
        .font_semibold()
        .text_color(tint(theme, |theme| theme.text.primary))
        .truncate();
    let busy = show(
        bind(move |runtime| studio.busy.get(runtime)),
        || spinner().size(SPINNER),
        || vstack(()),
    );
    let status = text(bind(move |runtime| {
        studio.status.get(runtime).unwrap_or_default()
    }))
    .text_size(STATUS_SIZE)
    .text_color(tint(theme, |theme| theme.text.muted))
    .truncate()
    .shrink(1.0);
    hstack((title, busy, status))
        .gap(TITLE_GAP)
        .items_center()
        .shrink(1.0)
        .min_w(0.0)
}

pub fn toolbar(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let files: Vec<_> = FILE_ACTIONS
        .into_iter()
        .map(|(body, name, shortcut)| {
            action(body, name).on_click(move |cx, _| studio.run(cx, shortcut))
        })
        .collect();
    let history = hstack((
        history_action(studio, icons::UNDO_2, Shortcut::Undo, Editor::can_undo),
        history_action(studio, icons::REDO_2, Shortcut::Redo, Editor::can_redo),
    ))
    .gap(BUTTON_GAP);
    let export = button("Export")
        .variant(ButtonVariant::Primary)
        .control_size(ButtonSize::Small)
        .leading_icon(icons::DOWNLOAD)
        .label(EXPORT)
        .on_click(move |cx, _| studio.run(cx, Shortcut::Export));
    let leading = hstack((hstack(files).gap(BUTTON_GAP), title_bar_spacer()))
        .gap(GROUP_GAP)
        .items_center()
        .flex_1()
        .min_w(0.0);
    let trailing = hstack((title_bar_spacer(), history, export))
        .gap(GROUP_GAP)
        .items_center()
        .flex_1()
        .min_w(0.0);
    hstack((leading, heading(cx, studio), trailing))
        .gap(GROUP_GAP)
        .items_center()
        .flex_1()
        .min_w(0.0)
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, role, text};

    use super::*;
    use crate::app::files::FileEvent;
    use crate::app::selection::Selection;
    use crate::ui::fixtures::mount;

    #[test]
    fn the_title_follows_the_document_and_its_unsaved_edits() {
        let (mut app, studio) = mount(toolbar);
        assert!(app.exists(text("Untitled.icon")));
        studio.select(app.ui().cx(), Selection::Layer { group: 0, layer: 0 });
        studio.run(app.ui().cx(), Shortcut::Duplicate);
        app.settle();
        assert!(app.exists(text("Untitled.icon •")));
    }

    #[test]
    fn undo_and_redo_are_only_enabled_when_possible() {
        let (mut app, studio) = mount(toolbar);
        let disabled = |app: &mut crowntest::TestApp, name| {
            app.find(role(Role::Button).name(name)).states.disabled
        };
        assert!(disabled(&mut app, "Undo") && disabled(&mut app, "Redo"));
        studio.select(app.ui().cx(), Selection::Group(0));
        studio.run(app.ui().cx(), Shortcut::Duplicate);
        app.settle();
        assert!(!disabled(&mut app, "Undo"));
        app.click(role(Role::Button).name("Undo"));
        assert!(disabled(&mut app, "Undo") && !disabled(&mut app, "Redo"));
        app.click(role(Role::Button).name("Redo"));
        assert_eq!(
            studio
                .editor
                .with(app.ui().cx(), |editor| editor.document().groups.len()),
            2
        );
    }

    #[test]
    fn the_status_and_spinner_follow_file_work() {
        let (mut app, studio) = mount(toolbar);
        assert!(!app.exists(role(Role::ProgressBar)));
        studio.busy.set(app.ui().cx(), true);
        app.settle();
        assert!(app.exists(role(Role::ProgressBar)));
        studio.on_file_event(app.ui().cx(), FileEvent::Failed("cannot write".into()));
        app.settle();
        assert!(!app.exists(role(Role::ProgressBar)));
        assert!(app.exists(text("cannot write")));
    }

    #[test]
    fn every_file_action_is_reachable_by_name() {
        let (mut app, _) = mount(toolbar);
        for name in FILE_ACTIONS
            .map(|(_, name, _)| name)
            .into_iter()
            .chain([EXPORT])
        {
            assert!(app.exists(role(Role::Button).name(name)), "{name}");
        }
    }
}

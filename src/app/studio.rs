use std::path::PathBuf;

use crownui::prelude::{Cx, Runtime, Signal, Store};
use tokio::sync::mpsc::UnboundedSender;

use super::backdrop::{Backdrop, Wallpapers};
use super::editor::Editor;
use super::files::{self, FileCommand, FileEvent};
use super::render::Previews;
use super::selection::Selection;
use super::shortcut::Shortcut;
use super::zoom::Zoom;
use crate::bundle;
use crate::document::{Appearance, Document};
use crate::util::worker::spawn_worker;

/// Everything the window edits and shows, as signals. `Copy`, so any handler
/// can capture it for free.
#[derive(Clone, Copy)]
pub struct Studio {
    pub editor: Signal<Editor>,
    pub appearance: Signal<Appearance>,
    pub backdrop: Signal<Backdrop>,
    pub zoom: Signal<Zoom>,
    /// Which stop of a two-colour gradient the colour picker edits.
    pub gradient_stop: Signal<usize>,
    pub status: Signal<Option<String>>,
    pub busy: Signal<bool>,
    pub wallpapers: Signal<Wallpapers>,
    pub previews: Previews,
    files: Store<Option<UnboundedSender<FileCommand>>>,
    loaded_wallpaper: Store<Option<PathBuf>>,
}

impl Studio {
    pub fn new(
        cx: &mut Cx,
        document: Document,
        path: Option<PathBuf>,
        wallpapers: Wallpapers,
    ) -> Self {
        Self {
            editor: cx.signal(Editor::new(document, path)),
            appearance: cx.signal(Appearance::Default),
            backdrop: cx.signal(Backdrop::default()),
            zoom: cx.signal(Zoom::default()),
            gradient_stop: cx.signal(0),
            status: cx.signal(None),
            busy: cx.signal(false),
            wallpapers: cx.signal(wallpapers),
            previews: Previews::new(cx),
            files: cx.store(None),
            loaded_wallpaper: cx.store(None),
        }
    }

    /// Starts both workers for as long as the calling component lives, and
    /// keeps the preview in step with the document and the backdrop.
    pub fn start(self, cx: &mut Cx) {
        self.previews.start(cx);
        let files = spawn_worker(cx, files::run, move |cx, event| {
            self.on_file_event(cx, event)
        });
        self.files.update(cx, |sender| *sender = Some(files));

        let rendered = cx.memo(move |runtime| {
            let revision = self.editor.with(runtime, Editor::revision);
            (revision, self.appearance.get(runtime))
        });
        cx.effect(move |runtime| {
            let (_, appearance) = rendered.get(runtime);
            let document = self.editor.with_untracked(runtime, Editor::snapshot);
            self.previews.request(runtime, document, appearance);
        });
        cx.effect(move |runtime| {
            if self.backdrop.get(runtime) != Backdrop::Wallpaper {
                return;
            }
            let Some(path) = self.wallpapers.with(runtime, |wallpapers| {
                wallpapers.current().map(ToOwned::to_owned)
            }) else {
                return;
            };
            if self
                .loaded_wallpaper
                .with(runtime, |loaded| loaded.as_ref() != Some(&path))
            {
                self.loaded_wallpaper
                    .update(runtime, |loaded| *loaded = Some(path.clone()));
                self.previews.load_wallpaper(runtime, path);
            }
        });
    }

    pub fn selection(self, runtime: &mut Runtime) -> Selection {
        self.editor.with(runtime, |editor| editor.selection)
    }

    pub fn select(self, runtime: &mut Runtime, selection: Selection) {
        self.editor
            .update(runtime, |editor| editor.select(selection));
    }

    pub fn title(self, runtime: &mut Runtime) -> String {
        self.editor.with(runtime, |editor| {
            let marker = if editor.is_dirty() { " •" } else { "" };
            format!("{}.{}{marker}", editor.document().name, bundle::EXTENSION)
        })
    }

    pub fn next_wallpaper(self, runtime: &mut Runtime) {
        self.wallpapers.update(runtime, |wallpapers| {
            wallpapers.advance();
        });
    }

    pub fn run(self, runtime: &mut Runtime, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Undo => self.editor.update(runtime, Editor::undo),
            Shortcut::Redo => self.editor.update(runtime, Editor::redo),
            Shortcut::Delete => self.editor.update(runtime, Editor::delete_selected),
            Shortcut::Duplicate => self.editor.update(runtime, Editor::duplicate_selected),
            Shortcut::Group => self.editor.update(runtime, Editor::group_picked),
            Shortcut::MoveUp => self
                .editor
                .update(runtime, |editor| editor.move_selected(true)),
            Shortcut::MoveDown => self
                .editor
                .update(runtime, |editor| editor.move_selected(false)),
            Shortcut::Save => self.save(runtime, false),
            Shortcut::SaveAs => self.save(runtime, true),
            Shortcut::Open => self.send(runtime, FileCommand::Open),
            Shortcut::Import => self.send(runtime, FileCommand::Import),
            Shortcut::Export => {
                let document = self.editor.with_untracked(runtime, Editor::snapshot);
                self.send(runtime, FileCommand::Export { document });
            }
        }
    }

    fn save(self, runtime: &mut Runtime, choose_path: bool) {
        let (document, path) = self.editor.with_untracked(runtime, |editor| {
            let path = (!choose_path).then(|| editor.path.clone()).flatten();
            (editor.snapshot(), path)
        });
        self.send(runtime, FileCommand::Save { document, path });
    }

    fn send(self, runtime: &mut Runtime, command: FileCommand) {
        let sent = self.files.with(runtime, |files| {
            files
                .as_ref()
                .is_some_and(|files| files.send(command).is_ok())
        });
        if sent {
            self.busy.set(runtime, true);
        }
    }

    pub fn on_file_event(self, runtime: &mut Runtime, event: FileEvent) {
        self.busy.set(runtime, false);
        let status = match event {
            FileEvent::Opened(opened) => {
                self.editor.update(runtime, |editor| {
                    editor.replace(opened.document, opened.bundle);
                });
                None
            }
            FileEvent::Imported { name, parts } => {
                let mut failure = None;
                self.editor.update(runtime, |editor| {
                    failure = editor.add_parts(&name, parts).err();
                });
                failure
            }
            FileEvent::Saved(path) => {
                let message = format!("Saved {}", path.display());
                self.editor
                    .update(runtime, |editor| editor.mark_saved(path));
                Some(message)
            }
            FileEvent::Exported { directory, files } => {
                Some(format!("Exported {files} files to {}", directory.display()))
            }
            FileEvent::Failed(message) => Some(message),
            FileEvent::Cancelled => return,
        };
        self.status.set(runtime, status);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use crowntest::TestApp;
    use crownui::prelude::{component, vstack};

    use super::*;
    use crate::app::starter::starter_document;

    fn mounted() -> (TestApp, Studio) {
        let held = Rc::new(Cell::new(None));
        let hold = Rc::clone(&held);
        let app = TestApp::new(component(move |cx| {
            let document = starter_document().expect("builds");
            let studio = Studio::new(cx, document, None, Wallpapers::new(Vec::new()));
            studio.start(cx);
            hold.set(Some(studio));
            vstack(())
        }));
        let studio = held.get().expect("mounts");
        (app, studio)
    }

    #[test]
    fn the_title_marks_unsaved_edits() {
        let (mut app, studio) = mounted();
        let cx = app.ui().cx();
        assert_eq!(studio.title(cx), "Untitled.icon");
        studio.select(cx, Selection::Layer { group: 0, layer: 0 });
        studio.run(cx, Shortcut::Duplicate);
        assert_eq!(studio.title(cx), "Untitled.icon •");
        studio.run(cx, Shortcut::Undo);
        studio.run(cx, Shortcut::Redo);
        assert!(studio.editor.with(cx, |editor| editor.can_undo()));
    }

    #[test]
    fn file_commands_mark_the_window_busy_until_answered() {
        let (mut app, studio) = mounted();
        let cx = app.ui().cx();
        studio.run(cx, Shortcut::Export);
        assert!(studio.busy.get(cx));
        studio.on_file_event(cx, FileEvent::Failed("disk full".into()));
        assert!(!studio.busy.get(cx));
        assert_eq!(studio.status.get(cx).as_deref(), Some("disk full"));
    }

    #[test]
    fn a_cancelled_dialog_keeps_the_last_status() {
        let (mut app, studio) = mounted();
        let cx = app.ui().cx();
        studio.on_file_event(cx, FileEvent::Saved("/tmp/a.icon".into()));
        assert_eq!(studio.status.get(cx).as_deref(), Some("Saved /tmp/a.icon"));
        assert!(!studio.editor.with(cx, |editor| editor.is_dirty()));
        studio.on_file_event(cx, FileEvent::Cancelled);
        assert_eq!(studio.status.get(cx).as_deref(), Some("Saved /tmp/a.icon"));
    }

    #[test]
    fn opening_replaces_the_document_and_selection() {
        let (mut app, studio) = mounted();
        let cx = app.ui().cx();
        studio.select(cx, Selection::Group(0));
        let mut document = starter_document().expect("builds");
        document.name = "Other".into();
        let opened = crate::open::Opened {
            document,
            bundle: Some("/tmp/Other.icon".into()),
        };
        studio.on_file_event(cx, FileEvent::Opened(opened));
        assert_eq!(studio.title(cx), "Other.icon");
        assert_eq!(studio.selection(cx), Selection::Document);
    }
}

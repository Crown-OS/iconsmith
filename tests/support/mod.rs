//! What the integration tests and the profile share: a real task executor, so
//! the render and file workers run exactly as they do in the app, and the
//! window mounted over a studio the test can reach.

#![allow(dead_code)]

use std::any::Any;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crownui::kit::{Theme, provide_theme};
use crownui::prelude::{Signal, View, component};
use iconsmith::app::backdrop::Wallpapers;
use iconsmith::app::{Studio, starter_document};
use iconsmith::document::Document;
use iconsmith::ui::shell;
use tokio::runtime::Runtime;
use tokio::task::AbortHandle;
use view::{TaskExecutor, TaskFuture, TaskId, Ui};

pub const WIDTH: f32 = 1320.0;
pub const HEIGHT: f32 = 820.0;
/// How long the workers may stay quiet before a scene counts as settled.
const QUIET: Duration = Duration::from_millis(50);
const PATIENCE: Duration = Duration::from_secs(20);

type Finished = (TaskId, Box<dyn Any + Send>);

struct Executor {
    runtime: Runtime,
    finished: Sender<Finished>,
    running: HashMap<TaskId, AbortHandle>,
}

impl TaskExecutor for Executor {
    fn spawn(&mut self, id: TaskId, future: TaskFuture) {
        let finished = self.finished.clone();
        let handle = self.runtime.spawn(async move {
            _ = finished.send((id, future.await));
        });
        self.running.insert(id, handle.abort_handle());
    }

    fn cancel(&mut self, id: TaskId) {
        if let Some(handle) = self.running.remove(&id) {
            handle.abort();
        }
    }
}

/// The UI end of the executor: finished tasks wait here until handed over.
pub struct Tasks {
    finished: Receiver<Finished>,
}

impl Tasks {
    pub fn install(ui: &mut Ui) -> Self {
        let (finished, receiver) = channel();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("a tokio runtime");
        ui.set_task_executor(Box::new(Executor {
            runtime,
            finished,
            running: HashMap::new(),
        }));
        Self { finished: receiver }
    }

    /// Hands every finished task to the UI; whether there was any.
    pub fn deliver(&self, ui: &mut Ui) -> bool {
        let mut delivered = false;
        while let Ok((id, output)) = self.finished.try_recv() {
            ui.complete_task(id, output);
            delivered = true;
        }
        delivered
    }
}

/// Runs `frame` until it reports a quiet moment (no worker result, nothing
/// animating) that lasts; the time from the call to the last busy frame.
pub fn settle(mut frame: impl FnMut() -> bool) -> Duration {
    let started = Instant::now();
    let mut last_busy = started;
    loop {
        let busy = frame();
        let now = Instant::now();
        if busy {
            last_busy = now;
        } else if now - last_busy > QUIET || now - started > PATIENCE {
            return last_busy - started;
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

pub fn untitled() -> Document {
    starter_document().expect("the starter document builds")
}

/// The whole window over a fresh studio; the studio comes back once mounted.
pub fn window(document: Document, start: bool) -> (impl View, Rc<Cell<Option<Studio>>>) {
    window_at(document, None, start)
}

/// [`window`] over a document already saved at `path`.
pub fn window_at(
    document: Document,
    path: Option<PathBuf>,
    start: bool,
) -> (impl View, Rc<Cell<Option<Studio>>>) {
    let held = Rc::new(Cell::new(None));
    let hold = Rc::clone(&held);
    let root = component(move |cx| {
        let studio = Studio::new(cx, document, path, Wallpapers::new(Vec::new()));
        if start {
            studio.start(cx);
        }
        hold.set(Some(studio));
        shell(cx, studio)
    });
    (root, held)
}

/// A mounted studio and the theme it is drawn in.
pub type Themed = (Studio, Signal<Theme>);

/// The window in a theme the test can switch; studio and theme come back
/// once mounted.
pub fn themed_window(document: Document) -> (impl View, Rc<Cell<Option<Themed>>>) {
    let held = Rc::new(Cell::new(None));
    let hold = Rc::clone(&held);
    let root = component(move |cx| {
        let theme = provide_theme(cx, Theme::light());
        let studio = Studio::new(cx, document, None, Wallpapers::new(Vec::new()));
        studio.start(cx);
        hold.set(Some((studio, theme)));
        shell(cx, studio)
    });
    (root, held)
}

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::document::Document;

use super::selection::Selection;

const DEPTH: usize = 128;
/// Edits of one field of one target closer together than this are a single
/// gesture, so a slider drag undoes in one step.
const GESTURE_WINDOW: Duration = Duration::from_millis(800);

/// What an edit touched, for coalescing consecutive edits into one undo step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gesture {
    pub field: &'static str,
    pub target: Selection,
}

/// Snapshots of whole documents, shared with the editor and render jobs
/// rather than copied.
#[derive(Default)]
pub struct History {
    undo: Vec<Arc<Document>>,
    redo: Vec<Arc<Document>>,
    last: Option<(Gesture, Instant)>,
}

impl History {
    /// Remembers `before` unless it continues the previous gesture.
    pub fn record(&mut self, before: Arc<Document>, gesture: Option<Gesture>) {
        let now = Instant::now();
        let continues = matches!(
            (self.last, gesture),
            (Some((last, at)), Some(current)) if last == current && now - at < GESTURE_WINDOW
        );
        self.last = gesture.map(|gesture| (gesture, now));
        self.redo.clear();
        if continues {
            return;
        }
        if self.undo.len() == DEPTH {
            self.undo.remove(0);
        }
        self.undo.push(before);
    }

    pub fn undo(&mut self, current: &mut Arc<Document>) -> bool {
        self.step(current, true)
    }

    pub fn redo(&mut self, current: &mut Arc<Document>) -> bool {
        self.step(current, false)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn step(&mut self, current: &mut Arc<Document>, backwards: bool) -> bool {
        let (from, to) = if backwards {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(previous) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(current, previous));
        self.last = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{Background, Effects, Fill, Rgba};

    use super::*;

    fn document(name: &str) -> Arc<Document> {
        Arc::new(Document::new(
            name,
            Background::new(Fill::Solid(Rgba::WHITE), Effects::default()),
        ))
    }

    #[test]
    fn a_gesture_undoes_in_one_step() {
        let mut history = History::default();
        let gesture = Some(Gesture {
            field: "opacity",
            target: Selection::Document,
        });
        let mut current = document("a");
        for name in ["b", "c", "d"] {
            history.record(Arc::clone(&current), gesture);
            current = document(name);
        }
        assert!(history.undo(&mut current));
        assert_eq!(current.name, "a");
        assert!(!history.undo(&mut current));
        assert!(history.redo(&mut current));
        assert_eq!(current.name, "d");
    }

    #[test]
    fn distinct_edits_undo_separately() {
        let mut history = History::default();
        let mut current = document("a");
        history.record(Arc::clone(&current), None);
        current = document("b");
        history.record(Arc::clone(&current), None);
        current = document("c");
        history.undo(&mut current);
        assert_eq!(current.name, "b");
    }
}

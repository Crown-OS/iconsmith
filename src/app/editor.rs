use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use crate::document::{Appearance, Document, Fill, Group, Harmony, Layer, Override, Unit};
use crate::import::Part;
use crate::style;

use super::history::{Gesture, History};
use super::selection::Selection;

/// The open document with its undo history, selection and file.
pub struct Editor {
    /// Shared with undo snapshots and render jobs; an edit copies it once.
    document: Arc<Document>,
    history: History,
    pub selection: Selection,
    /// Layers picked alongside the selection, the ones a new group gathers.
    marked: BTreeSet<Selection>,
    /// Bumped on every change, so views and the renderer compare a number
    /// instead of a document.
    revision: u64,
    saved_revision: u64,
    pub path: Option<PathBuf>,
}

impl Editor {
    pub fn new(document: Document, path: Option<PathBuf>) -> Self {
        Self {
            document: Arc::new(document),
            history: History::default(),
            selection: Selection::Document,
            marked: BTreeSet::new(),
            revision: 0,
            saved_revision: 0,
            path,
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The document as it is now, shared rather than copied.
    pub fn snapshot(&self) -> Arc<Document> {
        Arc::clone(&self.document)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    pub fn mark_saved(&mut self, path: PathBuf) {
        self.saved_revision = self.revision;
        self.path = Some(path);
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Replaces the whole document, as opening a file does.
    pub fn replace(&mut self, document: Document, path: Option<PathBuf>) {
        *self = Self {
            revision: self.revision + 1,
            saved_revision: self.revision + 1,
            ..Self::new(document, path)
        };
    }

    /// Applies `change`. Consecutive calls with the same `field` on the same
    /// selection merge into one undo step.
    pub fn edit(&mut self, field: &'static str, change: impl FnOnce(&mut Document, Selection)) {
        let gesture = Gesture {
            field,
            target: self.selection,
        };
        self.change(Some(gesture), |document, selection| {
            change(document, selection);
            selection
        });
    }

    /// Applies a structural change that may move the selection.
    fn change(
        &mut self,
        gesture: Option<Gesture>,
        change: impl FnOnce(&mut Document, Selection) -> Selection,
    ) {
        let before = Arc::clone(&self.document);
        let document = Arc::make_mut(&mut self.document);
        let selection = change(document, self.selection);
        document.match_artwork();
        if self.document == before {
            self.document = before;
            return;
        }
        if gesture.is_none() {
            self.marked.clear();
        }
        self.history.record(before, gesture);
        self.selection = selection.clamped(&self.document);
        self.revision += 1;
    }

    pub fn undo(&mut self) {
        if self.history.undo(&mut self.document) {
            self.settle();
        }
    }

    pub fn redo(&mut self) {
        if self.history.redo(&mut self.document) {
            self.settle();
        }
    }

    fn settle(&mut self) {
        self.marked.clear();
        self.selection = self.selection.clamped(&self.document);
        self.revision += 1;
    }

    pub fn select(&mut self, selection: Selection) {
        self.marked.clear();
        self.selection = selection.clamped(&self.document);
    }

    /// Adds `target` to the picked layers, or takes it out again; the
    /// selection moves to it so the inspector follows the last pick.
    pub fn toggle_marked(&mut self, target: Selection) {
        if target.layer_in(&self.document).is_none() {
            return self.select(target);
        }
        if self.selection.layer_in(&self.document).is_some() {
            self.marked.insert(self.selection);
        }
        if self.marked.remove(&target) {
            self.selection = self.marked.last().copied().unwrap_or(target);
        } else {
            self.marked.insert(target);
            self.selection = target;
        }
    }

    /// Whether `target` is the selection or one of the picked layers.
    pub fn is_selected(&self, target: Selection) -> bool {
        self.selection == target || self.marked.contains(&target)
    }

    /// The picked layers, or the selected layer alone, bottom of the stack first.
    pub fn picked_layers(&self) -> BTreeSet<Selection> {
        let mut picked = self.marked.clone();
        picked.extend(
            self.selection
                .layer_in(&self.document)
                .map(|_| self.selection),
        );
        picked
    }

    /// Moves the picked layers into a new group, placed above the highest
    /// group they came from, and selects it. Groups left empty go away.
    pub fn group_picked(&mut self) {
        let picked = self.picked_layers();
        let Some(Selection::Layer { group: top, .. }) = picked.last().copied() else {
            return;
        };
        self.change(None, |document, _| {
            let mut gathered: Vec<Layer> = picked
                .iter()
                .rev()
                .filter_map(|&target| match target {
                    Selection::Layer { group, layer } => {
                        Some(document.groups[group].layers.remove(layer))
                    }
                    _ => None,
                })
                .collect();
            gathered.reverse();
            let emptied = document.groups[..=top]
                .iter()
                .filter(|group| group.layers.is_empty())
                .count();
            let name = format!("Group {}", document.groups.len() + 1);
            document.groups.insert(top + 1, Group::new(name, gathered));
            document.groups.retain(|group| !group.layers.is_empty());
            Selection::Group(top + 1 - emptied)
        });
    }

    /// Adds imported parts as a new group on top and selects its first layer.
    pub fn add_parts(&mut self, name: &str, parts: Vec<Part>) -> Result<(), String> {
        let mut result = Ok(());
        self.change(None, |document, selection| {
            match style::add_parts(document, name, parts) {
                Ok(()) => Selection::Layer {
                    group: document.groups.len() - 1,
                    layer: 0,
                },
                Err(error) => {
                    result = Err(error.to_string());
                    selection
                }
            }
        });
        result
    }

    pub fn delete_selected(&mut self) {
        self.change(None, |document, selection| {
            match selection {
                Selection::Document => {}
                Selection::Group(group) => {
                    document.groups.remove(group);
                }
                Selection::Layer { group, layer } => {
                    let layers = &mut document.groups[group].layers;
                    layers.remove(layer);
                    if layers.is_empty() {
                        document.groups.remove(group);
                    }
                }
            }
            document.prune_assets();
            selection
        });
    }

    pub fn duplicate_selected(&mut self) {
        self.change(None, |document, selection| match selection {
            Selection::Document => selection,
            Selection::Group(group) => {
                let mut copy = document.groups[group].clone();
                copy.name.push_str(" copy");
                document.groups.insert(group + 1, copy);
                Selection::Group(group + 1)
            }
            Selection::Layer { group, layer } => {
                let layers = &mut document.groups[group].layers;
                let mut copy = layers[layer].clone();
                copy.name.push_str(" copy");
                layers.insert(layer + 1, copy);
                Selection::Layer {
                    group,
                    layer: layer + 1,
                }
            }
        });
    }

    /// Moves the selection one step up (`true`, towards the top of the
    /// stack) or down, within its group.
    pub fn move_selected(&mut self, up: bool) {
        let step = |index: usize, count: usize| {
            if up {
                (index + 1 < count).then_some(index + 1)
            } else {
                index.checked_sub(1)
            }
        };
        self.change(None, |document, selection| match selection {
            Selection::Document => selection,
            Selection::Group(group) => match step(group, document.groups.len()) {
                Some(to) => {
                    document.groups.swap(group, to);
                    Selection::Group(to)
                }
                None => selection,
            },
            Selection::Layer { group, layer } => {
                let layers = &mut document.groups[group].layers;
                match step(layer, layers.len()) {
                    Some(to) => {
                        layers.swap(layer, to);
                        Selection::Layer { group, layer: to }
                    }
                    None => selection,
                }
            }
        });
    }

    pub fn toggle_hidden(&mut self, target: Selection) {
        self.change(None, |document, selection| {
            if let Some(layer) = target.layer_mut(document) {
                layer.hidden = !layer.hidden;
            } else if let Some(group) = target.group_mut(document) {
                group.hidden = !group.hidden;
            }
            selection
        });
    }

    /// The fill the selected layer shows in `appearance`.
    pub fn layer_fill(&self, appearance: Appearance) -> Option<Fill> {
        self.selection
            .layer_in(&self.document)
            .and_then(|layer| layer.fill_for(appearance))
    }

    /// Sets the selected layer's fill for `appearance`: the default value in
    /// the default appearance, an override in the others.
    pub fn set_layer_fill(&mut self, appearance: Appearance, fill: Option<Fill>) {
        self.edit("fill", |document, selection| {
            if let Some(layer) = selection.layer_mut(document) {
                match layer.variants.get_mut(appearance) {
                    Some(variant) => variant.fill = fill,
                    None => layer.fill = fill,
                }
            }
        });
    }

    pub fn set_layer_opacity(&mut self, appearance: Appearance, opacity: Unit) {
        self.edit("opacity", |document, selection| {
            if let Some(layer) = selection.layer_mut(document) {
                match layer.variants.get_mut(appearance) {
                    Some(variant) => variant.opacity = Some(opacity),
                    None => layer.opacity = opacity,
                }
            }
        });
    }

    /// Sets the enclosure's fill for `appearance`. Picking a key colour by
    /// hand stops the enclosure following the artwork.
    pub fn set_background_fill(&mut self, appearance: Appearance, fill: Fill) {
        self.edit("background fill", |document, _| {
            let background = &mut document.background;
            match background.variants.get_mut(appearance) {
                Some(variant) => variant.fill = Some(fill),
                None => {
                    if fill.key_color() != background.fill.key_color() {
                        background.harmony = None;
                    }
                    background.fill = fill;
                }
            }
        });
    }

    /// Makes the enclosure follow the artwork with `harmony`, or stop following it.
    pub fn set_harmony(&mut self, harmony: Option<Harmony>) {
        self.edit("harmony", |document, _| {
            document.background.harmony = harmony
        });
    }

    /// Whether the selection carries an override for `appearance`.
    pub fn has_override(&self, appearance: Appearance) -> bool {
        let variants = match self.selection {
            Selection::Document => Some(&self.document.background.variants),
            _ => self
                .selection
                .layer_in(&self.document)
                .map(|layer: &Layer| &layer.variants),
        };
        variants
            .and_then(|variants| variants.get(appearance))
            .is_some_and(|variant| !variant.is_empty())
    }

    pub fn clear_override(&mut self, appearance: Appearance) {
        self.edit("override", |document, selection| {
            let variant = match selection {
                Selection::Document => document.background.variants.get_mut(appearance),
                _ => selection
                    .layer_mut(document)
                    .and_then(|layer| layer.variants.get_mut(appearance)),
            };
            if let Some(variant) = variant {
                *variant = Override::default();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{Rgba, Shading};
    use crate::import::split;
    use crate::style::stylize;

    use super::*;

    const BOLT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M13 2 3 14h9l-1 8 10-12h-9l1-8z"/></svg>"#;

    fn editor() -> Editor {
        let parts = split(BOLT.as_bytes()).expect("imports");
        Editor::new(stylize("Bolt", parts).expect("styles"), None)
    }

    const LIME: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="#ddff4a"/></svg>"##;

    fn enclosure(editor: &Editor) -> Rgba {
        editor.document().background.fill.key_color()
    }

    #[test]
    fn importing_coloured_artwork_recolours_a_matching_enclosure() {
        let mut editor = editor();
        let before = enclosure(&editor);
        let lime = split(LIME.as_bytes()).expect("imports");
        editor.add_parts("Lime", lime).expect("adds");
        let after = enclosure(&editor);
        assert_ne!(after, before);
        let green = after.to_oklch()[2];
        assert!((120.0..160.0).contains(&green), "{after}");
    }

    #[test]
    fn dark_artwork_added_to_the_starter_gets_a_paler_enclosure() {
        let navy_shapes = [
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path fill="#1e2a78" d="M15 85 50 10l35 75-35-18z"/></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#1e2a78" stroke-width="1.5"><path d="M4 12h16M12 4v16"/></svg>"##,
        ];
        let navy = Rgba::hex(0x1E2A78).to_oklch()[0];
        for svg in navy_shapes {
            let mut editor = Editor::new(crate::app::starter_document().expect("builds"), None);
            editor
                .add_parts("Navy", split(svg.as_bytes()).expect("imports"))
                .expect("adds");
            let lightness = enclosure(&editor).to_oklch()[0];
            assert!(lightness > navy + 0.15, "{svg}: {}", enclosure(&editor));
        }
    }

    #[test]
    fn a_hand_picked_colour_stops_matching_until_it_is_turned_back_on() {
        let mut editor = editor();
        let picked = Fill::Automatic(Rgba::hex(0x30B0C7), Shading::DEFAULT);
        editor.set_background_fill(Appearance::Default, picked);
        assert_eq!(editor.document().background.harmony, None);
        let lime = split(LIME.as_bytes()).expect("imports");
        editor.add_parts("Lime", lime).expect("adds");
        assert_eq!(enclosure(&editor), Rgba::hex(0x30B0C7));

        editor.set_harmony(Some(Harmony::DEFAULT));
        assert_ne!(enclosure(&editor), Rgba::hex(0x30B0C7));
        editor.undo();
        assert_eq!(enclosure(&editor), Rgba::hex(0x30B0C7));
    }

    #[test]
    fn reshading_keeps_the_enclosure_matching() {
        let mut editor = editor();
        let Fill::Automatic(color, _) = editor.document().background.fill else {
            panic!("an automatic enclosure");
        };
        let flat = Shading {
            depth: Unit::ZERO,
            ..Shading::DEFAULT
        };
        editor.set_background_fill(Appearance::Default, Fill::Automatic(color, flat));
        assert!(editor.document().background.harmony.is_some());
    }

    #[test]
    fn edits_mark_dirty_and_undo_restores() {
        let mut editor = editor();
        editor.select(Selection::Layer { group: 0, layer: 0 });
        editor.set_layer_opacity(Appearance::Default, Unit::new(0.3));
        assert!(editor.is_dirty());
        editor.undo();
        assert_eq!(editor.document().groups[0].layers[0].opacity, Unit::FULL);
    }

    #[test]
    fn appearance_edits_become_overrides() {
        let mut editor = editor();
        editor.select(Selection::Layer { group: 0, layer: 0 });
        editor.set_layer_opacity(Appearance::Dark, Unit::new(0.5));
        let layer = &editor.document().groups[0].layers[0];
        assert_eq!(layer.opacity, Unit::FULL);
        assert_eq!(layer.opacity_for(Appearance::Dark), Unit::new(0.5));
        assert!(editor.has_override(Appearance::Dark));
        editor.clear_override(Appearance::Dark);
        assert!(!editor.has_override(Appearance::Dark));
    }

    #[test]
    fn deleting_the_last_layer_removes_its_group_and_asset() {
        let mut editor = editor();
        editor.select(Selection::Layer { group: 0, layer: 0 });
        editor.delete_selected();
        assert!(editor.document().groups.is_empty());
        assert!(editor.document().assets.is_empty());
        assert_eq!(editor.selection, Selection::Document);
    }

    #[test]
    fn duplicate_and_move_keep_the_copy_selected() {
        let mut editor = editor();
        editor.select(Selection::Layer { group: 0, layer: 0 });
        editor.duplicate_selected();
        assert_eq!(editor.selection, Selection::Layer { group: 0, layer: 1 });
        editor.move_selected(false);
        assert_eq!(editor.selection, Selection::Layer { group: 0, layer: 0 });
        assert!(editor.document().groups[0].layers[0].name.ends_with("copy"));
    }

    fn layer(group: usize, layer: usize) -> Selection {
        Selection::Layer { group, layer }
    }

    #[test]
    fn picked_layers_gather_into_a_new_group_on_top_of_theirs() {
        let mut editor = editor();
        editor.select(layer(0, 0));
        editor.duplicate_selected();
        editor.duplicate_selected();
        editor.select(layer(0, 0));
        editor.toggle_marked(layer(0, 2));
        assert!(editor.is_selected(layer(0, 0)) && editor.is_selected(layer(0, 2)));
        assert!(!editor.is_selected(layer(0, 1)));
        editor.group_picked();
        let groups = &editor.document().groups;
        assert_eq!(groups.len(), 2);
        assert_eq!((groups[0].layers.len(), groups[1].layers.len()), (1, 2));
        assert_eq!(editor.selection, Selection::Group(1));
        assert!(!editor.is_selected(layer(1, 0)), "the picks are spent");
    }

    #[test]
    fn grouping_every_layer_of_a_group_replaces_it() {
        let mut editor = editor();
        editor.select(Selection::Group(0));
        editor.duplicate_selected();
        let names: Vec<_> = editor.document().groups[0]
            .layers
            .iter()
            .map(|layer| layer.name.clone())
            .collect();
        editor.select(layer(0, 0));
        for index in 1..names.len() {
            editor.toggle_marked(layer(0, index));
        }
        editor.group_picked();
        let groups = &editor.document().groups;
        assert_eq!(groups.len(), 2, "the emptied group is gone");
        assert_eq!(
            editor.selection,
            Selection::Group(0),
            "in the emptied group's place"
        );
        assert_eq!(groups[0].layers.len(), names.len());
        assert!(groups[0].name.starts_with("Group"));
        editor.undo();
        assert_eq!(editor.document().groups[0].layers.len(), names.len());
    }

    #[test]
    fn toggling_a_pick_off_hands_the_selection_back() {
        let mut editor = editor();
        editor.select(layer(0, 0));
        editor.duplicate_selected();
        editor.select(layer(0, 0));
        editor.toggle_marked(layer(0, 1));
        editor.toggle_marked(layer(0, 1));
        assert_eq!(editor.selection, layer(0, 0));
        assert!(!editor.is_selected(layer(0, 1)));
        assert_eq!(editor.picked_layers().len(), 1);
    }
}

use crownui::ext::{Key, Modifiers, NamedKey};

/// Keyboard commands the whole window answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Undo,
    Redo,
    Save,
    SaveAs,
    Open,
    Import,
    Export,
    Delete,
    Duplicate,
    Group,
    MoveUp,
    MoveDown,
}

impl Shortcut {
    pub fn of(key: Key, modifiers: Modifiers) -> Option<Self> {
        if modifiers.alt_key || modifiers.meta_key {
            return None;
        }
        match (key, modifiers.ctrl_key, modifiers.shift_key) {
            (Key::Named(NamedKey::Delete), false, false) => Some(Self::Delete),
            (Key::Named(NamedKey::ArrowUp), true, false) => Some(Self::MoveUp),
            (Key::Named(NamedKey::ArrowDown), true, false) => Some(Self::MoveDown),
            (Key::Character(character), true, shift) => {
                match (character.to_ascii_lowercase(), shift) {
                    ('z', false) => Some(Self::Undo),
                    ('z', true) | ('y', false) => Some(Self::Redo),
                    ('s', false) => Some(Self::Save),
                    ('s', true) => Some(Self::SaveAs),
                    ('o', false) => Some(Self::Open),
                    ('i', false) => Some(Self::Import),
                    ('e', false) => Some(Self::Export),
                    ('d', false) => Some(Self::Duplicate),
                    ('g', false) => Some(Self::Group),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, ctrl_key: bool, shift_key: bool) -> Option<Shortcut> {
        let modifiers = Modifiers {
            ctrl_key,
            shift_key,
            ..Modifiers::NONE
        };
        Shortcut::of(key, modifiers)
    }

    #[test]
    fn control_letters_map_case_insensitively() {
        assert_eq!(
            press(Key::Character('z'), true, false),
            Some(Shortcut::Undo)
        );
        assert_eq!(press(Key::Character('Z'), true, true), Some(Shortcut::Redo));
        assert_eq!(
            press(Key::Character('y'), true, false),
            Some(Shortcut::Redo)
        );
        assert_eq!(
            press(Key::Character('S'), true, true),
            Some(Shortcut::SaveAs)
        );
        assert_eq!(
            press(Key::Character('d'), true, false),
            Some(Shortcut::Duplicate)
        );
        assert_eq!(
            press(Key::Character('G'), true, false),
            Some(Shortcut::Group)
        );
    }

    #[test]
    fn control_arrows_reorder() {
        assert_eq!(
            press(Key::Named(NamedKey::ArrowUp), true, false),
            Some(Shortcut::MoveUp)
        );
        assert_eq!(
            press(Key::Named(NamedKey::ArrowDown), true, false),
            Some(Shortcut::MoveDown)
        );
        assert_eq!(press(Key::Named(NamedKey::ArrowUp), false, false), None);
    }

    #[test]
    fn plain_letters_and_unbound_keys_do_nothing() {
        assert_eq!(press(Key::Character('z'), false, false), None);
        assert_eq!(press(Key::Character('q'), true, false), None);
        assert_eq!(press(Key::Named(NamedKey::Delete), true, false), None);
        assert_eq!(
            press(Key::Named(NamedKey::Delete), false, false),
            Some(Shortcut::Delete)
        );
    }

    #[test]
    fn alt_and_super_chords_are_left_to_the_desktop() {
        let modifiers = Modifiers {
            ctrl_key: true,
            alt_key: true,
            ..Modifiers::NONE
        };
        assert_eq!(Shortcut::of(Key::Character('z'), modifiers), None);
    }
}

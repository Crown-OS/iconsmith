use crate::document::{Document, Group, Layer};

/// What the inspector is editing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Selection {
    #[default]
    Document,
    Group(usize),
    Layer {
        group: usize,
        layer: usize,
    },
}

impl Selection {
    /// The closest selection that still exists in `document`.
    pub fn clamped(self, document: &Document) -> Self {
        match self {
            Self::Document => Self::Document,
            Self::Group(group) => match document.groups.len() {
                0 => Self::Document,
                count => Self::Group(group.min(count - 1)),
            },
            Self::Layer { group, layer } => match document.groups.get(group) {
                Some(found) if layer < found.layers.len() => self,
                Some(found) if !found.layers.is_empty() => Self::Layer {
                    group,
                    layer: found.layers.len() - 1,
                },
                Some(_) => Self::Group(group),
                None => Self::Group(group).clamped(document),
            },
        }
    }

    pub fn group(self) -> Option<usize> {
        match self {
            Self::Document => None,
            Self::Group(group) | Self::Layer { group, .. } => Some(group),
        }
    }

    pub fn group_in(self, document: &Document) -> Option<&Group> {
        document.groups.get(self.group()?)
    }

    pub fn group_mut(self, document: &mut Document) -> Option<&mut Group> {
        document.groups.get_mut(self.group()?)
    }

    pub fn layer_in(self, document: &Document) -> Option<&Layer> {
        let Self::Layer { group, layer } = self else {
            return None;
        };
        document.groups.get(group)?.layers.get(layer)
    }

    pub fn layer_mut(self, document: &mut Document) -> Option<&mut Layer> {
        let Self::Layer { group, layer } = self else {
            return None;
        };
        document.groups.get_mut(group)?.layers.get_mut(layer)
    }
}

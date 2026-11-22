//! Editor state, kept apart from the views that draw it.

pub mod backdrop;
pub mod editor;
pub mod files;
pub mod history;
pub mod render;
pub mod selection;
mod shortcut;
mod starter;
mod studio;
mod zoom;

use std::path::PathBuf;

use crownui::kit::{INTER_FAMILY, inter_font};
use crownui::prelude::{CornerShape, TRANSPARENT};
use crownui::{AppConfig, RunError};

use crate::document::Document;
pub use shortcut::Shortcut;
pub use starter::{StarterError, UNTITLED, starter_document};
pub use studio::Studio;
pub use zoom::Zoom;

const INITIAL_SIZE: (u32, u32) = (1320, 820);
const MIN_SIZE: (u32, u32) = (980, 620);

/// The editor window's frame: size, glass-friendly clear colour, corners and font.
pub fn app_config() -> AppConfig {
    AppConfig::new("Iconsmith")
        .app_id("iconsmith")
        .size(INITIAL_SIZE.0, INITIAL_SIZE.1)
        .min_size(MIN_SIZE.0, MIN_SIZE.1)
        .clear_color(TRANSPARENT)
        .corner_shape(CornerShape::Squircle)
        .font(inter_font().to_vec(), Some(INTER_FAMILY))
}

/// Opens the editor window on `document`, saved back to `path` if given.
pub fn run(document: Document, path: Option<PathBuf>) -> Result<(), RunError> {
    crownui::run(crate::ui::window(document, path), app_config())
}

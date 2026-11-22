//! Iconsmith's icon pipeline: a layered `.icon` document goes in and a
//! flat SVG with its effects baked into SVG filters comes out. Any resvg or
//! librsvg consumer can draw the result. [`app`] and [`ui`] are the editor
//! built on top of it.

pub mod app;
pub mod bundle;
pub mod compose;
pub mod document;
pub mod import;
pub mod open;
pub mod render;
pub mod style;
pub mod ui;
pub mod util;

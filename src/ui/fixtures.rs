//! Mounts one component over a studio for its tests, without workers.

use std::cell::Cell;
use std::rc::Rc;

use crowntest::TestApp;
use crownui::prelude::{Cx, View, component};

use crate::app::backdrop::Wallpapers;
use crate::app::{Studio, starter_document};
use crate::document::Document;

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 820.0;
/// Long enough apart that two right-clicks never read as a double-click.
const DOUBLE_CLICK_GAP_MS: u64 = 1000;

pub fn mount<V: View>(build: impl FnOnce(&mut Cx, Studio) -> V + 'static) -> (TestApp, Studio) {
    mount_document(starter_document().expect("the starter builds"), build)
}

pub fn mount_document<V: View>(
    document: Document,
    build: impl FnOnce(&mut Cx, Studio) -> V + 'static,
) -> (TestApp, Studio) {
    let held = Rc::new(Cell::new(None));
    let hold = Rc::clone(&held);
    let mut app = TestApp::with_size(
        component(move |cx| {
            let studio = Studio::new(cx, document, None, Wallpapers::new(Vec::new()));
            hold.set(Some(studio));
            build(cx, studio)
        }),
        WIDTH,
        HEIGHT,
    );
    app.settle();
    let studio = held.get().expect("the component mounts");
    (app, studio)
}

/// A secondary-button click in the middle of the matching node, as a mouse
/// opens a context menu.
pub fn right_click(app: &mut TestApp, query: crowntest::Query) {
    let bounds = app.find(query).bounds;
    let centre = crownui::prelude::Point::new(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    );
    app.advance_ms(DOUBLE_CLICK_GAP_MS);
    let press = input::PointerEvent {
        button: Some(input::PointerButton::Secondary),
        timestamp: app.inline().now(),
        ..input::PointerEvent::mouse(centre)
    };
    app.deliver(windowing::WindowEvent::PointerDown(press))
        .deliver(windowing::WindowEvent::PointerUp(press))
        .settle();
}

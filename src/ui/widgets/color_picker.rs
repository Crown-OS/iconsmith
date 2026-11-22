//! An inline HSV picker: a saturation/brightness area over a hue strip.
//!
//! Hue lives in the picker, not recomputed from the colour, so dragging down
//! to black or across to grey does not snap the hue back to red.

use crownui::ext::{Brush, DrawList, GradientStop, Key, KeyboardEvent, NamedKey, Paint};
use crownui::prelude::{
    BLACK, Color, CornerRadii, Cx, Listeners, Point, Rect, Role, Runtime, Semantic, Signal, Store,
    Styled, View, WHITE, bind, canvas, rgba, vstack,
};

use crate::document::Rgba;

const AREA_HEIGHT: f32 = 132.0;
const AREA_RADIUS: f32 = 8.0;
const STRIP_GAP: f32 = 10.0;
const STRIP_HEIGHT: f32 = 12.0;
const KNOB_RADIUS: f32 = 6.0;
const KNOB_RING: Color = rgba(0x0000005A);
const FULL_TURN: f32 = 360.0;
const AREA_KEY_STEP: f32 = 0.01;
const HUE_KEY_STEP: f32 = 1.0;
const SHIFT_FACTOR: f32 = 10.0;
const GREY: f32 = f32::EPSILON;

type Hsv = [f32; 3];

/// Edits `color` in place; alpha is left as it is.
pub fn color_picker(cx: &mut Cx, color: Signal<Rgba>) -> impl View + use<> {
    let initial = color.with_untracked(cx, |color| color.to_hsv());
    let hsv = cx.signal(initial);
    cx.effect(move |runtime| {
        let outside = color.get(runtime);
        let current = hsv.with_untracked(runtime, |hsv| *hsv);
        if Rgba::from_hsv(current, outside.a) != outside {
            let [found, saturation, value] = outside.to_hsv();
            let hue = if saturation <= GREY || value <= GREY {
                current[0]
            } else {
                found
            };
            hsv.set(runtime, [hue, saturation, value]);
        }
    });
    let pick = move |runtime: &mut Runtime, next: Hsv| {
        hsv.set(runtime, next);
        let alpha = color.with_untracked(runtime, |color| color.a);
        color.set(runtime, Rgba::from_hsv(next, alpha));
    };
    vstack((area(cx, hsv, pick), hue_strip(cx, hsv, pick)))
        .gap(STRIP_GAP)
        .w_full()
}

fn fraction(offset: f32, span: f32) -> f32 {
    (offset / span.max(1.0)).clamp(0.0, 1.0)
}

/// How far the arrow keys move a knob right and up, ten times further with
/// Shift; `None` for other keys.
fn arrow_step(event: &KeyboardEvent, step: f32) -> Option<(f32, f32)> {
    let step = if event.modifiers.shift_key {
        step * SHIFT_FACTOR
    } else {
        step
    };
    match event.key {
        Key::Named(NamedKey::ArrowLeft) => Some((-step, 0.0)),
        Key::Named(NamedKey::ArrowRight) => Some((step, 0.0)),
        Key::Named(NamedKey::ArrowUp) => Some((0.0, step)),
        Key::Named(NamedKey::ArrowDown) => Some((0.0, -step)),
        _ => None,
    }
}

fn area<P: Fn(&mut Runtime, Hsv) + Copy + 'static>(
    cx: &mut Cx,
    hsv: Signal<Hsv>,
    pick: P,
) -> impl View + use<P> {
    let width: Store<f32> = cx.store(0.0);
    let at = move |runtime: &mut Runtime, position: Point| {
        let [hue, ..] = hsv.get(runtime);
        let span = width.with(runtime, |width| *width);
        let saturation = fraction(position.x, span);
        pick(
            runtime,
            [hue, saturation, 1.0 - fraction(position.y, AREA_HEIGHT)],
        );
    };
    canvas(move |runtime, size, list| {
        width.update(runtime, |width| *width = size.width);
        paint_area(
            list,
            hsv.get(runtime),
            Rect::from_xywh(0.0, 0.0, size.width, AREA_HEIGHT),
        );
    })
    .w_full()
    .h(AREA_HEIGHT)
    .role(Role::Slider)
    .label("Saturation and brightness")
    .value(bind(move |runtime| {
        let [_, saturation, value] = hsv.get(runtime);
        format!(
            "saturation {:.0}%, brightness {:.0}%",
            saturation * 100.0,
            value * 100.0
        )
    }))
    .focusable(true)
    .on_click(move |cx, event| at(cx, event.position))
    .on_drag_start(move |cx, event| at(cx, event.position))
    .on_drag(move |cx, event| at(cx, event.position))
    .on_key_down(move |cx, event| {
        if let Some((right, up)) = arrow_step(event, AREA_KEY_STEP) {
            event.prevent_default();
            let [hue, saturation, value] = hsv.get(cx);
            pick(
                cx,
                [
                    hue,
                    (saturation + right).clamp(0.0, 1.0),
                    (value + up).clamp(0.0, 1.0),
                ],
            );
        }
    })
}

fn hue_strip<P: Fn(&mut Runtime, Hsv) + Copy + 'static>(
    cx: &mut Cx,
    hsv: Signal<Hsv>,
    pick: P,
) -> impl View + use<P> {
    let width: Store<f32> = cx.store(0.0);
    let at = move |runtime: &mut Runtime, x: f32| {
        let [_, saturation, value] = hsv.get(runtime);
        let span = width.with(runtime, |width| *width);
        pick(runtime, [fraction(x, span) * FULL_TURN, saturation, value]);
    };
    canvas(move |runtime, size, list| {
        width.update(runtime, |width| *width = size.width);
        paint_strip(
            list,
            hsv.get(runtime)[0],
            Rect::from_xywh(0.0, 0.0, size.width, STRIP_HEIGHT),
        );
    })
    .w_full()
    .h(STRIP_HEIGHT)
    .role(Role::Slider)
    .label("Hue")
    .value(bind(move |runtime| format!("{:.0}°", hsv.get(runtime)[0])))
    .focusable(true)
    .on_click(move |cx, event| at(cx, event.position.x))
    .on_drag_start(move |cx, event| at(cx, event.position.x))
    .on_drag(move |cx, event| at(cx, event.position.x))
    .on_key_down(move |cx, event| {
        if let Some((right, _)) = arrow_step(event, HUE_KEY_STEP) {
            event.prevent_default();
            let [hue, saturation, value] = hsv.get(cx);
            let hue = (hue + right).rem_euclid(FULL_TURN);
            pick(cx, [hue, saturation, value]);
        }
    })
}

fn opaque(color: Rgba) -> Color {
    Color::from_rgba8(color.r, color.g, color.b, u8::MAX)
}

fn pure(hue: f32) -> Color {
    opaque(Rgba::from_hsv([hue, 1.0, 1.0], u8::MAX))
}

fn linear<const N: usize>(start: Point, end: Point, colors: [Color; N]) -> Paint {
    let last = (N - 1).max(1) as f32;
    let stops = colors
        .iter()
        .enumerate()
        .map(|(index, color)| GradientStop {
            offset: index as f32 / last,
            color: *color,
        })
        .collect();
    Paint {
        brush: Brush::LinearGradient { start, end, stops },
        blur: None,
    }
}

fn paint_area(list: &mut DrawList, [hue, saturation, value]: Hsv, area: Rect) {
    let radii = CornerRadii::uniform(AREA_RADIUS);
    let (top_left, top_right) = (Point::new(0.0, 0.0), Point::new(area.size.width, 0.0));
    let bottom_left = Point::new(0.0, area.size.height);
    list.fill(area, radii, pure(hue));
    list.fill(
        area,
        radii,
        linear(top_left, top_right, [WHITE, WHITE.with_alpha_factor(0.0)]),
    );
    list.fill(
        area,
        radii,
        linear(top_left, bottom_left, [BLACK.with_alpha_factor(0.0), BLACK]),
    );
    let picked = opaque(Rgba::from_hsv([hue, saturation, value], u8::MAX));
    let knob = Point::new(
        saturation * area.size.width,
        (1.0 - value) * area.size.height,
    );
    paint_knob(list, knob, picked);
}

fn paint_strip(list: &mut DrawList, hue: f32, strip: Rect) {
    let rainbow = [0.0, 60.0, 120.0, 180.0, 240.0, 300.0, FULL_TURN].map(pure);
    let end = Point::new(strip.size.width, 0.0);
    list.fill(
        strip,
        CornerRadii::uniform(STRIP_HEIGHT / 2.0),
        linear(Point::new(0.0, 0.0), end, rainbow),
    );
    let knob = Point::new(hue / FULL_TURN * strip.size.width, strip.center().y);
    paint_knob(list, knob, pure(hue));
}

fn paint_knob(list: &mut DrawList, centre: Point, fill: Color) {
    let circle = |radius: f32| {
        let side = radius * 2.0;
        (
            Rect::from_xywh(centre.x - radius, centre.y - radius, side, side),
            CornerRadii::uniform(radius),
        )
    };
    let (inner, inner_radii) = circle(KNOB_RADIUS);
    list.fill(inner, inner_radii, fill);
    list.stroke(inner, inner_radii, 2.0, WHITE);
    let (ring, ring_radii) = circle(KNOB_RADIUS + 1.5);
    list.stroke(ring, ring_radii, 1.0, KNOB_RING);
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role};
    use crownui::prelude::Styled;

    use super::*;
    use crate::ui::fixtures::mount;

    fn picker(start: Rgba) -> (TestApp, Signal<Rgba>) {
        let held = std::rc::Rc::new(std::cell::Cell::new(None));
        let hold = std::rc::Rc::clone(&held);
        let (app, _) = mount(move |cx, _| {
            let color = cx.signal(start);
            hold.set(Some(color));
            vstack((color_picker(cx, color),)).w(200.0)
        });
        (app, held.get().expect("mounts"))
    }

    fn click_at(app: &mut TestApp, name: &str, x: f32, y: f32) {
        let bounds = app.find(role(Role::Slider).name(name)).bounds;
        let (x, y) = (bounds.min_x() + x, bounds.min_y() + y);
        app.pointer_down(x, y).pointer_up(x, y);
    }

    #[test]
    fn the_top_right_corner_is_the_pure_hue() {
        let (mut app, color) = picker(Rgba::hex(0x808080));
        click_at(&mut app, "Hue", 200.0 / 3.0, 6.0);
        let area = role(Role::Slider).name("Saturation and brightness");
        let bounds = app.find(area.clone()).bounds;
        app.drag(area, bounds.max_x() + 50.0, bounds.min_y() - 50.0);
        let picked = color.get(app.ui().cx());
        assert_eq!((picked.r, picked.g, picked.b), (0, 255, 0));
    }

    #[test]
    fn dragging_to_black_keeps_the_hue() {
        let (mut app, color) = picker(Rgba::hex(0x0A84FF));
        let bounds = app
            .find(role(Role::Slider).name("Saturation and brightness"))
            .bounds;
        app.drag(
            role(Role::Slider).name("Saturation and brightness"),
            bounds.max_x(),
            bounds.max_y() + 40.0,
        );
        assert_eq!(color.get(app.ui().cx()).to_hsv()[2], 0.0);
        let hue = app
            .find(role(Role::Slider).name("Hue"))
            .value
            .unwrap_or_default();
        assert_eq!(hue, "210°");
    }

    #[test]
    fn outside_changes_move_the_knobs_and_keep_alpha() {
        let (mut app, color) = picker(Rgba::hex(0xFF0000));
        let mut red = Rgba::hex(0x00FF00);
        red.a = 128;
        color.set(app.ui().cx(), red);
        app.settle();
        assert_eq!(
            app.find(role(Role::Slider).name("Hue")).value.as_deref(),
            Some("120°")
        );
        click_at(&mut app, "Saturation and brightness", 0.0, 0.0);
        assert_eq!(color.get(app.ui().cx()).a, 128);
    }

    #[test]
    fn arrow_keys_step_and_shift_steps_further() {
        let (mut app, color) = picker(Rgba::from_hsv([0.0, 0.5, 0.5], 255));
        app.focus(role(Role::Slider).name("Saturation and brightness"));
        app.press_key("ArrowRight").press_key("Shift+ArrowUp");
        let [_, saturation, value] = color.get(app.ui().cx()).to_hsv();
        assert!((saturation - 0.51).abs() < 0.01 && (value - 0.6).abs() < 0.01);
        app.focus(role(Role::Slider).name("Hue"))
            .press_key("ArrowLeft");
        assert_eq!(
            app.find(role(Role::Slider).name("Hue")).value.as_deref(),
            Some("359°")
        );
    }
}

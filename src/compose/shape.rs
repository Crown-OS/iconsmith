use std::f32::consts::TAU;
use std::fmt::Write;

use resvg::tiny_skia::Rect;

use super::markup::Num;
use crate::document::{BaseShape, CANVAS};

/// macOS icon grid: an 824-point body centred on the 1024 canvas, leaving
/// room for the drop shadow.
const MARGIN: f32 = 100.0;
/// |x|ⁿ + |y|ⁿ = 1 with n = 5 is the classic continuous-corner squircle.
const SQUIRCLE_EXPONENT: f32 = 5.0;
const SQUIRCLE_SEGMENTS: u16 = 256;

pub(super) struct Enclosure {
    pub path: String,
    pub bounds: Rect,
}

pub(super) fn enclosure(shape: BaseShape) -> Enclosure {
    let bounds = Rect::from_ltrb(MARGIN, MARGIN, CANVAS - MARGIN, CANVAS - MARGIN)
        .expect("the icon body is a non-empty rect");
    let path = match shape {
        BaseShape::Squircle => superellipse(bounds),
        BaseShape::Circle => circle(bounds),
    };
    Enclosure { path, bounds }
}

fn superellipse(body: Rect) -> String {
    let (centre_x, centre_y) = (
        body.left() + body.width() / 2.0,
        body.top() + body.height() / 2.0,
    );
    let (radius_x, radius_y) = (body.width() / 2.0, body.height() / 2.0);
    let power = 2.0 / SQUIRCLE_EXPONENT;
    let mut path = String::with_capacity(usize::from(SQUIRCLE_SEGMENTS) * 16);
    for segment in 0..SQUIRCLE_SEGMENTS {
        let (sin, cos) = (f32::from(segment) / f32::from(SQUIRCLE_SEGMENTS) * TAU).sin_cos();
        let x = centre_x + radius_x * cos.signum() * cos.abs().powf(power);
        let y = centre_y + radius_y * sin.signum() * sin.abs().powf(power);
        let command = if segment == 0 { 'M' } else { 'L' };
        _ = write!(path, "{command}{} {}", Num(x), Num(y));
    }
    path.push('Z');
    path
}

fn circle(body: Rect) -> String {
    let radius = Num(body.width() / 2.0);
    let (left, right, middle) = (
        Num(body.left()),
        Num(body.right()),
        Num(body.top() + body.height() / 2.0),
    );
    format!(
        "M{left} {middle}A{radius} {radius} 0 1 0 {right} {middle}A{radius} {radius} 0 1 0 {left} {middle}Z"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squircle_touches_the_body_edges_and_is_closed() {
        let squircle = enclosure(BaseShape::Squircle);
        assert!(squircle.path.starts_with("M924 512"));
        assert!(squircle.path.ends_with('Z'));
    }
}

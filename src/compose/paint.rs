use resvg::tiny_skia::Rect;

use super::markup::{Markup, Num};
use crate::document::{Fill, Rgba};

/// Writes `fill` as a user-space gradient spanning `bounds`. Solid fills
/// become two equal stops so every paint takes the same path.
pub(super) fn linear_gradient(defs: &mut Markup, id: &str, fill: Fill, bounds: Rect) {
    let (from, to, angle) = fill.stops();
    let (sin, cos) = angle.to_radians().sin_cos();
    let reach = 0.5 * (bounds.width() * cos.abs() + bounds.height() * sin.abs());
    let centre_x = bounds.left() + bounds.width() / 2.0;
    let centre_y = bounds.top() + bounds.height() / 2.0;
    defs.tag("linearGradient")
        .attr("id", id)
        .attr("gradientUnits", "userSpaceOnUse")
        .attr("x1", Num(centre_x - cos * reach))
        .attr("y1", Num(centre_y - sin * reach))
        .attr("x2", Num(centre_x + cos * reach))
        .attr("y2", Num(centre_y + sin * reach))
        .open();
    stop(defs, 0.0, from);
    stop(defs, 1.0, to);
    defs.close("linearGradient");
}

fn stop(defs: &mut Markup, offset: f32, color: Rgba) {
    defs.tag("stop")
        .attr("offset", Num(offset))
        .attr("stop-color", color.rgb_hex())
        .attr_if(color.a != 255, "stop-opacity", Num(color.opacity()))
        .leaf();
}

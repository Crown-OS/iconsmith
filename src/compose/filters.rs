//! Each effect is a short chain of SVG 1.1 filter primitives built only from
//! blurs, offsets and composites, so it scales with the render size. Lighting
//! primitives would not: their surface scale is measured in device pixels.

use std::sync::Arc;

use resvg::tiny_skia::Rect;

use super::grain;
use super::markup::{Markup, Num};
use crate::document::{Effects, Unit};

const ALPHA_ONLY: &str = "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0";
const GRAIN_OPACITY: f32 = 0.6;
const REGION_PADDING: f32 = 4.0;
/// The rim is a soft glow just inside the edge, as deep as about two blur
/// sigmas, brightest on the edges facing the light. Leaning the blurred
/// silhouette away from the light by 0.3σ leaves the far edges about 0.6
/// as bright, the ratio measured on the reference icons.
const RIM_SIGMA: f32 = 4.0;
const RIM_SIGMA_GROWTH: f32 = 4.0;
const RIM_LEAN: f32 = 0.3;
const RIM_GAIN: f32 = 1.33;

/// How a layer's effect distances scale and where its light comes from.
pub(super) struct Recipe {
    pub scale: f32,
    /// Unit vector pointing away from the light.
    pub away: (f32, f32),
}

/// A displacement map rasterised from the layer's own silhouette.
pub(super) struct Lens {
    pub href: Arc<str>,
    pub rect: Rect,
    pub strength: Unit,
}

fn blur_sigma(blur: f32) -> f32 {
    28.0 * blur
}

fn cast_sigma(occlusion: f32) -> f32 {
    6.0 + 26.0 * occlusion
}

fn cast_offset(occlusion: f32) -> f32 {
    3.0 + 24.0 * occlusion
}

fn frost_sigma(frost: f32) -> f32 {
    1.5 + 30.0 * frost
}

fn lens_scale(refraction: f32) -> f32 {
    6.0 + 60.0 * refraction
}

/// How far past a layer's bounds its surface filter can paint.
pub(super) fn surface_reach(effects: &Effects, scale: f32) -> f32 {
    (3.0 * blur_sigma(effects.blur.get()) + REGION_PADDING) * scale
}

/// How far past a layer's bounds its shadow can fall.
pub(super) fn shadow_reach(effects: &Effects, scale: f32) -> f32 {
    let occlusion = effects.occlusion_distance.get();
    (3.0 * cast_sigma(occlusion) + cast_offset(occlusion) + REGION_PADDING) * scale
}

/// How far outside a layer the frosted backdrop has to be sampled.
pub(super) fn frost_reach(effects: &Effects, scale: f32) -> f32 {
    let bend = if effects.refraction.is_zero() {
        0.0
    } else {
        lens_scale(effects.refraction.get())
    };
    (3.0 * frost_sigma(effects.frostiness.get()) + bend + REGION_PADDING) * scale
}

/// A matrix that paints every covered pixel `level` grey at `alpha` of its coverage.
fn flat(level: f32, alpha: f32) -> String {
    let (level, alpha) = (Num(level), Num(alpha));
    format!("0 0 0 0 {level} 0 0 0 0 {level} 0 0 0 0 {level} 0 0 0 {alpha} 0")
}

fn open(defs: &mut Markup, id: &str, region: Rect) {
    defs.tag("filter")
        .attr("id", id)
        .attr("filterUnits", "userSpaceOnUse")
        .rect(region)
        .attr("color-interpolation-filters", "sRGB")
        .open();
}

fn merge(defs: &mut Markup, inputs: &[&str]) {
    defs.tag("feMerge").open();
    for input in inputs {
        defs.tag("feMergeNode").attr("in", input).leaf();
    }
    defs.close("feMerge");
}

/// A band just inside the edge that faces away from `shift`: the shape minus
/// `source` (the shape itself, or a blurred copy for a soft band) pushed by `shift`.
fn edge_band(
    defs: &mut Markup,
    alpha: &str,
    source: &str,
    shift: (f32, f32),
    matrix: &str,
    result: &str,
) {
    let shifted = format!("{result}-shifted");
    defs.tag("feOffset")
        .attr("in", source)
        .attr("dx", Num(shift.0))
        .attr("dy", Num(shift.1))
        .attr("result", &shifted)
        .leaf();
    defs.tag("feComposite")
        .attr("in", alpha)
        .attr("in2", &shifted)
        .attr("operator", "out")
        .leaf();
    defs.tag("feColorMatrix")
        .attr("type", "matrix")
        .attr("values", matrix)
        .attr("result", result)
        .leaf();
}

/// Blur, grain, glass translucency, bevel and rim light on the layer itself.
/// Returns `false` when there is nothing to do, so no filter was written.
pub(super) fn surface(
    defs: &mut Markup,
    id: &str,
    region: Rect,
    recipe: &Recipe,
    effects: &Effects,
    clearing: f32,
    seed: usize,
) -> bool {
    let Effects {
        blur,
        micro_grain,
        bevel_depth,
        rim_light,
        ..
    } = *effects;
    if blur.is_zero()
        && micro_grain.is_zero()
        && bevel_depth.is_zero()
        && rim_light.is_zero()
        && clearing <= 0.0
    {
        return false;
    }
    let scale = recipe.scale;
    let (away_x, away_y) = recipe.away;
    open(defs, id, region);

    let (mut body, mut alpha) = ("SourceGraphic", "SourceAlpha");
    if !blur.is_zero() {
        defs.tag("feGaussianBlur")
            .attr("in", body)
            .attr("stdDeviation", Num(blur_sigma(blur.get()) * scale))
            .attr("result", "soft")
            .leaf();
        defs.tag("feColorMatrix")
            .attr("in", "soft")
            .attr("type", "matrix")
            .attr("values", ALPHA_ONLY)
            .attr("result", "soft-alpha")
            .leaf();
        (body, alpha) = ("soft", "soft-alpha");
    }

    if let Some(tile) = grain::tile().filter(|_| !micro_grain.is_zero()) {
        let opacity = Num(GRAIN_OPACITY * micro_grain.get());
        let phase = (seed as u32 * 23 % grain::TILE) as f32;
        defs.tag("feImage")
            .attr("xlink:href", tile)
            .attr("x", Num(region.left() + phase))
            .attr("y", Num(region.top() + phase))
            .attr("width", grain::TILE)
            .attr("height", grain::TILE)
            .attr("preserveAspectRatio", "none")
            .attr("image-rendering", "optimizeSpeed")
            .attr("result", "grain-tile")
            .leaf();
        defs.tag("feTile").attr("in", "grain-tile").leaf();
        defs.tag("feColorMatrix")
            .attr("type", "matrix")
            .attr(
                "values",
                format_args!("1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 0 0 0 0 {opacity}"),
            )
            .leaf();
        defs.tag("feComposite")
            .attr("in2", alpha)
            .attr("operator", "in")
            .leaf();
        defs.tag("feBlend")
            .attr("in2", body)
            .attr("mode", "soft-light")
            .attr("result", "grained")
            .leaf();
        body = "grained";
    }

    if clearing > 0.0 {
        defs.tag("feComponentTransfer")
            .attr("in", body)
            .attr("result", "glass")
            .open();
        defs.tag("feFuncA")
            .attr("type", "linear")
            .attr("slope", Num(1.0 - clearing))
            .leaf();
        defs.close("feComponentTransfer");
        body = "glass";
    }

    let mut layers = vec![body];
    if !bevel_depth.is_zero() {
        let depth = bevel_depth.get();
        let shift = (3.0 + 10.0 * depth) * scale;
        let toward = (-away_x * shift, -away_y * shift);
        let away = (away_x * shift, away_y * shift);
        defs.tag("feGaussianBlur")
            .attr("in", alpha)
            .attr("stdDeviation", Num((4.0 + 10.0 * depth) * scale))
            .attr("result", "bevel-soft")
            .leaf();
        edge_band(
            defs,
            alpha,
            "bevel-soft",
            toward,
            &flat(0.0, 0.35 * depth),
            "bevel-shade",
        );
        edge_band(
            defs,
            alpha,
            "bevel-soft",
            away,
            &flat(1.0, 0.55 * depth),
            "bevel-light",
        );
        layers.extend(["bevel-shade", "bevel-light"]);
    }
    if !rim_light.is_zero() {
        let light = rim_light.get();
        let sigma = (RIM_SIGMA + RIM_SIGMA_GROWTH * light) * scale;
        let lean = RIM_LEAN * sigma;
        defs.tag("feGaussianBlur")
            .attr("in", alpha)
            .attr("stdDeviation", Num(sigma))
            .attr("result", "rim-soft")
            .leaf();
        edge_band(
            defs,
            alpha,
            "rim-soft",
            (away_x * lean, away_y * lean),
            &flat(1.0, (RIM_GAIN * light).min(1.0)),
            "rim-lit",
        );
        layers.push("rim-lit");
    }
    if layers.len() > 1 {
        merge(defs, &layers);
    }
    defs.close("filter");
    true
}

/// The shadow a layer casts on everything below it: a tight ambient contact
/// shadow plus a cast shadow that softens and travels with the distance.
pub(super) fn shadow(
    defs: &mut Markup,
    id: &str,
    region: Rect,
    recipe: &Recipe,
    occlusion: Unit,
) -> bool {
    if occlusion.is_zero() {
        return false;
    }
    let distance = occlusion.get();
    let scale = recipe.scale;
    open(defs, id, region);
    drop_shadow(
        defs,
        (2.0 + 5.0 * distance) * scale,
        (1.0 + 3.0 * distance) * scale,
        recipe.away,
        0.24,
        "ambient",
    );
    drop_shadow(
        defs,
        cast_sigma(distance) * scale,
        cast_offset(distance) * scale,
        recipe.away,
        0.16 + 0.2 * distance,
        "cast",
    );
    merge(defs, &["cast", "ambient"]);
    defs.close("filter");
    true
}

fn drop_shadow(
    defs: &mut Markup,
    sigma: f32,
    distance: f32,
    away: (f32, f32),
    alpha: f32,
    result: &str,
) {
    defs.tag("feGaussianBlur")
        .attr("in", "SourceAlpha")
        .attr("stdDeviation", Num(sigma))
        .leaf();
    defs.tag("feOffset")
        .attr("dx", Num(away.0 * distance))
        .attr("dy", Num(away.1 * distance))
        .leaf();
    defs.tag("feColorMatrix")
        .attr("type", "matrix")
        .attr("values", flat(0.0, alpha))
        .attr("result", result)
        .leaf();
}

/// Frosted glass: the backdrop blurred, optionally bent through `lens`, and
/// slightly more saturated, the way real frosted glass reads.
pub(super) fn frost(
    defs: &mut Markup,
    id: &str,
    region: Rect,
    scale: f32,
    frost: Unit,
    lens: Option<&Lens>,
) {
    let frost = frost.get();
    open(defs, id, region);
    defs.tag("feGaussianBlur")
        .attr("in", "SourceGraphic")
        .attr("stdDeviation", Num(frost_sigma(frost) * scale))
        .attr("result", "frosted")
        .leaf();
    if let Some(lens) = lens {
        defs.tag("feImage")
            .attr("xlink:href", &*lens.href)
            .rect(lens.rect)
            .attr("preserveAspectRatio", "none")
            .attr("result", "lens")
            .leaf();
        defs.tag("feDisplacementMap")
            .attr("in", "frosted")
            .attr("in2", "lens")
            .attr("scale", Num(lens_scale(lens.strength.get()) * scale))
            .attr("xChannelSelector", "R")
            .attr("yChannelSelector", "G")
            .leaf();
    }
    defs.tag("feColorMatrix")
        .attr("type", "saturate")
        .attr("values", Num(1.0 + 0.5 * frost))
        .leaf();
    defs.close("filter");
}

pub(super) fn mono(defs: &mut Markup, id: &str, region: Rect) {
    open(defs, id, region);
    defs.tag("feColorMatrix")
        .attr("type", "saturate")
        .attr("values", 0)
        .leaf();
    defs.close("filter");
}

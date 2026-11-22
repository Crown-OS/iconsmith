//! Flattens a [`Document`] into one SVG for a given [`Appearance`].
//!
//! The output uses only SVG 1.1 filters, masks and `<use>`, so every renderer
//! the desktop already ships (resvg, librsvg) draws the full effect stack.
//!
//! Frosted layers need the pixels behind them. SVG has no backdrop input, so
//! each frosted layer re-renders a plain copy of the stack below it: `_f0` is
//! the bare enclosure and `_fN+1` is `_fN` plus layer N's unfiltered content.
//! That copy is about to be blurred, so the rims, grain and shadows it leaves
//! out are invisible anyway, and it keeps the cost of each frosted layer
//! linear in the layers below it rather than exponential.

mod filters;
mod grain;
mod markup;
mod paint;
mod refraction;
mod shape;

use std::collections::BTreeSet;
use std::sync::Arc;

use resvg::tiny_skia::{Rect, Transform};

use crate::document::{
    Appearance, Asset, AssetName, BlendMode, CANVAS, Document, Effects, Fill, Unit,
};
use filters::{Lens, Recipe};
use markup::{Markup, Matrix, Num};
use shape::Enclosure;

/// The glyph size effect distances are tuned for; bigger and smaller layers
/// scale their rims, bevels and shadows proportionally.
const REFERENCE_EXTENT: f32 = 560.0;
const MIN_EFFECT_SCALE: f32 = 0.35;
const MAX_EFFECT_SCALE: f32 = 1.6;
/// How much of a fully frosted layer's own paint gives way to the glass.
const FROST_CLEARING: f32 = 0.4;
const FROST_TINT_BASE: f32 = 0.06;
const FROST_TINT: f32 = 0.22;
const LENS_PADDING: f32 = 4.0;
const MONO_FILTER: &str = "_mono";
/// Unit vector pointing away from the top-left key light, in canvas space (y down).
const AWAY_FROM_LIGHT: (f32, f32) = (0.447_214, 0.894_427);

struct Placed<'a> {
    asset_name: &'a AssetName,
    asset: &'a Arc<Asset>,
    fill: Option<Fill>,
    opacity: f32,
    blend: BlendMode,
    effects: Effects,
    transform: Transform,
    bounds: Rect,
}

pub fn compose(document: &Document, appearance: Appearance) -> String {
    let layers = place(document, appearance);
    let enclosure = shape::enclosure(document.base);
    let deepest_sampler = layers
        .iter()
        .rposition(|layer| layer.effects.samples_backdrop())
        .unwrap_or(0);

    let mut defs = Markup::default();
    let mut body = Markup::default();
    write_assets(&mut defs, &layers);
    let enclosure_surface = write_enclosure(&mut defs, &mut body, document, appearance, &enclosure);
    let mono = appearance == Appearance::Mono;
    if mono {
        filters::mono(&mut defs, MONO_FILTER, canvas());
    }

    body.tag("g")
        .attr("clip-path", "url(#_clip)")
        .attr_if(mono, "filter", format_args!("url(#{MONO_FILTER})"))
        .open();
    body.tag("use")
        .href("_base")
        .attr("fill", "url(#_pb)")
        .attr_if(enclosure_surface, "filter", "url(#_fxb)")
        .leaf();
    for (index, layer) in layers.iter().enumerate() {
        write_layer(&mut defs, &mut body, index, layer);
        if index < deepest_sampler {
            defs.tag("g")
                .attr("id", format_args!("_f{}", index + 1))
                .open();
            defs.tag("use").href(format_args!("_f{index}")).leaf();
            defs.tag("use")
                .href(format_args!("_c{index}"))
                .attr_if(layer.opacity < 1.0, "opacity", Num(layer.opacity))
                .leaf();
            defs.close("g");
        }
    }
    body.close("g");

    let mut svg = String::with_capacity(defs.len() + body.len() + 320);
    svg.push_str(concat!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#,
        r#" width="1024" height="1024" viewBox="0 0 1024 1024">"#
    ));
    let mut title = Markup::default();
    title.tag("title").open();
    title.text(&document.name);
    title.close("title");
    svg.push_str(title.as_str());
    svg.push_str("<defs>");
    svg.push_str(defs.as_str());
    svg.push_str("</defs>");
    svg.push_str(body.as_str());
    svg.push_str("</svg>");
    svg
}

pub(crate) fn canvas() -> Rect {
    Rect::from_ltrb(0.0, 0.0, CANVAS, CANVAS).expect("the canvas is a non-empty rect")
}

fn place(document: &Document, appearance: Appearance) -> Vec<Placed<'_>> {
    document
        .layers()
        .filter(|(group, layer)| !group.hidden && !layer.hidden)
        .filter_map(|(group, layer)| {
            let (asset_name, asset) = document.assets.get_key_value(&layer.asset)?;
            let transform = group.position.then(layer.position).transform();
            let bounds = asset.bounds().transform(transform)?;
            let opacity = group.opacity.get() * layer.opacity_for(appearance).get();
            (opacity > 0.0).then_some(Placed {
                asset_name,
                asset,
                fill: layer.fill_for(appearance),
                opacity,
                blend: layer.blend,
                effects: layer.effects,
                transform,
                bounds,
            })
        })
        .collect()
}

fn effect_scale(bounds: Rect) -> f32 {
    (bounds.width().max(bounds.height()) / REFERENCE_EXTENT)
        .clamp(MIN_EFFECT_SCALE, MAX_EFFECT_SCALE)
}

/// `bounds` grown by `reach`, clipped to the canvas.
fn region(bounds: Rect, reach: f32) -> Option<Rect> {
    Rect::from_ltrb(
        (bounds.left() - reach).max(0.0),
        (bounds.top() - reach).max(0.0),
        (bounds.right() + reach).min(CANVAS),
        (bounds.bottom() + reach).min(CANVAS),
    )
}

fn asset_id(name: &AssetName) -> String {
    format!("_a-{name}")
}

fn write_assets(defs: &mut Markup, layers: &[Placed<'_>]) {
    let mut written = BTreeSet::new();
    for layer in layers {
        if written.insert(layer.asset_name) {
            defs.tag("g").attr("id", asset_id(layer.asset_name)).open();
            defs.raw(layer.asset.body());
            defs.close("g");
        }
    }
}

/// Writes the base shape, its clip and its filters, and returns whether it
/// has a surface filter. The drop shadow goes straight into `body` because it
/// falls outside the clip.
fn write_enclosure(
    defs: &mut Markup,
    body: &mut Markup,
    document: &Document,
    appearance: Appearance,
    enclosure: &Enclosure,
) -> bool {
    let background = &document.background;
    let effects = Effects {
        frostiness: Unit::ZERO,
        refraction: Unit::ZERO,
        ..background.effects
    };
    let recipe = Recipe {
        scale: effect_scale(enclosure.bounds),
        away: AWAY_FROM_LIGHT,
    };
    defs.tag("path")
        .attr("id", "_base")
        .attr("d", &enclosure.path)
        .leaf();
    defs.tag("clipPath").attr("id", "_clip").open();
    defs.tag("use").href("_base").leaf();
    defs.close("clipPath");
    paint::linear_gradient(
        defs,
        "_pb",
        background.fill_for(appearance),
        enclosure.bounds,
    );
    defs.tag("g").attr("id", "_f0").open();
    defs.tag("use")
        .href("_base")
        .attr("fill", "url(#_pb)")
        .leaf();
    defs.close("g");

    let shadow = region(
        enclosure.bounds,
        filters::shadow_reach(&effects, recipe.scale),
    )
    .is_some_and(|region| {
        filters::shadow(defs, "_shb", region, &recipe, effects.occlusion_distance)
    });
    if shadow {
        body.tag("use")
            .href("_base")
            .attr("filter", "url(#_shb)")
            .leaf();
    }
    region(
        enclosure.bounds,
        filters::surface_reach(&effects, recipe.scale),
    )
    .is_some_and(|region| filters::surface(defs, "_fxb", region, &recipe, &effects, 0.0, 0))
}

fn write_layer(defs: &mut Markup, body: &mut Markup, index: usize, layer: &Placed<'_>) {
    let recipe = Recipe {
        scale: effect_scale(layer.bounds),
        away: AWAY_FROM_LIGHT,
    };
    let mask = format!("_m{index}");
    defs.tag("mask")
        .attr("id", &mask)
        .attr("mask-type", "alpha")
        .attr("maskUnits", "userSpaceOnUse")
        .rect(canvas())
        .open();
    defs.tag("use")
        .href(asset_id(layer.asset_name))
        .attr("transform", Matrix(layer.transform))
        .leaf();
    defs.close("mask");

    defs.tag("g").attr("id", format_args!("_c{index}")).open();
    match layer.fill {
        None => defs
            .tag("use")
            .href(asset_id(layer.asset_name))
            .attr("transform", Matrix(layer.transform))
            .leaf(),
        Some(fill) => {
            let paint = format!("_p{index}");
            paint::linear_gradient(defs, &paint, fill, layer.bounds);
            defs.tag("rect")
                .rect(layer.bounds)
                .attr("fill", format_args!("url(#{paint})"))
                .attr("mask", format_args!("url(#{mask})"))
                .leaf();
        }
    }
    defs.close("g");

    let effects = &layer.effects;
    let shadow_id = format!("_sh{index}");
    let shadow =
        region(layer.bounds, filters::shadow_reach(effects, recipe.scale)).is_some_and(|region| {
            filters::shadow(
                defs,
                &shadow_id,
                region,
                &recipe,
                effects.occlusion_distance,
            )
        });
    if shadow {
        body.tag("use")
            .href(format_args!("_c{index}"))
            .attr("filter", format_args!("url(#{shadow_id})"))
            .attr_if(layer.opacity < 1.0, "opacity", Num(layer.opacity))
            .leaf();
    }
    if effects.samples_backdrop() {
        write_frost(defs, body, index, layer, recipe.scale, &mask);
    }
    let surface_id = format!("_fx{index}");
    let clearing = FROST_CLEARING * effects.frostiness.get();
    let surface =
        region(layer.bounds, filters::surface_reach(effects, recipe.scale)).is_some_and(|region| {
            filters::surface(defs, &surface_id, region, &recipe, effects, clearing, index)
        });
    body.tag("use")
        .href(format_args!("_c{index}"))
        .attr_if(surface, "filter", format_args!("url(#{surface_id})"))
        .attr_if(layer.opacity < 1.0, "opacity", Num(layer.opacity))
        .attr_if(
            layer.blend != BlendMode::Normal,
            "style",
            format_args!("mix-blend-mode:{}", layer.blend.css()),
        )
        .leaf();
}

fn write_frost(
    defs: &mut Markup,
    body: &mut Markup,
    index: usize,
    layer: &Placed<'_>,
    scale: f32,
    mask: &str,
) {
    let Some(frost_region) = region(layer.bounds, filters::frost_reach(&layer.effects, scale))
    else {
        return;
    };
    let lens = if layer.effects.refraction.is_zero() {
        None
    } else {
        layer
            .bounds
            .outset(LENS_PADDING, LENS_PADDING)
            .and_then(|rect| {
                refraction::lens_map(layer.asset, layer.transform, rect).map(|href| Lens {
                    href,
                    rect,
                    strength: layer.effects.refraction,
                })
            })
    };
    let filter = format!("_fr{index}");
    let frost = layer.effects.frostiness;
    filters::frost(defs, &filter, frost_region, scale, frost, lens.as_ref());

    body.tag("g")
        .attr("mask", format_args!("url(#{mask})"))
        .attr_if(layer.opacity < 1.0, "opacity", Num(layer.opacity))
        .open();
    body.tag("use")
        .href(format_args!("_f{index}"))
        .attr("filter", format_args!("url(#{filter})"))
        .leaf();
    if !frost.is_zero() {
        body.tag("rect")
            .rect(layer.bounds)
            .attr("fill", "#fff")
            .attr(
                "fill-opacity",
                Num(FROST_TINT_BASE + FROST_TINT * frost.get()),
            )
            .leaf();
    }
    body.close("g");
}

#[cfg(test)]
mod tests;

use super::*;
use crate::document::{EffectKind, Group, Layer, Rgba};
use crate::import::split;
use crate::render::{parse, rasterize};
use crate::style::stylize;

const CAMERA: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2">
    <path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/>
    <circle cx="12" cy="13" r="3"/></svg>"#;

const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024"><rect x="312" y="312" width="400" height="400" fill="#ff0000"/></svg>"##;

fn camera() -> Document {
    stylize("Camera", split(CAMERA.as_bytes()).expect("camera imports")).expect("camera styles")
}

fn flat_square(effects: Effects) -> Document {
    let mut document = Document::new(
        "Square",
        crate::document::Background::new(Fill::Solid(Rgba::hex(0x2040C0)), Effects::default()),
    );
    let asset = document
        .insert_asset("square", SQUARE.to_owned())
        .expect("square parses");
    let mut layer = Layer::new("Square", asset);
    layer.effects = effects;
    document.groups.push(Group::new("Group", vec![layer]));
    document
}

fn pixel(pixmap: &resvg::tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 4] {
    let color = pixmap.pixel(x, y).expect("inside the pixmap").demultiply();
    [color.red(), color.green(), color.blue(), color.alpha()]
}

#[test]
fn every_appearance_composes_to_valid_svg() {
    let document = camera();
    for appearance in Appearance::ALL {
        let svg = compose(&document, appearance);
        parse(&svg).unwrap_or_else(|error| panic!("{appearance:?}: {error}\n{svg}"));
    }
}

#[test]
fn zero_effects_write_no_filters() {
    let svg = compose(&flat_square(Effects::default()), Appearance::Default);
    assert!(!svg.contains("<filter"), "{svg}");
}

#[test]
fn each_effect_writes_its_primitives() {
    let expectations = [
        (EffectKind::Frostiness, "_fr0"),
        (EffectKind::Blur, "stdDeviation"),
        (EffectKind::MicroGrain, "feTile"),
        (EffectKind::BevelDepth, "bevel-light"),
        (EffectKind::RimLight, "rim-lit"),
        (EffectKind::OcclusionDistance, "_sh0"),
        (EffectKind::Refraction, "feDisplacementMap"),
    ];
    for (kind, marker) in expectations {
        let mut effects = Effects::default();
        effects.set(kind, Unit::new(0.5));
        let svg = compose(&flat_square(effects), Appearance::Default);
        assert!(svg.contains(marker), "{kind:?} should emit {marker}");
        parse(&svg).unwrap_or_else(|error| panic!("{kind:?}: {error}"));
    }
}

#[test]
fn renders_glass_glyph_inside_a_shadowed_enclosure() {
    let pixmap = rasterize(
        &parse(&compose(&camera(), Appearance::Default)).expect("parses"),
        256,
    )
    .expect("renders");
    assert_eq!(
        pixel(&pixmap, 2, 2)[3],
        0,
        "corner outside the squircle stays clear"
    );
    let below = pixel(&pixmap, 128, 236);
    assert!(
        below[3] > 0 && below[3] < 200,
        "drop shadow under the enclosure: {below:?}"
    );
    let enclosure = pixel(&pixmap, 40, 128);
    assert_eq!(enclosure[3], 255);
    let glyph_edge = (60..196)
        .map(|x| pixel(&pixmap, x, 128))
        .map(|[r, g, b, _]| u32::from(r) + u32::from(g) + u32::from(b))
        .max()
        .unwrap_or_default();
    let enclosure_sum = u32::from(enclosure[0]) + u32::from(enclosure[1]) + u32::from(enclosure[2]);
    assert!(
        glyph_edge > enclosure_sum + 150,
        "glass strokes are lighter than the enclosure"
    );
}

#[test]
fn mono_renders_grey() {
    let pixmap = rasterize(
        &parse(&compose(&camera(), Appearance::Mono)).expect("parses"),
        64,
    )
    .expect("renders");
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        let spread = color.red().max(color.green()).max(color.blue())
            - color.red().min(color.green()).min(color.blue());
        assert!(spread <= 2, "{color:?}");
    }
}

#[test]
fn frost_chain_only_reaches_the_deepest_frosted_layer() {
    let mut document = camera();
    let svg = compose(&document, Appearance::Default);
    assert!(svg.contains(r#"id="_f1""#));
    assert!(!svg.contains(r#"id="_f2""#));
    for group in &mut document.groups {
        for layer in &mut group.layers {
            layer.effects.frostiness = Unit::ZERO;
            layer.effects.refraction = Unit::ZERO;
        }
    }
    let svg = compose(&document, Appearance::Default);
    assert!(!svg.contains(r#"id="_f1""#));
}

#[test]
fn hidden_layers_are_left_out() {
    let mut document = flat_square(Effects::default());
    document.groups[0].layers[0].hidden = true;
    let svg = compose(&document, Appearance::Default);
    assert!(!svg.contains("_c0"), "{svg}");
    parse(&svg).expect("still valid");
}

#[test]
fn recolour_keeps_the_asset_silhouette() {
    let mut document = flat_square(Effects::default());
    document.groups[0].layers[0].fill = Some(Fill::Solid(Rgba::hex(0x00FF00)));
    let pixmap = rasterize(
        &parse(&compose(&document, Appearance::Default)).expect("parses"),
        128,
    )
    .expect("renders");
    assert_eq!(pixel(&pixmap, 64, 64), [0, 255, 0, 255]);
    assert_eq!(pixel(&pixmap, 30, 64), [0x20, 0x40, 0xC0, 255]);
}

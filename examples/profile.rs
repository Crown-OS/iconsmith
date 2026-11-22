use std::time::Instant;

use iconsmith::compose::compose;
use iconsmith::document::{Appearance, EffectKind, Unit};
use iconsmith::import::split;
use iconsmith::render::{parse, rasterize};
use iconsmith::style::stylize;

fn main() {
    let path = std::env::args().nth(1).expect("glyph path");
    let size: u32 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(512);
    let base = stylize(
        "camera",
        split(&std::fs::read(path).expect("read")).expect("split"),
    )
    .expect("style");
    let time = |label: &str, document: &iconsmith::document::Document| {
        let start = Instant::now();
        let svg = compose(document, Appearance::Default);
        let composed = start.elapsed();
        let tree = parse(&svg).expect("parse");
        let parsed = start.elapsed();
        rasterize(&tree, size).expect("render");
        println!(
            "{label:<22} compose {composed:>9.2?} parse {:>9.2?} render {:>9.2?}",
            parsed - composed,
            start.elapsed() - parsed
        );
    };
    time("all", &base);
    for kind in EffectKind::ALL {
        let mut only = base.clone();
        only.background.effects = Default::default();
        for group in &mut only.groups {
            for layer in &mut group.layers {
                let value = layer.effects.get(kind);
                layer.effects = Default::default();
                layer.effects.set(
                    kind,
                    if value.is_zero() {
                        Unit::new(0.5)
                    } else {
                        value
                    },
                );
            }
        }
        time(kind.label(), &only);
    }
    let mut background = base.clone();
    for group in &mut background.groups {
        for layer in &mut group.layers {
            layer.effects = Default::default();
        }
    }
    time("background only", &background);
    for kind in EffectKind::ALL {
        let mut only = background.clone();
        let value = only.background.effects.get(kind);
        only.background.effects = Default::default();
        only.background.effects.set(
            kind,
            if value.is_zero() {
                Unit::new(0.5)
            } else {
                value
            },
        );
        time(&format!("bg {}", kind.label()), &only);
    }
}

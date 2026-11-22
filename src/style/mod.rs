//! The look an imported glyph gets before anyone touches a slider: frosted
//! glass on a gently graded enclosure whose colour follows the artwork's,
//! lit from the top left, with each part floating a little higher than the
//! one below it.

mod palette;

use crate::document::{
    AssetError, Background, Document, Effects, Fill, Group, Harmony, Layer, Rgba, Shading, Unit,
};
use crate::import::{Part, Tint};

const ENCLOSURE: Effects = Effects {
    frostiness: Unit::ZERO,
    blur: Unit::ZERO,
    micro_grain: Unit::new(0.15),
    bevel_depth: Unit::ZERO,
    rim_light: Unit::new(0.55),
    occlusion_distance: Unit::new(0.45),
    refraction: Unit::ZERO,
};

/// White frosted glass, for monochrome artwork on a coloured enclosure.
const GLASS: Effects = Effects {
    frostiness: Unit::new(0.6),
    blur: Unit::ZERO,
    micro_grain: Unit::new(0.12),
    bevel_depth: Unit::new(0.45),
    rim_light: Unit::new(0.7),
    occlusion_distance: Unit::new(0.4),
    refraction: Unit::new(0.35),
};

/// Tinted glass that keeps the artwork's own colours.
const TINTED_GLASS: Effects = Effects {
    frostiness: Unit::new(0.25),
    blur: Unit::ZERO,
    micro_grain: Unit::new(0.1),
    bevel_depth: Unit::new(0.5),
    rim_light: Unit::new(0.55),
    occlusion_distance: Unit::new(0.4),
    refraction: Unit::new(0.15),
};

/// Each part above the first floats this much higher.
const DEPTH_STEP: f32 = 0.15;
const GLASS_FILL: Fill = Fill::Linear {
    from: Rgba::WHITE,
    to: Rgba::hex(0xE9EDF7),
    angle: 90.0,
};
const COLORED_ENCLOSURE: Rgba = Rgba::hex(0xF4F4F7);

pub fn stylize(name: &str, parts: Vec<Part>) -> Result<Document, AssetError> {
    let key = if is_monochrome(&parts) {
        palette::pick(name)
    } else {
        COLORED_ENCLOSURE
    };
    let mut background = Background::new(Fill::Automatic(key, Shading::DEFAULT), ENCLOSURE);
    background.harmony = Some(Harmony::DEFAULT);
    let mut document = Document::new(name, background);
    push_group(&mut document, "Glyph", parts, None)?;
    Ok(document)
}

/// Adds `parts` to `document` as a new group, styled to sit above everything
/// already there.
pub fn add_parts(
    document: &mut Document,
    group_name: &str,
    parts: Vec<Part>,
) -> Result<(), AssetError> {
    let floor = document
        .layers()
        .map(|(_, layer)| layer.effects.occlusion_distance.get())
        .fold(0.0_f32, f32::max);
    push_group(document, group_name, parts, Some(floor))
}

fn is_monochrome(parts: &[Part]) -> bool {
    parts.iter().all(|part| part.tint == Tint::Monochrome)
}

/// Each part floats [`DEPTH_STEP`] above the one before, the first one
/// step above `floor`, or at the preset's depth on an empty document.
fn push_group(
    document: &mut Document,
    group_name: &str,
    parts: Vec<Part>,
    floor: Option<f32>,
) -> Result<(), AssetError> {
    let monochrome = is_monochrome(&parts);
    let preset = if monochrome { GLASS } else { TINTED_GLASS };
    let lowest = floor.map_or(preset.occlusion_distance.get(), |floor| floor + DEPTH_STEP);
    let mut layers = Vec::with_capacity(parts.len());
    for (depth, part) in parts.into_iter().enumerate() {
        let asset = document.insert_asset(&part.name, part.source)?;
        let mut layer = Layer::new(part.name, asset);
        layer.fill = monochrome.then_some(GLASS_FILL);
        layer.effects = Effects {
            occlusion_distance: Unit::new(lowest + DEPTH_STEP * depth as f32),
            ..preset
        };
        layers.push(layer);
    }
    document.groups.push(Group::new(group_name, layers));
    document.match_artwork();
    Ok(())
}

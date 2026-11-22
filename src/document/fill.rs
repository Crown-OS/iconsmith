use serde::{Deserialize, Serialize};

use super::{Rgba, Unit};

/// Lightness and hue moves of a full-depth automatic gradient. The default
/// depth of one half lands on the reference gallery's grade: about 0.09
/// darker at the bottom with barely any hue drift.
const AUTOMATIC_LIGHTEN: f32 = 0.1;
const AUTOMATIC_DARKEN: f32 = -0.09;
const AUTOMATIC_HUE_SPREAD: f32 = 4.0;
const TOP_TO_BOTTOM: f32 = 90.0;

/// How an automatic fill grades its one colour.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shading {
    /// How far the ends move from the key colour: 0 is flat.
    pub depth: Unit,
    /// Degrees clockwise from +x; 90° runs top to bottom.
    pub angle: f32,
}

impl Shading {
    pub const DEFAULT: Self = Self {
        depth: Unit::new(0.5),
        angle: TOP_TO_BOTTOM,
    };
}

impl Default for Shading {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    Solid(Rgba),
    /// A gradient derived from one colour, lighter and slightly warmer at
    /// the top, like Icon Composer's automatic gradient. Manifests written
    /// before [`Shading`] existed name only the colour.
    Automatic(Rgba, #[serde(default)] Shading),
    /// `angle` in degrees, clockwise from +x; 90° runs top to bottom.
    Linear {
        from: Rgba,
        to: Rgba,
        angle: f32,
    },
}

impl Fill {
    /// The two gradient stops and the angle. A solid fill yields equal stops.
    pub fn stops(self) -> (Rgba, Rgba, f32) {
        match self {
            Self::Solid(color) => (color, color, TOP_TO_BOTTOM),
            Self::Automatic(color, Shading { depth, angle }) => {
                let depth = depth.get();
                let hue = AUTOMATIC_HUE_SPREAD * depth;
                (
                    color.shade(AUTOMATIC_LIGHTEN * depth, hue),
                    color.shade(AUTOMATIC_DARKEN * depth, -hue),
                    angle,
                )
            }
            Self::Linear { from, to, angle } => (from, to, angle),
        }
    }

    /// The colour a swatch shows for this fill.
    pub fn key_color(self) -> Rgba {
        match self {
            Self::Solid(color) | Self::Automatic(color, _) => color,
            Self::Linear { from, .. } => from,
        }
    }

    /// Replaces the key colour and keeps the fill kind.
    pub fn with_key_color(self, color: Rgba) -> Self {
        match self {
            Self::Solid(_) => Self::Solid(color),
            Self::Automatic(_, shading) => Self::Automatic(color, shading),
            Self::Linear { to, angle, .. } => Self::Linear {
                from: color,
                to,
                angle,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_fills_saved_without_shading_still_parse() {
        let old: Fill = ron::from_str(r##"Automatic("#475afa")"##).expect("parses");
        assert_eq!(old, Fill::Automatic(Rgba::hex(0x475AFA), Shading::DEFAULT));
        let saved = ron::to_string(&old).expect("serialises");
        assert_eq!(ron::from_str::<Fill>(&saved).ok(), Some(old));
    }

    #[test]
    fn depth_scales_the_grade_and_zero_is_flat() {
        let blue = Rgba::hex(0x475AFA);
        let grade = |depth: f32| {
            let (top, bottom, _) = Fill::Automatic(
                blue,
                Shading {
                    depth: Unit::new(depth),
                    ..Shading::DEFAULT
                },
            )
            .stops();
            top.luminance() - bottom.luminance()
        };
        assert!(grade(0.0).abs() < 0.01);
        assert!(grade(1.0) > grade(0.5) && grade(0.5) > 0.05);
    }
}

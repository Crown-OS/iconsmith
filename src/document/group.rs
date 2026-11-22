use resvg::tiny_skia::Transform;
use serde::{Deserialize, Serialize};

use super::{CANVAS, Layer, Unit};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default = "Unit::full")]
    pub opacity: Unit,
    #[serde(default)]
    pub position: Position,
    pub layers: Vec<Layer>,
}

impl Group {
    pub fn new(name: impl Into<String>, layers: Vec<Layer>) -> Self {
        Self {
            name: name.into(),
            hidden: false,
            opacity: Unit::FULL,
            position: Position::default(),
            layers,
        }
    }
}

/// Translation in canvas points plus a scale about the canvas centre.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Position {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        }
    }
}

impl Position {
    /// `self` applied after `inner`, e.g. a group's position around its layer's.
    pub fn then(self, inner: Self) -> Self {
        Self {
            x: self.x + self.scale * inner.x,
            y: self.y + self.scale * inner.y,
            scale: self.scale * inner.scale,
        }
    }

    pub fn transform(self) -> Transform {
        let centre = CANVAS / 2.0 * (1.0 - self.scale);
        Transform::from_row(
            self.scale,
            0.0,
            0.0,
            self.scale,
            centre + self.x,
            centre + self.y,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_about_the_canvas_centre() {
        let half = Position {
            scale: 0.5,
            ..Position::default()
        };
        let mut centre = [resvg::tiny_skia::Point::from_xy(CANVAS / 2.0, CANVAS / 2.0)];
        half.transform().map_points(&mut centre);
        assert_eq!((centre[0].x, centre[0].y), (CANVAS / 2.0, CANVAS / 2.0));
    }

    #[test]
    fn nesting_composes_translation_through_the_outer_scale() {
        let group = Position {
            x: 10.0,
            y: 0.0,
            scale: 2.0,
        };
        let layer = Position {
            x: 5.0,
            y: 3.0,
            scale: 0.5,
        };
        assert_eq!(
            group.then(layer),
            Position {
                x: 20.0,
                y: 6.0,
                scale: 1.0
            }
        );
    }
}

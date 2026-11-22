use std::ops::Add;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

use super::Rgba;

/// Side of the thumbnail an asset's colours are counted on.
const SAMPLE_SIDE: u32 = 48;
/// OKLCH chroma below which a pixel reads as grey, and where it fully counts as coloured.
const GREY_CHROMA: f32 = 0.03;
const FULL_CHROMA: f32 = 0.08;

/// Coverage-weighted colour sums of some artwork. Sums rather than means, so
/// the swatches of several layers add up to the swatch of the whole icon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swatch {
    coverage: f32,
    lightness: f32,
    colored: f32,
    colored_lightness: f32,
    chroma: f32,
    hue_x: f32,
    hue_y: f32,
}

impl Swatch {
    /// Counts the colours `tree` paints, weighted by how much area each covers.
    pub fn of_tree(tree: &usvg::Tree) -> Self {
        let Some(mut pixmap) = Pixmap::new(SAMPLE_SIDE, SAMPLE_SIDE) else {
            return Self::default();
        };
        let size = tree.size();
        let scale = SAMPLE_SIDE as f32 / size.width().max(size.height());
        resvg::render(
            tree,
            Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let pixel_area = 1.0 / (SAMPLE_SIDE * SAMPLE_SIDE) as f32;
        pixmap
            .pixels()
            .iter()
            .filter(|pixel| pixel.alpha() > 0)
            .map(|pixel| {
                let color = pixel.demultiply();
                let rgba = Rgba {
                    r: color.red(),
                    g: color.green(),
                    b: color.blue(),
                    a: 255,
                };
                Self::flat(rgba, pixel_area * f32::from(color.alpha()) / 255.0)
            })
            .fold(Self::default(), Add::add)
    }

    /// `color` spread over `coverage`.
    pub fn flat(color: Rgba, coverage: f32) -> Self {
        let [lightness, chroma, hue] = color.to_oklch();
        let colored =
            coverage * ((chroma - GREY_CHROMA) / (FULL_CHROMA - GREY_CHROMA)).clamp(0.0, 1.0);
        let (sin, cos) = hue.to_radians().sin_cos();
        Self {
            coverage,
            lightness: coverage * lightness,
            colored,
            colored_lightness: colored * lightness,
            chroma: colored * chroma,
            hue_x: colored * cos,
            hue_y: colored * sin,
        }
    }

    /// The same colours with every weight multiplied by `factor`, as opacity does.
    pub fn scaled(self, factor: f32) -> Self {
        Self {
            coverage: self.coverage * factor,
            lightness: self.lightness * factor,
            colored: self.colored * factor,
            colored_lightness: self.colored_lightness * factor,
            chroma: self.chroma * factor,
            hue_x: self.hue_x * factor,
            hue_y: self.hue_y * factor,
        }
    }

    pub fn coverage(self) -> f32 {
        self.coverage
    }

    /// Mean OKLab lightness of everything covered.
    pub fn lightness(self) -> f32 {
        if self.coverage > 0.0 {
            self.lightness / self.coverage
        } else {
            0.0
        }
    }

    /// The share of the covered area that has a hue at all, in `0..=1`.
    pub fn colored_share(self) -> f32 {
        if self.coverage > 0.0 {
            self.colored / self.coverage
        } else {
            0.0
        }
    }

    /// Mean OKLab lightness of the coloured area alone, untouched by white
    /// highlights or black outlines around it.
    pub fn colored_lightness(self) -> f32 {
        if self.colored > 0.0 {
            self.colored_lightness / self.colored
        } else {
            0.0
        }
    }

    /// Mean OKLCH chroma of the coloured area.
    pub fn chroma(self) -> f32 {
        if self.colored > 0.0 {
            self.chroma / self.colored
        } else {
            0.0
        }
    }

    /// The circular mean hue of the coloured area, in degrees.
    pub fn hue(self) -> f32 {
        self.hue_y.atan2(self.hue_x).to_degrees().rem_euclid(360.0)
    }

    /// How much the coloured area agrees on one hue: 1 for a single hue,
    /// near 0 for hues spread around the wheel.
    pub fn hue_focus(self) -> f32 {
        if self.colored > 0.0 {
            self.hue_x.hypot(self.hue_y) / self.colored
        } else {
            0.0
        }
    }
}

impl Add for Swatch {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            coverage: self.coverage + other.coverage,
            lightness: self.lightness + other.lightness,
            colored: self.colored + other.colored,
            colored_lightness: self.colored_lightness + other.colored_lightness,
            chroma: self.chroma + other.chroma,
            hue_x: self.hue_x + other.hue_x,
            hue_y: self.hue_y + other.hue_y,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(body: &str) -> usvg::Tree {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">{body}</svg>"#
        );
        usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("parses")
    }

    #[test]
    fn weighs_colours_by_the_area_they_cover() {
        let swatch = Swatch::of_tree(&tree(
            r##"<rect width="100" height="80" fill="#34c759"/><rect y="80" width="10" height="20" fill="#ff2d55"/>"##,
        ));
        let green = Rgba::hex(0x34C759).to_oklch()[2];
        assert!((swatch.coverage() - 0.82).abs() < 0.02);
        assert!((swatch.hue() - green).abs() < 6.0, "{}", swatch.hue());
        assert!(swatch.hue_focus() > 0.9);
    }

    #[test]
    fn greys_have_no_hue_and_rainbows_no_focus() {
        let grey = Swatch::of_tree(&tree(r##"<circle cx="50" cy="50" r="40" fill="#222"/>"##));
        assert!(grey.colored_share() < 0.01);
        let rainbow = [0xFF3B30, 0x34C759, 0x0A84FF]
            .into_iter()
            .map(|hex| Swatch::flat(Rgba::hex(hex), 0.1))
            .fold(Swatch::default(), Add::add);
        assert!(rainbow.hue_focus() < 0.4, "{}", rainbow.hue_focus());
    }
}

use resvg::usvg::{self, Node, Paint};

use crate::document::Rgba;

/// Below this chroma a colour reads as grey, black or white.
const GREY_CHROMA: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    /// Black, white or grey artwork such as a stroke icon set.
    Monochrome,
    /// Artwork with real colour; carries its most saturated colour.
    Colored(Rgba),
}

impl Tint {
    pub fn of(tree: &usvg::Tree) -> Self {
        let mut colors = Vec::new();
        collect(tree.root(), &mut colors);
        colors
            .into_iter()
            .filter(|color| color.chroma() > GREY_CHROMA)
            .max_by(|a, b| a.chroma().total_cmp(&b.chroma()))
            .map_or(Self::Monochrome, Self::Colored)
    }
}

fn collect(group: &usvg::Group, colors: &mut Vec<Rgba>) {
    for node in group.children() {
        match node {
            Node::Group(group) => collect(group, colors),
            Node::Path(path) => {
                let fill = path.fill().map(usvg::Fill::paint);
                let stroke = path.stroke().map(usvg::Stroke::paint);
                for paint in fill.into_iter().chain(stroke) {
                    push_paint(paint, colors);
                }
            }
            Node::Text(text) => collect(text.flattened(), colors),
            Node::Image(_) => {}
        }
    }
}

fn push_paint(paint: &Paint, colors: &mut Vec<Rgba>) {
    let to_rgba = |color: usvg::Color| Rgba {
        r: color.red,
        g: color.green,
        b: color.blue,
        a: 255,
    };
    match paint {
        Paint::Color(color) => colors.push(to_rgba(*color)),
        Paint::LinearGradient(gradient) => {
            colors.extend(gradient.stops().iter().map(|stop| to_rgba(stop.color())));
        }
        Paint::RadialGradient(gradient) => {
            colors.extend(gradient.stops().iter().map(|stop| to_rgba(stop.color())));
        }
        Paint::Pattern(pattern) => collect(pattern.root(), colors),
    }
}

use std::fmt::{self, Display, Write};

use resvg::tiny_skia::{Rect, Transform};

use crate::util::svg::escape_text;

/// An append-only SVG writer. Attribute values are either numbers, ids we
/// generate or colour literals, so none of them ever need escaping.
#[derive(Default)]
pub(super) struct Markup(String);

impl Markup {
    pub fn tag(&mut self, name: &str) -> Tag<'_> {
        self.0.push('<');
        self.0.push_str(name);
        Tag(&mut self.0)
    }

    pub fn close(&mut self, name: &str) {
        _ = write!(self.0, "</{name}>");
    }

    pub fn raw(&mut self, markup: &str) {
        self.0.push_str(markup);
    }

    pub fn text(&mut self, text: &str) {
        self.0.push_str(&escape_text(text));
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[must_use = "a tag is unfinished until `open` or `leaf` is called"]
pub(super) struct Tag<'a>(&'a mut String);

impl Tag<'_> {
    pub fn attr(self, name: &str, value: impl Display) -> Self {
        _ = write!(self.0, " {name}=\"{value}\"");
        self
    }

    pub fn attr_if(self, condition: bool, name: &str, value: impl Display) -> Self {
        if condition {
            self.attr(name, value)
        } else {
            self
        }
    }

    pub fn href(self, id: impl Display) -> Self {
        self.attr("xlink:href", format_args!("#{id}"))
    }

    pub fn rect(self, rect: Rect) -> Self {
        self.attr("x", Num(rect.left()))
            .attr("y", Num(rect.top()))
            .attr("width", Num(rect.width()))
            .attr("height", Num(rect.height()))
    }

    pub fn open(self) {
        self.0.push('>');
    }

    pub fn leaf(self) {
        self.0.push_str("/>");
    }
}

/// A coordinate rounded to hundredths, which is far below a pixel even at 1024 px.
#[derive(Clone, Copy)]
pub(super) struct Num(pub f32);

impl Display for Num {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rounded = (self.0 * 100.0).round() / 100.0;
        write!(formatter, "{}", rounded + 0.0)
    }
}

pub(super) struct Matrix(pub Transform);

impl Display for Matrix {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Transform {
            sx,
            ky,
            kx,
            sy,
            tx,
            ty,
        } = self.0;
        write!(
            formatter,
            "matrix({} {} {} {} {} {})",
            Num(sx),
            Num(ky),
            Num(kx),
            Num(sy),
            Num(tx),
            Num(ty)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_tags_and_trims_numbers() {
        let mut markup = Markup::default();
        markup
            .tag("rect")
            .attr("width", Num(1.0 / 3.0))
            .attr_if(false, "fill", "red")
            .attr("x", Num(-0.001))
            .leaf();
        assert_eq!(markup.as_str(), r#"<rect width="0.33" x="0"/>"#);
    }
}

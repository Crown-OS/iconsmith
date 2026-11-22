/// Everything between the root `<svg …>` start tag and `</svg>`.
pub fn inner_markup(svg: &str) -> &str {
    let start = svg.find('>').map_or(0, |index| index + 1);
    let end = svg.rfind("</svg>").unwrap_or(start);
    svg.get(start..end).unwrap_or_default()
}

/// Escapes text for use inside an XML element.
pub fn escape_text(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains(['&', '<', '>']) {
        return text.into();
    }
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_the_root_element() {
        assert_eq!(inner_markup(r#"<svg a="1"><g/></svg>"#), "<g/>");
        assert_eq!(inner_markup(r#"<svg a="1"/>"#), "");
    }

    #[test]
    fn escapes_only_when_needed() {
        assert!(matches!(
            escape_text("Photos"),
            std::borrow::Cow::Borrowed(_)
        ));
        assert_eq!(escape_text("A & <B>"), "A &amp; &lt;B&gt;");
    }
}

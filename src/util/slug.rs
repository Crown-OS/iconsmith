/// Lowercase ASCII letters, digits and single dashes. Returns an empty string
/// when `text` has no usable characters.
pub fn slugify(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let trimmed = slug.trim_end_matches('-').len();
    slug.truncate(trimmed);
    slug
}

pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_punctuation_into_single_dashes() {
        assert_eq!(slugify("  Photos — Petal #2 "), "photos-petal-2");
        assert_eq!(slugify("***"), "");
        assert!(is_slug("petal-2"));
        assert!(!is_slug("-petal"));
        assert!(!is_slug("Petal"));
    }
}

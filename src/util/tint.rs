use crownui::kit::Theme;
use crownui::prelude::{Color, IntoProp, Signal, bind};

/// A colour property bound to one slot of `theme`, following it as it changes.
pub fn tint(
    theme: Signal<Theme>,
    pick: impl Fn(&Theme) -> Color + 'static,
) -> impl IntoProp<Color> {
    bind(move |runtime| theme.with(runtime, &pick))
}

/// `color` with its translucency, `1 - alpha`, multiplied by `factor`.
pub fn with_translucency_factor(color: Color, factor: f32) -> Color {
    Color {
        a: 1.0 - (1.0 - color.a) * factor,
        ..color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_translucency_moves_alpha_halfway_to_opaque() {
        let chrome = with_translucency_factor(Color::new(0.1, 0.2, 0.3, 0.8), 0.5);
        assert_eq!((chrome.r, chrome.g, chrome.b), (0.1, 0.2, 0.3));
        assert!((chrome.a - 0.9).abs() < f32::EPSILON);
    }
}

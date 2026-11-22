//! The window's frame as frosted glass: the compositor blurs the desktop
//! behind the window, and the sidebar colour the frame is painted in lets
//! that blur show through.

use crownui::kit::{SidebarColors, Theme, provide_theme, use_theme};
use crownui::prelude::{Color, Cx, Material, MaterialBlur, Runtime, Signal, TRANSPARENT};

const CHROME_OPACITY: f32 = 0.72;

/// One shape over the whole window, which the compositor can blur and cut
/// with the window's own corners.
pub const FROSTED: Material = Material {
    corner_radius: 0.0,
    border_width: 0.0,
    blur: Some(MaterialBlur {
        radius: 32.0,
        tint: TRANSPARENT,
        saturation: 1.6,
    }),
    shadow: None,
};

/// Provides the desktop theme with a translucent sidebar colour to
/// everything built after it in the calling component, following the desktop
/// theme as it changes.
pub fn provide_frosted_theme(cx: &mut Cx) -> Signal<Theme> {
    let desktop = use_theme(cx);
    let frosted = move |runtime: &mut Runtime| desktop.with(runtime, frost);
    let first = cx.untrack(frosted);
    let theme = provide_theme(cx, first);
    cx.effect(move |runtime| {
        let next = frosted(runtime);
        if theme.with_untracked(runtime, |current| *current != next) {
            theme.set(runtime, next);
        }
    });
    theme
}

fn frost(theme: &Theme) -> Theme {
    Theme {
        sidebar: SidebarColors {
            bg: Color {
                a: CHROME_OPACITY,
                ..theme.sidebar.bg
            },
            ..theme.sidebar
        },
        ..*theme
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sidebar_colour_turns_translucent() {
        for desktop in [Theme::light(), Theme::dark()] {
            let frosted = frost(&desktop);
            assert!((frosted.sidebar.bg.a - CHROME_OPACITY).abs() < f32::EPSILON);
            assert_eq!(
                (
                    frosted.sidebar.bg.r,
                    frosted.sidebar.bg.g,
                    frosted.sidebar.bg.b
                ),
                (
                    desktop.sidebar.bg.r,
                    desktop.sidebar.bg.g,
                    desktop.sidebar.bg.b
                )
            );
            assert_eq!(frosted.surface, desktop.surface);
        }
    }
}

/// How large the canvas draws the icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zoom {
    #[default]
    Fit,
    Half,
    Actual,
}

/// Share of the shorter canvas side the icon takes when fitted.
const FIT_SHARE: f32 = 0.84;
const CANVAS_UNITS: f32 = 1024.0;

impl Zoom {
    pub const ALL: [Self; 3] = [Self::Fit, Self::Half, Self::Actual];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fit => "Fit",
            Self::Half => "50%",
            Self::Actual => "100%",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|zoom| *zoom == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// The icon's side in logical pixels on a canvas of `width` × `height`.
    pub fn side(self, width: f32, height: f32) -> f32 {
        match self {
            Self::Fit => width.min(height) * FIT_SHARE,
            Self::Half => CANVAS_UNITS / 2.0,
            Self::Actual => CANVAS_UNITS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_follows_the_shorter_side_and_the_others_are_fixed() {
        assert_eq!(Zoom::Fit.side(1000.0, 500.0), 420.0);
        assert_eq!(Zoom::Half.side(10.0, 10.0), 512.0);
        assert_eq!(Zoom::Actual.side(10.0, 10.0), 1024.0);
    }

    #[test]
    fn indices_round_trip_and_unknown_ones_fall_back_to_fit() {
        for zoom in Zoom::ALL {
            assert_eq!(Zoom::from_index(zoom.index()), zoom);
        }
        assert_eq!(Zoom::from_index(9), Zoom::Fit);
    }
}

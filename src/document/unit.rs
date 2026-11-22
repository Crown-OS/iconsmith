use serde::{Deserialize, Serialize};

/// A value in `0.0..=1.0`. Out-of-range and NaN inputs are clamped on the way
/// in, so an `icon.ron` edited by hand can never hold an impossible strength.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(from = "f32", into = "f32")]
pub struct Unit(f32);

impl Unit {
    pub const ZERO: Self = Self(0.0);
    pub const FULL: Self = Self(1.0);

    pub const fn new(value: f32) -> Self {
        if value.is_nan() {
            Self::ZERO
        } else {
            Self(value.clamp(0.0, 1.0))
        }
    }

    pub const fn full() -> Self {
        Self::FULL
    }

    pub const fn get(self) -> f32 {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0 <= f32::EPSILON
    }

    pub fn is_full(self) -> bool {
        self.0 >= 1.0 - f32::EPSILON
    }
}

impl From<f32> for Unit {
    fn from(value: f32) -> Self {
        Self::new(value)
    }
}

impl From<Unit> for f32 {
    fn from(unit: Unit) -> Self {
        unit.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_out_of_range_values() {
        assert_eq!(Unit::new(1.5), Unit::FULL);
        assert_eq!(Unit::new(-0.2), Unit::ZERO);
        assert_eq!(Unit::new(f32::NAN), Unit::ZERO);
        assert_eq!(Unit::new(0.25).get(), 0.25);
    }
}

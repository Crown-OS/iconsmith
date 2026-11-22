use serde::{Deserialize, Serialize};

use super::Unit;

/// Material strengths of one layer. Zero turns an effect off entirely, and the
/// compositor then emits no filter primitives for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub frostiness: Unit,
    pub blur: Unit,
    pub micro_grain: Unit,
    pub bevel_depth: Unit,
    pub rim_light: Unit,
    pub occlusion_distance: Unit,
    pub refraction: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectKind {
    Frostiness,
    Blur,
    MicroGrain,
    BevelDepth,
    RimLight,
    OcclusionDistance,
    Refraction,
}

impl EffectKind {
    pub const ALL: [Self; 7] = [
        Self::Frostiness,
        Self::Blur,
        Self::MicroGrain,
        Self::BevelDepth,
        Self::RimLight,
        Self::OcclusionDistance,
        Self::Refraction,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Frostiness => "Frostiness",
            Self::Blur => "Blur",
            Self::MicroGrain => "Micro Grain",
            Self::BevelDepth => "Bevel Depth",
            Self::RimLight => "Rim Light",
            Self::OcclusionDistance => "Occlusion Distance",
            Self::Refraction => "Refraction",
        }
    }

    /// Frost and refraction bend what is *behind* a layer, so the icon's
    /// background has nothing to apply them to.
    pub const fn needs_backdrop(self) -> bool {
        matches!(self, Self::Frostiness | Self::Refraction)
    }
}

impl Effects {
    pub fn get(&self, kind: EffectKind) -> Unit {
        match kind {
            EffectKind::Frostiness => self.frostiness,
            EffectKind::Blur => self.blur,
            EffectKind::MicroGrain => self.micro_grain,
            EffectKind::BevelDepth => self.bevel_depth,
            EffectKind::RimLight => self.rim_light,
            EffectKind::OcclusionDistance => self.occlusion_distance,
            EffectKind::Refraction => self.refraction,
        }
    }

    pub fn set(&mut self, kind: EffectKind, value: Unit) {
        let slot = match kind {
            EffectKind::Frostiness => &mut self.frostiness,
            EffectKind::Blur => &mut self.blur,
            EffectKind::MicroGrain => &mut self.micro_grain,
            EffectKind::BevelDepth => &mut self.bevel_depth,
            EffectKind::RimLight => &mut self.rim_light,
            EffectKind::OcclusionDistance => &mut self.occlusion_distance,
            EffectKind::Refraction => &mut self.refraction,
        };
        *slot = value;
    }

    pub fn samples_backdrop(&self) -> bool {
        !self.frostiness.is_zero() || !self.refraction.is_zero()
    }
}

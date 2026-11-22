use std::time::Duration;

/// How long one draft may paint. A few paint at once, so one still lands
/// every frame; any longer and the gap between input and picture shows.
const DRAFT_BUDGET: Duration = Duration::from_millis(24);
/// Below this a draft is too soft to judge an edit by.
const MIN_DRAFT_PIXELS: u32 = 96;
/// Until a paint has been timed, previews above this are drafted at half size.
const UNMEASURED_LIMIT: u32 = 512;

/// Learns from timed paints how large a draft fits [`DRAFT_BUDGET`].
#[derive(Default)]
pub struct Pace {
    affordable: Option<u32>,
}

impl Pace {
    /// Paint time grows at least with the side, so scaling by the square root
    /// of the overshoot converges on the budget without oscillating.
    pub fn record(&mut self, side: u32, took: Duration) {
        let overshoot = DRAFT_BUDGET.as_secs_f64() / took.as_secs_f64().max(f64::EPSILON);
        self.affordable = Some((f64::from(side) * overshoot.sqrt()).round() as u32);
    }

    /// The side to draft a `pixels` preview at; `pixels` itself when it fits.
    pub fn draft_side(&self, pixels: u32) -> u32 {
        match self.affordable {
            None if pixels > UNMEASURED_LIMIT => pixels / 2,
            None => pixels,
            Some(affordable) => affordable.clamp(MIN_DRAFT_PIXELS.min(pixels), pixels),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmeasured_previews_draft_at_half_size_only_when_large() {
        let pace = Pace::default();
        assert_eq!(pace.draft_side(800), 400);
        assert_eq!(pace.draft_side(256), 256);
    }

    #[test]
    fn slow_paints_shrink_the_draft_and_fast_ones_paint_sharp() {
        let mut pace = Pace::default();
        pace.record(400, DRAFT_BUDGET * 4);
        assert_eq!(pace.draft_side(800), 200);
        pace.record(200, DRAFT_BUDGET / 16);
        assert_eq!(pace.draft_side(600), 600);
    }

    #[test]
    fn drafts_never_drop_below_the_floor_or_exceed_the_preview() {
        let mut pace = Pace::default();
        pace.record(100, DRAFT_BUDGET * 100);
        assert_eq!(pace.draft_side(800), MIN_DRAFT_PIXELS);
        assert_eq!(pace.draft_side(64), 64);
    }
}

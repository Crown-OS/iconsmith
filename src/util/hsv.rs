/// `[r, g, b]` in `0..=1` to `[hue°, saturation, value]`.
pub fn from_rgb([r, g, b]: [f32; 3]) -> [f32; 3] {
    let max = r.max(g).max(b);
    let chroma = max - r.min(g).min(b);
    let hue = if chroma <= f32::EPSILON {
        0.0
    } else if max == r {
        60.0 * ((g - b) / chroma).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / chroma + 2.0)
    } else {
        60.0 * ((r - g) / chroma + 4.0)
    };
    let saturation = if max <= f32::EPSILON {
        0.0
    } else {
        chroma / max
    };
    [hue, saturation, max]
}

pub fn to_rgb([hue, saturation, value]: [f32; 3]) -> [f32; 3] {
    let channel = |offset: f32| {
        let k = (offset + hue.rem_euclid(360.0) / 60.0).rem_euclid(6.0);
        value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [channel(5.0), channel(3.0), channel(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for rgb in [
            [1.0, 0.0, 0.0],
            [0.28, 0.35, 0.98],
            [0.5, 0.5, 0.5],
            [0.0, 0.0, 0.0],
        ] {
            let back = to_rgb(from_rgb(rgb));
            for (a, b) in rgb.iter().zip(back) {
                assert!((a - b).abs() < 1e-4, "{rgb:?} -> {back:?}");
            }
        }
    }
}

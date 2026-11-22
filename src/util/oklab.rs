//! Björn Ottosson's OKLab: lightness and hue that match perception, so a
//! derived colour keeps its apparent brightness when its hue moves.

/// `[lightness, chroma, hue°]`.
pub type Lch = [f32; 3];

const GAMUT_STEPS: u8 = 12;

fn to_linear(channel: f32) -> f32 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(channel: f32) -> f32 {
    if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}

/// Encoded sRGB in `0..=1` to `[L, a, b]`.
pub fn from_rgb(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// `[L, a, b]` to encoded sRGB, unclamped so callers can test the gamut.
pub fn to_rgb([lightness, a, b]: [f32; 3]) -> [f32; 3] {
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(from_linear)
}

pub fn to_lch([lightness, a, b]: [f32; 3]) -> Lch {
    [
        lightness,
        a.hypot(b),
        b.atan2(a).to_degrees().rem_euclid(360.0),
    ]
}

pub fn from_lch([lightness, chroma, hue]: Lch) -> [f32; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    [lightness, chroma * cos, chroma * sin]
}

/// The colour at `lch`, losing only as much chroma as sRGB forces it to.
pub fn fit_to_srgb(lch: Lch) -> [f32; 3] {
    let inside = |chroma: f32| {
        to_rgb(from_lch([lch[0], chroma, lch[2]]))
            .iter()
            .all(|channel| (-1e-4..=1.0 + 1e-4).contains(channel))
    };
    if inside(lch[1]) {
        return to_rgb(from_lch(lch));
    }
    let (mut low, mut high) = (0.0, lch[1]);
    for _ in 0..GAMUT_STEPS {
        let middle = (low + high) / 2.0;
        if inside(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    to_rgb(from_lch([lch[0], low, lch[2]])).map(|channel| channel.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_knows_white() {
        let [lightness, a, b] = from_rgb([1.0, 1.0, 1.0]);
        assert!((lightness - 1.0).abs() < 1e-3 && a.abs() < 1e-3 && b.abs() < 1e-3);
        let orange = [1.0, 0.345, 0.0];
        let back = to_rgb(from_lch(to_lch(from_rgb(orange))));
        assert!(orange.iter().zip(back).all(|(x, y)| (x - y).abs() < 1e-3));
    }

    #[test]
    fn out_of_gamut_colours_keep_lightness_and_hue() {
        let wanted = [0.9, 0.4, 145.0];
        let fitted = to_lch(from_rgb(fit_to_srgb(wanted)));
        assert!((fitted[0] - wanted[0]).abs() < 0.01);
        assert!((fitted[2] - wanted[2]).abs() < 2.0);
        assert!(fitted[1] < wanted[1]);
    }
}

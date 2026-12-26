//! Finds an accent colour in a picture. Works in OKLab, where equal steps look
//! equally large.

const HUES: usize = 24;
/// A picture with less colour than this on average counts as colourless.
const COLOURLESS: f32 = 0.012;

type Rgb = [u8; 3];

#[derive(Clone, Copy)]
struct Lab {
    l: f32,
    a: f32,
    b: f32,
}

fn to_linear(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub fn luminance([r, g, b]: Rgb) -> f32 {
    0.2126 * to_linear(r) + 0.7152 * to_linear(g) + 0.0722 * to_linear(b)
}

fn from_linear(value: f32) -> u8 {
    let value = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}

fn to_lab(color: Rgb) -> Lab {
    let [r, g, b] = color.map(to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    Lab {
        l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    }
}

fn to_linear_rgb(Lab { l, a, b }: Lab) -> [f32; 3] {
    let long = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let medium = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let short = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_94 * short,
        -1.268_438 * long + 2.609_757_4 * medium - 0.341_319_38 * short,
        -0.004_196_086_3 * long - 0.703_418_6 * medium + 1.707_614_7 * short,
    ]
}

/// The most prominent hue among the pixels, as a colour that works as an
/// accent. `None` when the picture is practically black and white.
pub fn accent(pixels: impl Iterator<Item = Rgb>) -> Option<String> {
    // Weight, a and b per hue.
    let mut hues = [[0f32; 3]; HUES];
    let mut count = 0f32;
    let mut colour = 0f32;
    for pixel in pixels {
        let Lab { l, a, b } = to_lab(pixel);
        let chroma = a.hypot(b);
        count += 1.0;
        colour += chroma;
        // Vivid pixels count most; nearly black and white ones hardly at all.
        let weight = chroma * chroma * (1.0 - (2.0 * l - 1.1).abs()).max(0.05);
        let turn = b.atan2(a) / std::f32::consts::TAU;
        let hue = (turn.rem_euclid(1.0) * HUES as f32) as usize % HUES;
        for (sum, value) in hues[hue].iter_mut().zip([1.0, a, b]) {
            *sum += weight * value;
        }
    }
    if count == 0.0 || colour / count < COLOURLESS {
        return None;
    }
    // Neighbours are included so that a hue on a boundary is not split in two.
    let around = |hue: usize| {
        let mut total = [0f32; 3];
        for other in [hue + HUES - 1, hue, hue + 1] {
            for (sum, value) in total.iter_mut().zip(hues[other % HUES]) {
                *sum += value;
            }
        }
        total
    };
    let [weight, a, b] = (0..HUES)
        .map(around)
        .max_by(|one, other| one[0].total_cmp(&other[0]))?;
    let (a, b) = (a / weight, b / weight);
    let chroma = a.hypot(b);
    (chroma > 0.0).then(|| hex(at_accent_strength(a / chroma, b / chroma, chroma)))
}

/// Keeps the hue but makes it bright and vivid enough, within what a screen can
/// show.
fn at_accent_strength(a: f32, b: f32, chroma: f32) -> Rgb {
    let mut chroma = chroma.clamp(0.1, 0.16);
    loop {
        let rgb = to_linear_rgb(Lab {
            l: 0.72,
            a: a * chroma,
            b: b * chroma,
        });
        if chroma < 0.02 || rgb.iter().all(|value| (0.0..=1.0).contains(value)) {
            return rgb.map(from_linear);
        }
        chroma -= 0.005;
    }
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(hex: &str) -> Rgb {
        [1, 3, 5].map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
    }

    fn degrees(color: Rgb) -> f32 {
        let Lab { a, b, .. } = to_lab(color);
        b.atan2(a).to_degrees().rem_euclid(360.0)
    }

    #[test]
    fn finds_the_prominent_hue_whatever_surrounds_it() {
        // A mostly dark picture with a teal subject and a little red.
        let picture = std::iter::repeat_n([12, 12, 14], 700)
            .chain(std::iter::repeat_n([20, 140, 130], 250))
            .chain(std::iter::repeat_n([170, 40, 40], 50));
        let found = parse(&accent(picture).unwrap());
        assert!((degrees(found) - degrees([20, 140, 130])).abs() < 8.0);
        let lightness = to_lab(found).l;
        assert!((0.7..0.74).contains(&lightness), "{lightness}");
    }

    #[test]
    fn a_hue_beside_the_wrap_around_is_not_split() {
        let pinks = (0..200).map(|i| [230, 90, if i % 2 == 0 { 135 } else { 150 }]);
        let found = parse(&accent(pinks).unwrap());
        assert!(found[0] > found[1] && found[2] > found[1]);
    }

    #[test]
    fn black_and_white_pictures_have_no_accent() {
        assert_eq!(accent((0..=255).map(|v| [v, v, v])), None);
        assert_eq!(accent(std::iter::empty()), None);
    }

    #[test]
    fn conversions_round_trip() {
        for color in [[167, 139, 250], [0, 0, 0], [255, 255, 255], [10, 200, 90]] {
            assert_eq!(to_linear_rgb(to_lab(color)).map(from_linear), color);
        }
    }
}

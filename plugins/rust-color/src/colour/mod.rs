//! Colour maths without a Windows call: the spaces people write colours in, their texts, shades, and contrast.
mod contrast;
mod format;
mod names;
mod parse;
mod shades;

pub use contrast::{Level, level, ratio, ratio_text};
pub use format::{FORMATS, Format};
pub use names::nearest;
pub use parse::parse;
pub use shades::{SHADES, Tone, shades};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

pub const WHITE: Rgb = Rgb::from_hex(0xFFFFFF);
pub const BLACK: Rgb = Rgb::from_hex(0);

impl Rgb {
    /// From 0xRRGGBB; higher bits are dropped.
    pub const fn from_hex(v: u32) -> Self {
        Rgb { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 }
    }
    pub const fn hex(self) -> u32 {
        (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }
    /// The 0x00BBGGRR of GDI.
    pub const fn colorref(self) -> u32 {
        (self.b as u32) << 16 | (self.g as u32) << 8 | self.r as u32
    }
    pub const fn from_colorref(v: u32) -> Self {
        Rgb { r: v as u8, g: (v >> 8) as u8, b: (v >> 16) as u8 }
    }
    fn unit(self) -> [f64; 3] {
        [self.r, self.g, self.b].map(|v| v as f64 / 255.0)
    }
    /// From 0..1 each; anything outside is cut off.
    fn from_unit(v: [f64; 3]) -> Self {
        let [r, g, b] = v.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Rgb { r, g, b }
    }
}

/// Hue in degrees 0..360 (0 for greys), then chroma, the largest and the smallest channel, all 0..1.
fn hue(c: Rgb) -> (f64, f64, f64, f64) {
    let [r, g, b] = c.unit();
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, d, max, min)
}

/// The colour of a hue with chroma `c`, `m` added to every channel.
fn from_hue(h: f64, c: f64, m: f64) -> Rgb {
    let h = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let v = match h as u32 {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    Rgb::from_unit(v.map(|v| v + m))
}

/// Hue 0..360, saturation and lightness 0..1.
pub fn hsl(c: Rgb) -> [f64; 3] {
    let (h, d, max, min) = hue(c);
    let l = (max + min) / 2.0;
    [h, if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) }, l]
}

pub fn from_hsl([h, s, l]: [f64; 3]) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    from_hue(h, c, l - c / 2.0)
}

/// Hue 0..360, saturation and value 0..1.
pub fn hsv(c: Rgb) -> [f64; 3] {
    let (h, d, max, _) = hue(c);
    [h, if max == 0.0 { 0.0 } else { d / max }, max]
}

pub fn from_hsv([h, s, v]: [f64; 3]) -> Rgb {
    from_hue(h, v * s, v - v * s)
}

/// The plain formula, 0..1 each: no ink profile, so a printer mixes other values.
pub fn cmyk(c: Rgb) -> [f64; 4] {
    let u = c.unit();
    let max = u[0].max(u[1]).max(u[2]);
    if max == 0.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let [c, m, y] = u.map(|v| (max - v) / max);
    [c, m, y, 1.0 - max]
}

pub fn from_cmyk([c, m, y, k]: [f64; 4]) -> Rgb {
    Rgb::from_unit([c, m, y].map(|v| (1.0 - v) * (1.0 - k)))
}

fn linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn gamma(v: f64) -> f64 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Oklab (Björn Ottosson): L 0..1, a and b around 0.
pub fn oklab(c: Rgb) -> [f64; 3] {
    let [r, g, b] = c.unit().map(linear);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// Linear light; outside 0..1 when no screen can show it.
fn lab_linear([l, a, b]: [f64; 3]) -> [f64; 3] {
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.7076147010 * z,
    ]
}

/// Lightness 0..1, chroma 0.. about 0.32, hue 0..360 (0 for greys).
pub fn oklch(c: Rgb) -> [f64; 3] {
    let [l, a, b] = oklab(c);
    let chroma = a.hypot(b);
    if chroma < 0.0002 { [l, 0.0, 0.0] } else { [l, chroma, b.atan2(a).to_degrees().rem_euclid(360.0)] }
}

/// Colours that do not exist on a screen lose chroma until they do; lightness and hue stay.
pub fn from_oklch([l, c, h]: [f64; 3]) -> Rgb {
    let (sin, cos) = h.to_radians().sin_cos();
    let at = |c: f64| lab_linear([l, c * cos, c * sin]);
    let fits = |v: [f64; 3]| v.iter().all(|v| (-0.0001..=1.0001).contains(v));
    let mut rgb = at(c);
    if !fits(rgb) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if fits(at(mid)) { lo = mid } else { hi = mid }
        }
        rgb = at(lo);
    }
    Rgb::from_unit(rgb.map(|v| gamma(v.clamp(0.0, 1.0))))
}

#[cfg(test)]
pub(crate) fn samples() -> impl Iterator<Item = Rgb> {
    // 18 steps a channel with both ends, then every grey
    let axis = || (0..=255u32).step_by(15);
    axis().flat_map(move |r| axis().flat_map(move |g| axis().map(move |b| Rgb::from_hex(r << 16 | g << 8 | b)))).chain((0..=255).map(|v| Rgb { r: v, g: v, b: v }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: &[f64], b: &[f64], by: f64) {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by), "{a:?} is not {b:?}");
    }

    #[test]
    fn every_space_there_and_back() {
        for c in samples() {
            assert_eq!(from_hsl(hsl(c)), c, "hsl");
            assert_eq!(from_hsv(hsv(c)), c, "hsv");
            assert_eq!(from_cmyk(cmyk(c)), c, "cmyk");
            assert_eq!(from_oklch(oklch(c)), c, "oklch");
            assert_eq!(Rgb::from_colorref(c.colorref()), c);
            assert_eq!(Rgb::from_hex(c.hex()), c);
        }
    }

    #[test]
    fn known_values() {
        let c = Rgb::from_hex(0x3366CC);
        near(&hsl(c), &[220.0, 0.6, 0.5], 1e-9);
        near(&hsv(c), &[220.0, 0.75, 0.8], 1e-9);
        near(&cmyk(c), &[0.75, 0.5, 0.0, 0.2], 1e-9);
        assert_eq!(c.colorref(), 0xCC6633);
        // the values browsers give
        near(&oklch(Rgb::from_hex(0xFF0000)), &[0.62796, 0.25768, 29.234], 0.001);
        near(&oklch(Rgb::from_hex(0x0000FF)), &[0.45201, 0.31321, 264.052], 0.001);
        near(&oklch(WHITE), &[1.0, 0.0, 0.0], 0.001);
        assert_eq!(oklch(BLACK), [0.0, 0.0, 0.0]);
        near(&hsl(Rgb::from_hex(0xFF00FF)), &[300.0, 1.0, 0.5], 1e-9);
        near(&hsl(Rgb::from_hex(0xFF0010)), &[356.235, 1.0, 0.5], 0.01);
        assert_eq!(cmyk(BLACK), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_colour_no_screen_has_keeps_its_lightness_and_hue() {
        let c = oklch(from_oklch([0.7, 0.4, 150.0]));
        near(&c[..1], &[0.7], 0.01);
        near(&c[2..], &[150.0], 1.5);
        assert_eq!(from_oklch([1.0, 0.3, 20.0]), WHITE);
        assert_eq!(from_oklch([0.0, 0.3, 20.0]), BLACK);
    }
}

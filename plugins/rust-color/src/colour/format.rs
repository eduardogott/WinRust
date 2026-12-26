//! The texts of a colour, one per format. Numbers get only as many digits as it takes to come back to the same colour.
use super::{Rgb, cmyk, from_cmyk, from_hsl, from_hsv, from_oklch, hsl, hsv, names, oklch};
use winrust_common::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Hex,
    HexBare,
    Rgb,
    CssRgb,
    Hsl,
    Hsv,
    Cmyk,
    Oklch,
    Code,
    ColorRef,
    Name,
}

pub const FORMATS: [Format; 11] = [
    Format::Hex, Format::HexBare, Format::Rgb, Format::CssRgb, Format::Hsl, Format::Hsv, Format::Cmyk, Format::Oklch,
    Format::Code, Format::ColorRef, Format::Name,
];

/// `v` with at most `digits` decimals and no zeros at the end.
fn num(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.into() }
}

/// The value `num` writes.
fn cut(v: f64, digits: usize) -> f64 {
    let p = 10f64.powi(digits as i32);
    (v * p).round() / p
}

/// The fewest decimals with which `back` still gives `c`; `most` when none does.
fn digits(c: Rgb, most: usize, back: impl Fn(usize) -> Rgb) -> usize {
    (0..most).find(|&d| back(d) == c).unwrap_or(most)
}

fn hue_text(c: Rgb, name: &str, [h, a, b]: [f64; 3], back: fn([f64; 3]) -> Rgb) -> String {
    let (a, b) = (a * 100.0, b * 100.0);
    let d = digits(c, 2, |d| back([cut(h, d), cut(a, d) / 100.0, cut(b, d) / 100.0]));
    format!("{name}({}, {}%, {}%)", num(h, d), num(a, d), num(b, d))
}

fn cmyk_text(c: Rgb) -> String {
    let v = cmyk(c).map(|v| v * 100.0);
    let d = digits(c, 2, |d| from_cmyk(v.map(|v| cut(v, d) / 100.0)));
    let [c, m, y, k] = v.map(|v| num(v, d));
    format!("cmyk({c}%, {m}%, {y}%, {k}%)")
}

fn oklch_text(c: Rgb) -> String {
    let [l, chroma, h] = oklch(c);
    // the three need different precision: percent, about 0..0.4, degrees
    let d = 1 + digits(c, 2, |d| from_oklch([cut(l * 100.0, d + 1) / 100.0, cut(chroma, d + 3), cut(h, d + 1)]));
    format!("oklch({}% {} {})", num(l * 100.0, d), num(chroma, d + 2), num(h, d))
}

impl Format {
    /// In the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Format::Hex => "hex",
            Format::HexBare => "hex-bare",
            Format::Rgb => "rgb",
            Format::CssRgb => "css",
            Format::Hsl => "hsl",
            Format::Hsv => "hsv",
            Format::Cmyk => "cmyk",
            Format::Oklch => "oklch",
            Format::Code => "0x",
            Format::ColorRef => "colorref",
            Format::Name => "name",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        FORMATS.into_iter().find(|f| f.id() == s.trim())
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Hex => "HEX",
            Format::HexBare => t!("HEX без #", "HEX without #", ja: "HEX（# なし）", pt: "HEX sem #", zh: "HEX（无 #）", cs: "HEX bez #", es: "HEX sin #", de: "HEX ohne #", fr: "HEX sans #", tr: "# olmadan HEX", tw: "HEX（無 #）", ko: "HEX(# 제외)", uk: "HEX без #"),
            Format::Rgb => "RGB",
            Format::CssRgb => "CSS rgb()",
            Format::Hsl => "HSL",
            Format::Hsv => "HSV",
            Format::Cmyk => t!("CMYK (без профиля)", "CMYK (no profile)", ja: "CMYK（プロファイルなし）", pt: "CMYK (sem perfil)", zh: "CMYK（无配置文件）", cs: "CMYK (bez profilu)", es: "CMYK (sin perfil)", de: "CMYK (ohne Profil)", fr: "CMYK (sans profil)", tr: "CMYK (profilsiz)", tw: "CMYK（無設定檔）", ko: "CMYK(프로필 없음)", uk: "CMYK (без профілю)"),
            Format::Oklch => "OKLCH",
            Format::Code => "Rust / C",
            Format::ColorRef => "COLORREF",
            Format::Name => t!("Имя в CSS", "CSS name", ja: "CSS 名", pt: "Nome CSS", zh: "CSS 名称", cs: "Název CSS", es: "Nombre CSS", de: "CSS-Name", fr: "Nom CSS", tr: "CSS adı", tw: "CSS 名稱", ko: "CSS 이름", uk: "Назва в CSS"),
        }
    }

    /// The text to copy.
    pub fn text(self, c: Rgb) -> String {
        match self {
            Format::Hex => format!("#{:06X}", c.hex()),
            Format::HexBare => format!("{:06x}", c.hex()),
            Format::Rgb => format!("{}, {}, {}", c.r, c.g, c.b),
            Format::CssRgb => format!("rgb({}, {}, {})", c.r, c.g, c.b),
            Format::Hsl => hue_text(c, "hsl", hsl(c), from_hsl),
            Format::Hsv => hue_text(c, "hsv", hsv(c), from_hsv),
            Format::Cmyk => cmyk_text(c),
            Format::Oklch => oklch_text(c),
            Format::Code => format!("0x{:06X}", c.hex()),
            Format::ColorRef => c.colorref().to_string(),
            Format::Name => names::nearest(c).0.to_string(),
        }
    }

    /// The text to show: a name that only comes near says so.
    pub fn shown(self, c: Rgb) -> String {
        match (self, names::nearest(c)) {
            (Format::Name, (name, false)) => format!("≈ {name}"),
            _ => self.text(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BLACK, WHITE, parse, samples};
    use super::*;

    #[test]
    fn known_texts() {
        let c = Rgb::from_hex(0x3366CC);
        let texts = FORMATS.map(|f| f.text(c));
        assert_eq!(texts, [
            "#3366CC", "3366cc", "51, 102, 204", "rgb(51, 102, 204)", "hsl(220, 60%, 50%)", "hsv(220, 75%, 80%)",
            "cmyk(75%, 50%, 0%, 20%)", "oklch(53.2% 0.168 262.3)", "0x3366CC", "13395507", "royalblue",
        ]);
        assert_eq!(Format::Name.shown(c), "≈ royalblue");
        assert_eq!(Format::Name.shown(WHITE), "white");
        assert_eq!(Format::Oklch.text(WHITE), "oklch(100% 0 0)");
        assert_eq!(Format::Oklch.text(BLACK), "oklch(0% 0 0)");
        assert_eq!(Format::Hsl.text(WHITE), "hsl(0, 0%, 100%)");
        assert_eq!(Format::Cmyk.text(BLACK), "cmyk(0%, 0%, 0%, 100%)");
        assert_eq!(Format::ColorRef.text(Rgb::from_hex(0xFF0000)), "255");
    }

    #[test]
    fn every_copied_text_is_read_back_as_the_same_colour() {
        for c in samples() {
            for f in FORMATS {
                match f {
                    Format::Name => {}
                    // a short decimal could as well be a HEX or a grey: it needs its name
                    Format::ColorRef => assert_eq!(parse(&format!("colorref {}", f.text(c))), Some(c)),
                    _ => assert_eq!(parse(&f.text(c)), Some(c), "{f:?} {}", f.text(c)),
                }
            }
        }
    }

    #[test]
    fn ids_are_read_back() {
        for f in FORMATS {
            assert_eq!(Format::from_id(f.id()), Some(f));
            assert!(!f.label().is_empty());
        }
        assert_eq!(Format::from_id("nope"), None);
    }

    #[test]
    fn numbers_have_no_empty_decimals() {
        assert_eq!((num(12.0, 1), num(12.30, 2), num(-0.001, 1), num(100.0, 0)), ("12".into(), "12.3".into(), "0".into(), "100".into()));
    }
}

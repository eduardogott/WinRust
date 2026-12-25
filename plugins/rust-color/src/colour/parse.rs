//! Reads a colour in any of the formats, as people type and paste them.
use super::{Rgb, from_cmyk, from_hsl, from_hsv, from_oklch, names::by_name};

/// Longer than any colour; a pasted document is not searched.
const MAX: usize = 120;

#[derive(Clone, Copy, PartialEq)]
enum Unit {
    None,
    Deg,
    Percent,
    Turn,
    Rad,
}

type Value = (f64, Unit);

/// None: not a colour (yet). Numbers outside their range are refused, they are typing mistakes.
pub fn parse(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_end_matches([';', ',']).trim_end();
    if s.is_empty() || s.len() > MAX || !s.is_ascii() {
        return None;
    }
    let s = s.to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        return css_hex(h);
    }
    if let Some(h) = s.strip_prefix("0x") {
        return code(h);
    }
    // name(values), name values, or values alone
    let cut = s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len());
    let (name, rest) = s.split_at(cut);
    let rest = rest.trim_start_matches([' ', ':', '=']);
    let inner = match rest.strip_prefix('(') {
        Some(r) => r.strip_suffix(')').unwrap_or(r), // the end may not be typed yet
        None => rest,
    };
    match name {
        "" => bare(&s),
        "rgb" | "rgba" => rgb(&values(inner, 3)?),
        "hsl" | "hsla" => hue(&values(inner, 3)?).map(from_hsl),
        "hsv" | "hsb" => hue(&values(inner, 3)?).map(from_hsv),
        "cmyk" => {
            let v = values(inner, 4)?;
            let mut out = [0.0; 4];
            for (o, v) in out.iter_mut().zip(&v) {
                *o = percent(*v)?;
            }
            Some(from_cmyk(out))
        }
        "oklch" => {
            let v = values(inner, 3)?;
            let l = if v[0].1 == Unit::Percent { v[0].0 / 100.0 } else { v[0].0 };
            let c = if v[1].1 == Unit::Percent { v[1].0 / 100.0 * 0.4 } else { v[1].0 };
            ((0.0..=1.0).contains(&l) && (0.0..=1.0).contains(&c)).then(|| from_oklch([l, c, degrees(v[2]).unwrap_or(0.0)]))
        }
        "colorref" => inner.parse().ok().and_then(colorref),
        _ => bare(&s),
    }
}

/// No format is named: HEX without #, a COLORREF number, R G B, or the name of a colour.
fn bare(s: &str) -> Option<Rgb> {
    if s.bytes().all(|b| b.is_ascii_hexdigit()) && matches!(s.len(), 3 | 6) {
        return css_hex(s);
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return if s.len() > 6 { s.parse().ok().and_then(colorref) } else { None };
    }
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        return rgb(&values(s, 3)?);
    }
    by_name(s)
}

fn colorref(v: u32) -> Option<Rgb> {
    (v <= 0xFF_FFFF).then(|| Rgb::from_colorref(v))
}

/// RGB, RGBA, RRGGBB or RRGGBBAA; the alpha is dropped.
fn css_hex(h: &str) -> Option<Rgb> {
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    let short = |v: u32| ((v >> 8) & 15) * 0x110000 + ((v >> 4) & 15) * 0x1100 + (v & 15) * 0x11;
    Some(Rgb::from_hex(match h.len() {
        3 => short(v),
        4 => short(v >> 4),
        6 => v,
        8 => v >> 8,
        _ => return None,
    }))
}

/// 0xRRGGBB, or 0xAARRGGBB as .NET and Android write it. `_` and the type of a literal may be in it.
fn code(h: &str) -> Option<Rgb> {
    let h = h.trim_end_matches("u32").trim_end_matches("ul").trim_end_matches('u').replace('_', "");
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(h.len(), 6 | 8) {
        return None;
    }
    u32::from_str_radix(&h, 16).ok().map(Rgb::from_hex)
}

/// The first `count` numbers, separated by spaces, commas or `/`; one more may follow (an alpha).
fn values(s: &str, count: usize) -> Option<Vec<Value>> {
    let v: Vec<Value> = s.split([' ', ',', '/', '\t']).filter(|p| !p.is_empty()).take(count + 2).map(value).collect::<Option<_>>()?;
    (v.len() == count || v.len() == count + 1).then_some(v)
}

fn value(s: &str) -> Option<Value> {
    if s == "none" {
        return Some((0.0, Unit::None)); // CSS writes a hue that does not matter like this
    }
    let cut = s.find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+')).unwrap_or(s.len());
    let (n, unit) = s.split_at(cut);
    let unit = match unit {
        "" => Unit::None,
        "deg" => Unit::Deg,
        "%" => Unit::Percent,
        "turn" => Unit::Turn,
        "rad" => Unit::Rad,
        _ => return None,
    };
    n.parse::<f64>().ok().filter(|n| n.is_finite() && n.abs() < 1e6).map(|n| (n, unit))
}

fn rgb(v: &[Value]) -> Option<Rgb> {
    let mut out = [0.0; 3];
    for (o, &(n, unit)) in out.iter_mut().zip(v) {
        let max = match unit {
            Unit::Percent => 100.0,
            Unit::None => 255.0,
            _ => return None,
        };
        if !(0.0..=max).contains(&n) {
            return None;
        }
        *o = n / max;
    }
    Some(Rgb::from_unit(out))
}

fn degrees((n, unit): Value) -> Option<f64> {
    let d = match unit {
        Unit::None | Unit::Deg => n,
        Unit::Turn => n * 360.0,
        Unit::Rad => n.to_degrees(),
        Unit::Percent => return None,
    };
    Some(d.rem_euclid(360.0))
}

/// Percent with or without the sign.
fn percent((n, unit): Value) -> Option<f64> {
    (matches!(unit, Unit::None | Unit::Percent) && (0.0..=100.0).contains(&n)).then_some(n / 100.0)
}

fn hue(v: &[Value]) -> Option<[f64; 3]> {
    Some([degrees(v[0])?, percent(v[1])?, percent(v[2])?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Option<u32> {
        parse(s).map(Rgb::hex)
    }

    #[test]
    fn the_same_colour_in_every_way_to_write_it() {
        for s in [
            "#3366CC", "#36c", "#36cf", "#3366ccff", "3366CC", "36c", "0x3366CC", "0xFF3366CC", "0x33_66_CCu32", "0X3366cc", "13395507",
            "colorref 13395507", "colorref(13395507)", "51,102,204", "51 102 204", "rgb(51, 102, 204)", "RGB(51 102 204 / 50%)",
            "rgba(51,102,204,0.5)", "rgb(20%, 40%, 80%)", "rgb: 51, 102, 204", "rgb(51,102,204", "hsl(220, 60%, 50%)", "hsl(220deg 60 50)",
            "hsla(-140, 60%, 50%, 1)", "hsl(580 60% 50%)", "hsv(220, 75%, 80%)", "hsb 220 75 80", "cmyk(75%, 50%, 0%, 20%)", "cmyk 75 50 0 20",
            "  #3366cc ;", "oklch(53.2% 0.168 262.3)", "oklch(0.532 0.168 262.3 / 0.5)", "oklch(53.2% 42% 262.3deg)",
        ] {
            assert_eq!(hex(s), Some(0x3366CC), "{s}");
        }
        assert_eq!(hex("tomato"), Some(0xFF6347));
        assert_eq!(hex("Dark Slate Gray"), Some(0x2F4F4F));
        assert_eq!(hex("hsl(0.5turn 100% 50%)"), Some(0x00FFFF));
        assert_eq!(hex("oklch(100% 0 none)"), Some(0xFFFFFF));
    }

    #[test]
    fn hex_digits_win_over_a_number() {
        assert_eq!(hex("123456"), Some(0x123456));
        assert_eq!(hex("255"), Some(0x225555));
        assert_eq!(hex("colorref 255"), Some(0xFF0000));
        assert_eq!(hex("16777215"), Some(0xFFFFFF));
        assert_eq!(hex("16777216"), None);
    }

    #[test]
    fn a_word_of_hex_letters_is_hex_and_a_longer_one_a_name() {
        assert_eq!(hex("fed"), Some(0xFFEEDD));
        assert_eq!(hex("beige"), Some(0xF5F5DC));
        assert_eq!(hex("decade"), Some(0xDECADE));
    }

    #[test]
    fn odd_input_is_no_colour_and_no_crash() {
        let long = "9".repeat(5000);
        for s in [
            "", " ", "#", "#12", "#12345", "#1234567", "#123456789", "#ggg", "0x", "0x12", "0x+12345", "#+12345", "rgb", "rgb(", "rgb()", "rgb(1,2)", "rgb(1,2,3,4,5)",
            "rgb(256,0,0)", "rgb(-1,0,0)", "rgb(1e3,0,0)", "rgb(nan,0,0)", "rgb(inf,inf,inf)", "rgb(1deg,2,3)", "hsl(1,2,300)", "hsl(1%,2,3)", "cmyk(1,2,3)",
            "oklch(2 0 0)", "oklch(50% -1 0)", "hello world", "colorref", "colorref -1", "colorref 99999999999", "51,,", "12", "- - -", "(((", "цвет", "\u{0}\u{1}", "＃３３６６ＣＣ", &long,
            "rgb(1.2.3, 1, 1)", "+", "--", "0xé",
        ] {
            assert_eq!(parse(s), None, "{s}");
        }
    }
}

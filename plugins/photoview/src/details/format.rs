//! How the values of the details panel read. No Windows calls.

/// A text out of a file, on one line and not endless.
pub(super) fn clean(s: &str) -> Option<String> {
    let s: String = s.split('\0').next().unwrap_or_default().chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect();
    let s = s.trim();
    (!s.is_empty()).then(|| s.into())
}

/// With one decimal, or none when it is 0.
fn short(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map(String::from).unwrap_or(s)
}

fn sane(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0 && v < 1e9).then_some(v)
}

pub(super) fn exposure(seconds: f64) -> Option<String> {
    let t = sane(seconds)?;
    // cameras write a third of a second and longer as decimals
    Some(if t > 0.3 { format!("{} s", short(t)) } else { format!("1/{} s", (1.0 / t).round()) })
}

pub(super) fn aperture(f: f64) -> Option<String> {
    sane(f).map(|f| format!("f/{}", short(f)))
}

pub(super) fn focal(mm: f64, in_35mm: Option<f64>) -> Option<String> {
    let real = short(sane(mm)?);
    Some(match in_35mm.and_then(sane).map(short).filter(|e| *e != real) {
        Some(e) => format!("{real} mm (35 mm: {e} mm)"),
        None => format!("{real} mm"),
    })
}

/// Maker and model; most models already begin with the maker's name ("NIKON CORPORATION", "NIKON D850").
pub(super) fn camera(maker: Option<String>, model: Option<String>) -> Option<String> {
    let (maker, model) = match (maker, model) {
        (Some(a), Some(b)) => (a, b),
        (a, b) => return a.or(b),
    };
    let first = maker.split_whitespace().next().unwrap_or_default().to_lowercase();
    Some(if model.to_lowercase().starts_with(&first) { model } else { format!("{maker} {model}") })
}

/// EXIF "2024:05:01 18:34:56" as the file manager writes dates. A camera without a set clock writes zeros or blanks.
pub(super) fn exif_date(s: &str) -> Option<String> {
    let n: Vec<u32> = s.trim().split([':', ' ', '-', 'T']).take(5).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let &[y, mo, d, h, mi] = n.as_slice() else { return None };
    (y > 0 && (1..=12).contains(&mo) && (1..=31).contains(&d) && h < 24 && mi < 60).then(|| format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}"))
}

/// Degrees, minutes and seconds; `side` is N, S, E or W.
pub(super) fn degrees(dms: &[f64], side: &str, limit: f64) -> Option<f64> {
    let d = dms.first()? + dms.get(1).unwrap_or(&0.0) / 60.0 + dms.get(2).unwrap_or(&0.0) / 3600.0;
    let minus = side.trim_start().starts_with(['S', 's', 'W', 'w']);
    (d.is_finite() && (0.0..=limit).contains(&d)).then_some(if minus { -d } else { d })
}

/// As maps take it. Exactly 0, 0 is a phone that had no position yet.
pub(super) fn place(lat: f64, lon: f64) -> Option<String> {
    (lat != 0.0 || lon != 0.0).then(|| format!("{lat:.6}, {lon:.6}"))
}

pub(super) fn dimensions(w: i32, h: i32) -> String {
    let mp = w as f64 * h as f64 / 1e6;
    if mp < 0.1 { format!("{w} \u{D7} {h}") } else { format!("{w} \u{D7} {h}  ({} MP)", short(mp)) }
}

/// The name in an ICC profile: its `desc` tag, a plain text in version 2 and a list of languages in version 4.
pub(super) fn icc_name(p: &[u8]) -> Option<String> {
    let int = |at: usize| Some(u32::from_be_bytes(p.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize);
    let tag = (0..int(128)?.min(200)).map(|i| 132 + i * 12).find(|&e| p.get(e..e + 4) == Some(b"desc"))?;
    let at = int(tag + 4)?;
    let text = |from: usize, len: usize| p.get(from..from.checked_add(len)?);
    match text(at, 4)? {
        b"desc" => clean(&text(at + 12, int(at + 8)?.min(400))?.iter().map(|&b| b as char).collect::<String>()),
        b"mluc" => {
            if int(at + 8)? == 0 {
                return None;
            }
            let raw = text(at.checked_add(int(at + 24)?)?, int(at + 20)?.min(400))?;
            clean(&String::from_utf16_lossy(&raw.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_settings_read_as_on_a_camera() {
        assert_eq!([0.004, 1.0 / 60.0, 0.5, 1.0, 30.0].map(|t| exposure(t).unwrap()), ["1/250 s", "1/60 s", "0.5 s", "1 s", "30 s"]);
        assert_eq!([0.0, -1.0, f64::NAN, f64::INFINITY].map(exposure), [const { None }; 4]);
        assert_eq!([2.8, 8.0].map(|f| aperture(f).unwrap()), ["f/2.8", "f/8"]);
        assert_eq!(focal(35.0, Some(53.0)).unwrap(), "35 mm (35 mm: 53 mm)");
        assert_eq!([focal(4.25, Some(0.0)), focal(50.0, Some(50.0)), focal(0.0, Some(50.0))], [Some("4.2 mm".into()), Some("50 mm".into()), None]);
        assert_eq!(dimensions(6000, 4000), "6000 × 4000  (24 MP)");
        assert_eq!(dimensions(16, 16), "16 × 16");
    }

    #[test]
    fn the_maker_is_not_said_twice() {
        let c = |a: &str, b: &str| camera(clean(a), clean(b));
        assert_eq!(c("FUJIFILM\0\0", "X-T5"), Some("FUJIFILM X-T5".into()));
        assert_eq!(c("NIKON CORPORATION", "NIKON D850"), Some("NIKON D850".into()));
        assert_eq!(c("Canon", ""), Some("Canon".into()));
        assert_eq!(c(" ", "\0"), None);
    }

    #[test]
    fn only_real_dates_are_shown() {
        assert_eq!(exif_date("2024:05:01 18:34:56").unwrap(), "2024-05-01 18:34");
        assert_eq!(exif_date("2024-05-01T18:34:56").unwrap(), "2024-05-01 18:34");
        assert_eq!(["0000:00:00 00:00:00", "    :  :     :  :  ", "", "2024:05:01", "2024:13:01 00:00:00"].map(exif_date), [const { None }; 5]);
    }

    #[test]
    fn places_are_decimal_degrees() {
        let lat = degrees(&[48.0, 51.0, 29.99], "N", 90.0).unwrap();
        let lon = degrees(&[2.0, 17.0, 40.12], "W", 180.0).unwrap();
        assert_eq!(place(lat, lon).unwrap(), "48.858331, -2.294478");
        assert_eq!(degrees(&[200.0], "N", 90.0), None);
        assert_eq!(degrees(&[], "N", 90.0), None);
        assert_eq!(degrees(&[f64::NAN], "N", 90.0), None);
        assert_eq!(place(0.0, 0.0), None);
    }

    #[test]
    fn a_profile_tells_its_name_in_both_versions_and_junk_does_not_crash() {
        let profile = |tag: &[u8]| {
            let mut p = vec![0; 128];
            p.extend(1u32.to_be_bytes());
            p.extend(b"desc");
            p.extend(144u32.to_be_bytes());
            p.extend((tag.len() as u32).to_be_bytes());
            p.extend(tag);
            p
        };
        let v2 = profile(b"desc\0\0\0\0\0\0\0\x05sRGB\0");
        assert_eq!(icc_name(&v2).unwrap(), "sRGB");
        let v4 = profile(b"mluc\0\0\0\0\0\0\0\x01\0\0\0\x0CenUS\0\0\0\x04\0\0\0\x1C\0P\x003");
        assert_eq!(icc_name(&v4).unwrap(), "P3");
        for p in [&v2, &v4] {
            (0..p.len()).for_each(|n| drop(icc_name(&p[..n])));
        }
        let mut wild = v4.clone();
        wild[136..140].fill(0xFF);
        assert_eq!(icc_name(&wild), None);
    }
}

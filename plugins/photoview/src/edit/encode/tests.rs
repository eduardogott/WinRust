use super::*;
use crate::{edit::frame::Area, meta::{exif, iptc, xmp}};
use std::fs;

/// Left half red, right half blue.
fn two_colours(w: i32, h: i32, alpha: u8) -> Pix {
    let px = (0..w * h).flat_map(|i| if i % w < w / 2 { [0, 0, 255, alpha] } else { [255, 0, 0, 255] }).collect();
    Pix { w, h, px, deep: false }
}

fn file(name: &str, bytes: &[u8]) -> PathBuf {
    let p = std::env::temp_dir().join(format!("photoview-encode-{name}-{}", std::process::id()));
    fs::write(&p, bytes).unwrap();
    p
}

fn source(path: PathBuf, turns: u8, steps: Vec<Step>) -> Source {
    Source { path, page: 0, frame: None, turns, steps }
}

fn all_meta() -> Meta {
    Meta { exif: Some(exif::tests::sample(true)), xmp: Some(xmp::tests::SAMPLE.into()), iptc: Some(iptc::tests::sample()) }
}

/// The channels of the pixel, near enough: JPEG changes them a little.
fn is(p: &Pix, x: i32, y: i32, want: [u8; 3]) -> bool {
    let at = (y * p.w + x) as usize * 4;
    p.px[at..at + 3].iter().zip(want).all(|(a, b)| a.abs_diff(b) < 40)
}

#[test]
fn a_photo_that_lies_on_its_side_is_saved_upright_with_what_it_carried() {
    crate::decode::com_init();
    let raw = encoded(&Picture { pix: two_colours(64, 32, 255), icc: None, dpi: None }, Format::Jpeg, 95).unwrap();
    // orientation 6: shown turned clockwise, so red is above blue
    let raw = jpeg::with_meta(&raw, &all_meta(), Some(b"0123456789abcdefRGB xyz")).unwrap();
    let mut src = source(file("side.jpg", &raw), 0, vec![Step::Crop(Area { x: 0, y: 8, w: 32, h: 40 })]);
    if stored(&src, &raw, false).unwrap().pix.w == 64 {
        src.steps.insert(0, Step::Turn(1)); // Wine's decoder does not know EXIF
    }
    for f in [Format::Jpeg, Format::Png, Format::Tiff, Format::Bmp] {
        let (out, size) = make(&src, f, 95).unwrap();
        assert_eq!((size, check(&out, (32, 40)), check(&out, (40, 32)).is_err()), ((32, 40), Ok(()), true), "{f:?}");
        let back = stored(&source(PathBuf::new(), 0, Vec::new()), &out, false).unwrap().pix;
        assert!((back.w, back.h) == (32, 40) && is(&back, 16, 4, [0, 0, 255]) && is(&back, 16, 35, [255, 0, 0]), "{f:?}: not turned a second time");
        let m = Meta::read(&out, 0);
        if f == Format::Bmp {
            assert_eq!(m, Meta::default());
            continue;
        }
        let e = m.exif.unwrap();
        let (le, dirs) = exif::dirs(&e).unwrap();
        let value = |tag| dirs.iter().find_map(|d| exif::number(&e, le, d.get(tag)?));
        assert!(value(exif::ORIENTATION).is_none_or(|v| v == 1), "{f:?}");
        assert_eq!((value(0xA002), value(0xA003)), (Some(32), Some(40)), "{f:?}");
        assert!(value(exif::GPS).is_some() && dirs.iter().any(|d| d.get(0x0110).is_some()), "{f:?}: camera and place stay");
        let x = String::from_utf8(m.xmp.unwrap()).unwrap();
        assert!(x.contains("Paris") && !x.contains("Orientation"), "{f:?}");
        assert_eq!(m.iptc.is_some(), f != Format::Png, "{f:?}");
    }
    let _ = fs::remove_file(src.path);
}

#[test]
fn transparent_places_become_white_where_there_is_no_transparency() {
    crate::decode::com_init();
    let raw = encoded(&Picture { pix: two_colours(16, 16, 0), icc: None, dpi: None }, Format::Png, 0).unwrap();
    let src = source(file("clear.png", &raw), 0, Vec::new());
    let back = |f| stored(&source(PathBuf::new(), 0, Vec::new()), &make(&src, f, 95).unwrap().0, false).unwrap().pix;
    for f in [Format::Jpeg, Format::Bmp] {
        let p = back(f);
        assert!(is(&p, 2, 8, [255, 255, 255]) && is(&p, 13, 8, [255, 0, 0]), "{f:?}");
    }
    assert_eq!(back(Format::Png).px, two_colours(16, 16, 0).px);
    let _ = fs::remove_file(src.path);
}

#[test]
fn a_turn_on_the_screen_and_a_new_size_come_out_in_the_file() {
    crate::decode::com_init();
    let raw = encoded(&Picture { pix: two_colours(20, 10, 255), icc: None, dpi: None }, Format::Png, 0).unwrap();
    let src = source(file("turn.png", &raw), 3, vec![Step::Size(5, 10)]);
    let (out, size) = make(&src, Format::Png, 0).unwrap();
    let p = stored(&source(PathBuf::new(), 0, Vec::new()), &out, false).unwrap().pix;
    assert!(size == (5, 10) && is(&p, 2, 1, [255, 0, 0]) && is(&p, 2, 8, [0, 0, 255]));
    let _ = fs::remove_file(src.path);
}

#[test]
fn a_broken_file_makes_nothing() {
    crate::decode::com_init();
    let raw = encoded(&Picture { pix: two_colours(64, 64, 255), icc: None, dpi: None }, Format::Png, 0).unwrap();
    for bad in [&raw[..20], b"no picture", b""] {
        let src = source(file("bad.png", bad), 0, Vec::new());
        assert!(make(&src, Format::Jpeg, 90).is_err());
        let _ = fs::remove_file(src.path);
    }
    assert!(make(&source(PathBuf::from("nowhere.png"), 0, Vec::new()), Format::Jpeg, 90).is_err());
    assert!(check(b"nothing", (1, 1)).is_err());
    let forms: Vec<_> = Format::ALL.iter().map(|f| Format::of(f.container())).collect();
    assert_eq!(forms, Format::ALL.map(Some));
}

#[test]
fn sixteen_bits_stay_sixteen_bits() {
    let deep: Vec<u8> = (0..4u16).flat_map(|i| [i * 1000 + 7, 40_000, 65_535 - i, 65_535]).flat_map(u16::to_le_bytes).collect();
    let mut out = Vec::new();
    row(&deep, true, false, &mut out);
    assert_eq!((out.len(), &out[..6]), (24, &deep[..6]));
    row(&deep, true, true, &mut out);
    assert_eq!(out, deep);
}

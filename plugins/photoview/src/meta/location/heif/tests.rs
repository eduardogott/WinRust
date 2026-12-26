use super::*;
use crate::meta::{Meta, exif::tests::sample as exif, motion::tests::boxed, xmp::tests::SAMPLE};
use super::super::{clean as remove, video::tests::sample as mp4};

/// Exif in two parts of the file, XMP in the file or in `idat`; `version` of `iloc`.
fn sample(version: u8, in_idat: bool) -> Vec<u8> {
    let tiff = [&[0, 0, 0, 6][..], b"Exif\0\0", &exif(false)].concat();
    let xmp = SAMPLE.as_bytes();
    let infe = |id: u16, kind: &[u8]| boxed(b"infe", &[&[2, 0, 0, 0][..], &id.to_be_bytes(), &[0, 0], kind].concat());
    let iinf = boxed(b"iinf", &[&[0, 0, 0, 0, 0, 3][..], &infe(1, b"hvc1\0"), &infe(2, b"Exif\0"), &infe(3, b"mime\0application/rdf+xml\0")].concat());
    let number = |v: usize| if version < 2 { (v as u16).to_be_bytes().to_vec() } else { (v as u32).to_be_bytes().to_vec() };
    let place = |id: usize, method: u16, parts: &[(usize, usize)]| {
        let mut v = number(id);
        if version > 0 {
            v.extend(method.to_be_bytes());
        }
        v.extend([0, 0]);
        v.extend((parts.len() as u16).to_be_bytes());
        parts.iter().for_each(|p| v.extend([(p.0 as u32).to_be_bytes(), (p.1 as u32).to_be_bytes()].concat()));
        v
    };
    let build = |at: usize| {
        let cut = 50;
        let second = if in_idat { place(3, 1, &[(0, xmp.len())]) } else { place(3, 0, &[(at + tiff.len(), xmp.len())]) };
        let iloc = boxed(b"iloc", &[&[version, 0, 0, 0, 0x44, 0][..], &number(2), &place(2, 0, &[(at, cut), (at + cut, tiff.len() - cut)]), &second].concat());
        let idat = if in_idat { boxed(b"idat", xmp) } else { Vec::new() };
        [boxed(b"ftyp", b"heic\0\0\0\0mif1"), boxed(b"meta", &[&[0; 4][..], &iinf, &iloc, &idat].concat())].concat()
    };
    let head = build(0).len() + 8;
    let data = if in_idat { tiff.clone() } else { [&tiff[..], xmp].concat() };
    [build(head), boxed(b"mdat", &data)].concat()
}

fn has(d: &[u8], what: &[u8]) -> bool {
    d.windows(what.len()).any(|w| w == what)
}

fn latitude(d: &[u8]) -> bool {
    has(d, &[48u32, 1, 51, 1, 29, 1].map(u32::to_be_bytes).concat())
}

#[test]
fn heic_loses_the_place_and_nothing_moves() {
    for (version, idat) in [(0, false), (1, false), (1, true), (2, false), (2, true)] {
        let was = sample(version, idat);
        let mut d = was.clone();
        let c = remove(&mut d).unwrap();
        assert!(c.removed >= 4 && !c.unchecked, "{version} {idat} {c:?}");
        assert_eq!(d.len(), was.len());
        assert!(!latitude(&d) && !has(&d, b"Paris") && !has(&d, b"48,51") && has(&d, b"PhoneCam") && has(&d, b"A &lt;day>"));
        assert_eq!(remove(&mut d), Ok(Cleaned::default()), "nothing is found a second time");
        assert_eq!(Meta::read(&d, 0).exif.unwrap().len(), exif(false).len());
    }
}

#[test]
fn a_motion_photo_loses_the_place_of_its_video_too() {
    let mut d = [sample(1, false), boxed(b"mpvd", &mp4(b"vide"))].concat();
    assert!(!remove(&mut d).unwrap().unchecked);
    assert!(!has(&d, b"+48.8577") && !latitude(&d));
    let mut jpeg = [crate::meta::jpeg::tests::sample(&Meta::default()), mp4(b"vide")].concat();
    assert_eq!(remove(&mut jpeg), Ok(Cleaned { removed: 2, unchecked: false }));
    assert!(!has(&jpeg, b"+48.8577"));
}

#[test]
fn what_is_not_understood_is_refused() {
    let d = sample(1, false);
    let at = d.windows(4).position(|w| w == b"iloc").unwrap();
    let mut versioned = d.clone();
    versioned[at + 4] = 3;
    assert_eq!(remove(&mut versioned), Err(Why::Unsupported));
    let cut = d.len() - 10;
    assert!(remove(&mut d[..cut].to_vec()).is_err(), "the item runs past the end");
    assert_eq!(remove(&mut boxed(b"ftyp", b"heic")), Err(Why::Broken));
}

#[test]
fn cut_and_wild_files_do_no_harm() {
    for d in [sample(0, false), sample(2, true), [sample(1, false), boxed(b"mpvd", &mp4(b"vide"))].concat()] {
        for i in 0..d.len() {
            let _ = remove(&mut d[..i].to_vec());
            for v in [0, 1, 0x80, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                let _ = remove(&mut bad);
            }
        }
    }
}

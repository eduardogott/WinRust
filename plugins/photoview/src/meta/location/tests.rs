use super::*;
use crate::meta::{Meta, exif::tests::sample, iptc::tests::sample as iim, xmp::tests::SAMPLE};

fn all() -> Meta {
    Meta { exif: Some(sample(true)), xmp: Some(SAMPLE.into()), iptc: Some(iim()) }
}

fn has(d: &[u8], what: &[u8]) -> bool {
    d.windows(what.len()).any(|w| w == what)
}

/// The latitude of the sample, 48° 51' 29", in either byte order.
fn latitude(d: &[u8]) -> bool {
    [true, false].iter().any(|&le| has(d, &[48u32, 1, 51, 1, 29, 1].map(|v| if le { v.to_le_bytes() } else { v.to_be_bytes() }).concat()))
}

fn no_place(d: &[u8]) {
    assert!(!latitude(d) && !has(d, b"Paris") && !has(d, b"France") && !has(d, b"48,51") && !has(d, b"2,17"));
}

#[test]
fn a_jpeg_loses_the_place_and_nothing_else_moves() {
    let was = jpeg::tests::sample(&all());
    let mut d = was.clone();
    let c = clean(&mut d).unwrap();
    assert!(c.removed >= 5 && !c.unchecked, "{c:?}");
    assert_eq!(d.len(), was.len());
    no_place(&d);
    for kept in [&b"PhoneCam"[..], b"A day", b"Title", b"exif:FNumber"] {
        assert!(has(&d, kept));
    }
    let scan = |d: &[u8]| d[jpeg::read(d).unwrap().segments.iter().find(|s| s.marker == 0xDB).unwrap().at..].to_vec();
    assert_eq!(scan(&d), scan(&was), "tables and picture data are byte for byte the same");
    assert_eq!(clean(&mut d), Ok(Cleaned::default()), "nothing is found a second time");
}

#[test]
fn further_pictures_are_cleaned_and_other_trailers_are_told() {
    let one = jpeg::tests::sample(&all());
    let mut two = [&one[..], &[0, 0], &one].concat();
    assert!(!clean(&mut two).unwrap().unchecked);
    no_place(&two);
    let mut video = [&one[..], b"\0\0\0\x18ftypmp42 GPS"].concat();
    assert!(clean(&mut video).unwrap().unchecked);
}

#[test]
fn png_webp_and_tiff_lose_it_too() {
    for le in [true, false] {
        let mut d = sample(le);
        assert_eq!(clean(&mut d), Ok(Cleaned { removed: 1, unchecked: false }));
        assert!(!latitude(&d) && has(&d, b"PhoneCam"));
        assert!(exif::dirs(&d).unwrap().1.iter().all(|x| x.get(exif::GPS).is_none()));
    }
    let m = Meta { iptc: None, ..all() };
    for was in [png::tests::sample(&m), riff::tests::sample(&m)] {
        let mut d = was.clone();
        assert!(clean(&mut d).unwrap().removed >= 2);
        assert_eq!(d.len(), was.len());
        no_place(&d);
        for c in png::read(&d).unwrap_or_default() {
            let sum = png::crc(&[&c.kind, &d[c.data.clone()]]).to_be_bytes();
            assert_eq!(sum, d[c.data.end..c.data.end + 4]);
        }
    }
}

#[test]
fn what_cannot_be_checked_is_refused() {
    assert_eq!(clean(&mut b"BM, a kind that is not read".to_vec()), Err(Why::Unsupported));
    let bad = Meta { xmp: Some(b"<a:b".to_vec()), ..Meta::default() };
    assert_eq!(clean(&mut jpeg::tests::sample(&bad)), Err(Why::Broken));
    let mut packed = png::SIGNATURE.to_vec();
    png::chunk(&mut packed, b"IHDR", &[0; 13]);
    png::chunk(&mut packed, b"iTXt", b"XML:com.adobe.xmp\0\x01\0\0\0x\x9c");
    png::chunk(&mut packed, b"IDAT", &[0]);
    png::chunk(&mut packed, b"IEND", &[]);
    assert_eq!(clean(&mut packed), Err(Why::Unsupported));
}

#[test]
fn cut_and_wild_files_do_no_harm() {
    let m = all();
    for d in [jpeg::tests::sample(&m), png::tests::sample(&m), riff::tests::sample(&m), sample(true), sample(false)] {
        let step = (d.len() / 700).max(1);
        for i in (0..d.len()).step_by(step).chain(0..d.len().min(400)) {
            let _ = clean(&mut d[..i].to_vec());
            for v in [0, 1, 0x25, 0x88, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                let _ = clean(&mut bad);
            }
        }
    }
}

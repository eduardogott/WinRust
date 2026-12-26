//! The segments of a JPEG file.
use super::{Meta, iptc};
use std::ops::Range;

pub(crate) const EXIF: &[u8] = b"Exif\0\0";
pub(crate) const XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
pub(crate) const PHOTOSHOP: &[u8] = b"Photoshop 3.0\0";
const ICC: &[u8] = b"ICC_PROFILE\0";
/// What fits into one segment.
const MOST: usize = 65533;

pub(crate) struct Segment {
    pub(crate) marker: u8,
    pub(crate) at: usize,          // its FF
    pub(crate) data: Range<usize>, // without marker and length
}

pub(crate) struct Jpeg {
    pub(crate) segments: Vec<Segment>,
    #[allow(dead_code)]
    pub(crate) end: usize, // after the end marker; phones put more pictures or a video there
}

/// None: broken, or without its end.
pub(crate) fn read(d: &[u8]) -> Option<Jpeg> {
    if !d.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let (mut segments, mut i, mut picture) = (Vec::new(), 2, false);
    loop {
        let at = i;
        if *d.get(i)? != 0xFF {
            return None;
        }
        while *d.get(i)? == 0xFF {
            i += 1; // a marker may have any number of these before it
        }
        let marker = d[i];
        i += 1;
        match marker {
            0xD9 => return picture.then_some(Jpeg { segments, end: i }),
            0x01 | 0xD0..=0xD7 => continue,
            0x00 | 0xD8 => return None,
            _ => {}
        }
        let len = u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize;
        let data = i + 2..i + len;
        if len < 2 || data.end > d.len() {
            return None;
        }
        i = data.end;
        segments.push(Segment { marker, at, data });
        if marker == 0xDA {
            // the picture itself runs to the next marker that is not one of its own
            picture = true;
            loop {
                i += d.get(i..)?.iter().position(|&b| b == 0xFF)?;
                match *d.get(i + 1)? {
                    0x00 | 0xD0..=0xD7 => i += 2,
                    0xFF => i += 1,
                    _ => break,
                }
            }
        }
    }
}

pub(crate) fn meta(d: &[u8]) -> Meta {
    let mut m = Meta::default();
    for s in read(d).iter().flat_map(|j| &j.segments) {
        let v = &d[s.data.clone()];
        match s.marker {
            0xE1 if m.exif.is_none() && v.starts_with(EXIF) => m.exif = Some(v[EXIF.len()..].into()),
            0xE1 if m.xmp.is_none() && v.starts_with(XMP) => m.xmp = Some(v[XMP.len()..].into()),
            0xED if m.iptc.is_none() && v.starts_with(PHOTOSHOP) => {
                let v = &v[PHOTOSHOP.len()..];
                m.iptc = iptc::resources(v).and_then(|r| r.into_iter().find(|r| r.0 == iptc::IIM)).map(|r| v[r.1].into());
            }
            _ => {}
        }
    }
    m
}

fn segment(out: &mut Vec<u8>, marker: u8, parts: &[&[u8]]) -> bool {
    let len = parts.iter().map(|p| p.len()).sum::<usize>();
    if len > MOST {
        return false;
    }
    out.extend([0xFF, marker]);
    out.extend((len as u16 + 2).to_be_bytes());
    parts.iter().for_each(|p| out.extend(*p));
    true
}

/// A freshly written file with the metadata and the colour profile added. What does not fit into a segment is left out.
pub(crate) fn with_meta(d: &[u8], m: &Meta, icc: Option<&[u8]>) -> Option<Vec<u8>> {
    let j = read(d)?;
    let mut out = Vec::with_capacity(d.len() + 200_000);
    // after JFIF, which must come first
    let at = j.segments.iter().find(|s| s.marker == 0xE0).filter(|s| s.at == 2).map_or(2, |s| s.data.end);
    out.extend(&d[..at]);
    if let Some(v) = &m.exif {
        segment(&mut out, 0xE1, &[EXIF, v]);
    }
    if let Some(v) = &m.xmp {
        segment(&mut out, 0xE1, &[XMP, v]);
    }
    if let Some(v) = icc.filter(|v| v.len() <= 255 * (MOST - ICC.len() - 2)) {
        let parts: Vec<_> = v.chunks(MOST - ICC.len() - 2).collect();
        for (i, p) in parts.iter().enumerate() {
            segment(&mut out, 0xE2, &[ICC, &[i as u8 + 1, parts.len() as u8], p]);
        }
    }
    if let Some(v) = &m.iptc {
        segment(&mut out, 0xED, &[PHOTOSHOP, &iptc::block(v)]);
    }
    // a profile of the encoder's own would contradict ours
    let mut from = at;
    for s in j.segments.iter().filter(|s| icc.is_some() && s.marker == 0xE2 && d[s.data.clone()].starts_with(ICC)) {
        out.extend(&d[from..s.at]);
        from = s.data.end;
    }
    out.extend(&d[from..]);
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Not a picture that can be decoded, but every kind of segment a parser meets.
    pub(crate) fn sample(m: &Meta) -> Vec<u8> {
        let mut d = vec![0xFF, 0xD8];
        segment(&mut d, 0xE0, &[b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"]);
        segment(&mut d, 0xDB, &[&[0; 65]]);
        segment(&mut d, 0xC2, &[&[8, 0, 1, 0, 1, 1, 1, 0x11, 0]]);
        for _ in 0..2 {
            segment(&mut d, 0xDA, &[&[1, 1, 0, 0, 63, 0]]);
            d.extend([1, 2, 0xFF, 0x00, 3, 0xFF, 0xD0, 4]);
        }
        d.extend([0xFF, 0xFF, 0xD9]);
        with_meta(&d, m, Some(&[7; 70_000])).unwrap()
    }

    #[test]
    fn metadata_comes_out_as_it_went_in() {
        let m = Meta { exif: Some(b"II*\0e".into()), xmp: Some(b"<x/>".into()), iptc: Some(iptc::tests::sample()) };
        let d = sample(&m);
        assert_eq!(meta(&d), m);
        let j = read(&d).unwrap();
        assert_eq!(j.end, d.len());
        assert_eq!(j.segments.iter().map(|s| s.marker).collect::<Vec<_>>(), [0xE0, 0xE1, 0xE1, 0xE2, 0xE2, 0xED, 0xDB, 0xC2, 0xDA, 0xDA]);
        let again = with_meta(&d, &Meta::default(), Some(&[8; 10])).unwrap();
        assert_eq!(read(&again).unwrap().segments.iter().filter(|s| s.marker == 0xE2).count(), 1, "one profile, not two");
        assert!(!segment(&mut Vec::new(), 0xE1, &[&[0; MOST + 1]]));
    }

    #[test]
    fn a_cut_file_is_broken_and_a_wild_one_does_no_harm() {
        let d = sample(&Meta { exif: Some(vec![0; 30]), ..Meta::default() });
        for n in 0..d.len() {
            assert!(read(&d[..n]).is_none(), "{n}");
        }
        for i in (0..200).chain(d.len() - 120..d.len()) {
            for v in [0, 0xD9, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                meta(&bad);
            }
        }
        assert!(read(&[0xFF, 0xD8, 0xFF, 0xD9]).is_none(), "no picture in it");
    }
}

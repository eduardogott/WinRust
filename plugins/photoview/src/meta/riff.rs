//! The chunks of a WebP file.
use super::{Meta, jpeg};
use std::ops::Range;

/// Name and data of every chunk. None: not WebP, or broken.
pub(crate) fn read(d: &[u8]) -> Option<Vec<([u8; 4], Range<usize>)>> {
    let int = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = int(4)?.checked_add(8)?;
    if !d.starts_with(b"RIFF") || d.get(8..12) != Some(b"WEBP") || end > d.len() {
        return None;
    }
    let (mut v, mut i) = (Vec::new(), 12);
    while i < end {
        let kind = d.get(i..i + 4)?.try_into().ok()?;
        let data = i + 8..(i + 8).checked_add(int(i + 4)?)?;
        if data.end > end {
            return None;
        }
        i = data.end + data.len() % 2;
        v.push((kind, data));
    }
    v.iter().any(|c| matches!(&c.0, b"VP8 " | b"VP8L" | b"ANMF")).then_some(v)
}

/// Where the TIFF structure begins: some programs write the name JPEG puts before it.
pub(crate) fn exif(v: &[u8]) -> usize {
    if v.starts_with(jpeg::EXIF) { jpeg::EXIF.len() } else { 0 }
}

pub(crate) fn meta(d: &[u8]) -> Meta {
    let mut m = Meta::default();
    for (kind, r) in read(d).unwrap_or_default() {
        let v = &d[r];
        match &kind {
            b"EXIF" => m.exif = Some(v[exif(v)..].into()),
            b"XMP " => m.xmp = Some(v.into()),
            _ => {}
        }
    }
    m
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample(m: &Meta) -> Vec<u8> {
        let mut v = b"WEBP".to_vec();
        let mut chunk = |kind: &[u8; 4], data: &[u8]| {
            v.extend(kind);
            v.extend((data.len() as u32).to_le_bytes());
            v.extend(data);
            v.resize(v.len().next_multiple_of(2), 0);
        };
        chunk(b"VP8X", &[0x0C, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        chunk(b"VP8L", &[0x2F, 0, 0]);
        if let Some(e) = &m.exif { chunk(b"EXIF", e); }
        if let Some(x) = &m.xmp { chunk(b"XMP ", x); }
        [&b"RIFF"[..], &(v.len() as u32).to_le_bytes(), &v].concat()
    }

    #[test]
    fn metadata_is_found_and_broken_files_are_refused() {
        let m = Meta { exif: Some(b"II*\0e".into()), xmp: Some(b"<x/>".into()), iptc: None };
        let d = sample(&m);
        assert_eq!(meta(&d), m);
        assert_eq!(exif(b"Exif\0\0II"), 6);
        for n in 0..d.len() {
            assert!(read(&d[..n]).is_none(), "{n}");
        }
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] = 0xFF;
            meta(&bad);
        }
    }
}

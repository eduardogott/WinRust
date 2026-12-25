//! The chunks of a PNG file.
use super::Meta;
use std::ops::Range;

pub(crate) const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1A\n";
pub(crate) const XMP: &[u8] = b"XML:com.adobe.xmp\0";

pub(crate) struct Chunk {
    pub(crate) kind: [u8; 4],
    pub(crate) data: Range<usize>,
}

impl Chunk {
    /// With its length, name and checksum.
    pub(crate) fn whole(&self) -> Range<usize> {
        self.data.start - 8..self.data.end + 4
    }
}

/// The chunks up to and with IEND. None: broken.
pub(crate) fn read(d: &[u8]) -> Option<Vec<Chunk>> {
    if !d.starts_with(SIGNATURE) {
        return None;
    }
    let (mut v, mut i) = (Vec::<Chunk>::new(), SIGNATURE.len());
    loop {
        let len = u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize;
        let kind: [u8; 4] = d.get(i + 4..i + 8)?.try_into().ok()?;
        let data = i + 8..(i + 8).checked_add(len)?;
        i = data.end.checked_add(4)?;
        if i > d.len() || v.is_empty() != (&kind == b"IHDR") {
            return None;
        }
        v.push(Chunk { kind, data });
        if &kind == b"IEND" {
            return v.iter().any(|c| &c.kind == b"IDAT").then_some(v);
        }
    }
}

pub(crate) fn crc(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for &b in parts.iter().copied().flatten() {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

pub(crate) fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    out.extend(crc(&[kind, data]).to_be_bytes());
}

/// Where the XMP is in an iTXt chunk's data; None: it is another text, or packed.
pub(crate) fn xmp(text: &[u8]) -> Option<Range<usize>> {
    let rest = text.strip_prefix(XMP)?;
    let mut at = XMP.len() + 2;
    if *rest.first()? != 0 {
        return None;
    }
    for _ in 0..2 {
        at += text.get(at..)?.iter().position(|&b| b == 0)? + 1; // language, translated name
    }
    Some(at..text.len())
}

pub(crate) fn meta(d: &[u8]) -> Meta {
    let mut m = Meta::default();
    for c in read(d).iter().flatten() {
        let v = &d[c.data.clone()];
        match &c.kind {
            b"eXIf" => m.exif = Some(v.into()),
            b"iTXt" if m.xmp.is_none() => m.xmp = xmp(v).map(|r| v[r].into()),
            _ => {}
        }
    }
    m
}

/// zlib without packing: a profile is some kilobytes.
fn stored(v: &[u8]) -> Vec<u8> {
    let mut z = vec![0x78, 0x01];
    let last = v.chunks(65535).count().max(1) - 1;
    for (i, part) in v.chunks(65535).enumerate() {
        z.push(u8::from(i == last));
        z.extend((part.len() as u16).to_le_bytes());
        z.extend((!(part.len() as u16)).to_le_bytes());
        z.extend(part);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in v {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend((b << 16 | a).to_be_bytes());
    z
}

/// A freshly written file with the metadata and the colour profile added. IPTC has no place in a PNG.
pub(crate) fn with_meta(d: &[u8], m: &Meta, icc: Option<&[u8]>) -> Option<Vec<u8>> {
    let all = read(d)?;
    let mut out = SIGNATURE.to_vec();
    for c in &all {
        // these describe the colours too and must not stand beside a profile
        if icc.is_some() && matches!(&c.kind, b"iCCP" | b"sRGB" | b"gAMA" | b"cHRM") {
            continue;
        }
        out.extend(&d[c.whole()]);
        if &c.kind == b"IHDR" {
            if let Some(v) = icc {
                chunk(&mut out, b"iCCP", &[&b"ICC profile\0\0"[..], &stored(v)].concat());
            }
            if let Some(v) = &m.exif {
                chunk(&mut out, b"eXIf", v);
            }
            if let Some(v) = &m.xmp {
                chunk(&mut out, b"iTXt", &[XMP, b"\0\0\0\0", v].concat());
            }
        }
    }
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample(m: &Meta) -> Vec<u8> {
        let mut d = SIGNATURE.to_vec();
        chunk(&mut d, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]);
        chunk(&mut d, b"gAMA", &[0, 0, 0, 1]);
        chunk(&mut d, b"IDAT", &stored(&[0, 7]));
        chunk(&mut d, b"IEND", &[]);
        with_meta(&d, m, Some(b"profile")).unwrap()
    }

    #[test]
    fn metadata_comes_out_as_it_went_in() {
        let m = Meta { exif: Some(b"II*\0e".into()), xmp: Some(b"<x/>".into()), iptc: None };
        let d = sample(&m);
        assert_eq!(meta(&d), m);
        assert_eq!(read(&d).unwrap().iter().map(|c| c.kind).collect::<Vec<_>>(), [b"IHDR", b"iCCP", b"eXIf", b"iTXt", b"IDAT", b"IEND"].map(|k| *k));
        assert_eq!(crc(&[b"IEND"]), 0xAE42_6082);
        assert_eq!(stored(b"ab"), [0x78, 1, 1, 2, 0, 0xFD, 0xFF, b'a', b'b', 1, 0x26, 0, 0xC4]);
    }

    #[test]
    fn a_cut_or_wild_file_does_no_harm() {
        let d = sample(&Meta { xmp: Some(vec![b' '; 9]), ..Meta::default() });
        for n in 0..d.len() {
            assert!(read(&d[..n]).is_none(), "{n}");
        }
        for i in 0..d.len() {
            for v in [0, 1, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                meta(&bad);
            }
        }
        assert!(xmp(XMP).is_none() && xmp(&[XMP, b"\0\0en"].concat()).is_none() && xmp(&[XMP, b"\x01\0\0\0x"].concat()).is_none());
    }
}

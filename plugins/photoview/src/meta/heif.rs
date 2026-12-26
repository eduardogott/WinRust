//! HEIC and AVIF: finds the metadata among the items of the file. Read only.
use super::Meta;
use std::ops::Range;

/// The boxes in `r`: name and content.
pub(crate) fn boxes(d: &[u8], r: Range<usize>) -> Vec<([u8; 4], Range<usize>)> {
    let (mut v, mut i) = (Vec::new(), r.start);
    while v.len() < 4096 {
        let Some(h) = d.get(i..i + 8).filter(|_| i + 8 <= r.end) else { break };
        let kind = [h[4], h[5], h[6], h[7]];
        let (head, len) = match u32::from_be_bytes([h[0], h[1], h[2], h[3]]) {
            0 => (8, r.end - i), // to the end
            1 => match d.get(i + 8..i + 16).and_then(|b| usize::try_from(u64::from_be_bytes(b.try_into().ok()?)).ok()) {
                Some(n) => (16, n),
                None => break,
            },
            n => (8, n as usize),
        };
        let Some(end) = i.checked_add(len).filter(|&end| len >= head && end <= r.end) else { break };
        v.push((kind, i + head..end));
        i = end;
    }
    v
}

struct Reader<'a> { d: &'a [u8], at: usize, end: usize }

impl Reader<'_> {
    /// A big-endian number of 0, 2, 4 or 8 bytes.
    fn int(&mut self, size: usize) -> Option<usize> {
        let to = self.at.checked_add(size).filter(|&t| t <= self.end)?;
        let v = self.d.get(self.at..to)?.iter().fold(0u64, |a, &b| a << 8 | b as u64);
        self.at = to;
        usize::try_from(v).ok()
    }
}

/// Numbers of the items of a type; for "mime" the XMP one.
fn items(d: &[u8], iinf: Range<usize>, want: &[u8; 4]) -> Option<Vec<usize>> {
    let mut r = Reader { d, at: iinf.start, end: iinf.end };
    let version = r.int(4)? >> 24;
    r.int(if version == 0 { 2 } else { 4 })?;
    let mut v = Vec::new();
    for (kind, e) in boxes(d, r.at..iinf.end) {
        let mut r = Reader { d, at: e.start, end: e.end };
        let version = r.int(4)? >> 24;
        if &kind != b"infe" || version < 2 {
            continue;
        }
        let id = r.int(if version == 2 { 2 } else { 4 })?;
        r.int(2)?;
        let rest = d.get(r.at..e.end)?;
        if rest.starts_with(want) && (want != b"mime" || rest.windows(19).any(|w| w == b"application/rdf+xml")) {
            v.push(id);
        }
    }
    Some(v)
}

/// The bytes of an item, put together from its parts.
fn item(d: &[u8], iloc: Range<usize>, wanted: usize) -> Option<Vec<u8>> {
    let mut r = Reader { d, at: iloc.start, end: iloc.end };
    let version = r.int(4)? >> 24;
    let sizes = r.int(2)?;
    let size = |shift: usize| sizes >> shift & 15;
    let (offsets, lengths, base, index) = (size(12), size(8), size(4), if version > 0 { size(0) } else { 0 });
    if [offsets, lengths, base, index].iter().any(|s| !matches!(s, 0 | 4 | 8)) {
        return None;
    }
    for _ in 0..r.int(if version < 2 { 2 } else { 4 })? {
        let id = r.int(if version < 2 { 2 } else { 4 })?;
        let method = if version > 0 { r.int(2)? & 15 } else { 0 };
        r.int(2)?;
        let start = r.int(base)?;
        let mut out = Vec::new();
        for _ in 0..r.int(2)? {
            r.int(index)?;
            let (from, len) = (start.checked_add(r.int(offsets)?)?, r.int(lengths)?);
            if id == wanted && method == 0 {
                out.extend(d.get(from..from.checked_add(len)?).filter(|p| out.len() + p.len() <= 16 << 20)?);
            }
        }
        if id == wanted {
            return (!out.is_empty()).then_some(out);
        }
    }
    None
}

pub(crate) fn meta(d: &[u8]) -> Meta {
    let mut m = Meta::default();
    let Some((_, r)) = boxes(d, 0..d.len()).into_iter().find(|b| &b.0 == b"meta") else { return m };
    let inner = boxes(d, (r.start + 4).min(r.end)..r.end);
    let get = |name: &[u8; 4]| inner.iter().find(|b| &b.0 == name).map(|b| b.1.clone());
    let read = |want: &[u8; 4]| {
        let id = *items(d, get(b"iinf")?, want)?.first()?;
        item(d, get(b"iloc")?, id)
    };
    // before the TIFF structure stands how many bytes come between
    m.exif = read(b"Exif").and_then(|v| Some(v.get(4 + u32::from_be_bytes(*v.first_chunk()?) as usize..)?.to_vec()));
    m.xmp = read(b"mime");
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        [&(data.len() as u32 + 8).to_be_bytes()[..], kind, data].concat()
    }

    fn sample() -> Vec<u8> {
        let infe = |id: u8, kind: &[u8]| boxed(b"infe", &[&[2, 0, 0, 0, 0, id, 0, 0], kind].concat());
        let iinf = boxed(b"iinf", &[&[0, 0, 0, 0, 0, 3][..], &infe(1, b"hvc1\0"), &infe(2, b"Exif\0"), &infe(3, b"mime\0application/rdf+xml\0")].concat());
        let place = |id: u8, parts: &[(u32, u32)]| {
            let mut v = vec![0, id, 0, 0, 0, parts.len() as u8];
            parts.iter().for_each(|p| v.extend([p.0.to_be_bytes(), p.1.to_be_bytes()].concat()));
            v
        };
        let build = |at: u32| {
            let iloc = boxed(b"iloc", &[&[0, 0, 0, 0, 0x44, 0, 0, 3][..], &place(1, &[(0, 4)]), &place(2, &[(at, 5), (at + 5, 9)]), &place(3, &[(at + 14, 4)])].concat());
            [boxed(b"ftyp", b"heic"), boxed(b"meta", &[&[0; 4][..], &iinf, &iloc].concat())].concat()
        };
        let head = build(0).len() as u32 + 8;
        [build(head), boxed(b"mdat", b"\0\0\0\x06Exif\0\0II*\0<x/>")].concat()
    }

    #[test]
    fn exif_and_xmp_are_put_together_from_their_parts() {
        let m = meta(&sample());
        assert_eq!((m.exif.unwrap(), m.xmp.unwrap()), (b"II*\0".to_vec(), b"<x/>".to_vec()));
    }

    #[test]
    fn hostile_files_do_no_harm() {
        let d = sample();
        for i in 0..d.len() {
            meta(&d[..i]);
            for v in [0, 1, 0x80, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                meta(&bad);
            }
        }
    }
}

//! IPTC: the caption fields of news photos (IIM records), which JPEG and TIFF keep among the resources of Photoshop.
use std::ops::Range;

/// One field: its record and number, and where its text is.
#[allow(dead_code)]
pub(crate) struct Field { pub(crate) id: (u8, u8), pub(crate) value: Range<usize> }

/// None: not IIM, or something in it cannot be read.
pub(crate) fn fields(d: &[u8]) -> Option<Vec<Field>> {
    let (mut v, mut i) = (Vec::new(), 0);
    while let Some(&[0x1C, record, number, a, b]) = d.get(i..i + 5).and_then(|h| h.first_chunk()) {
        let len = u16::from_be_bytes([a, b]) as usize; // from 0x8000 on it would be the length of a length: never seen in a photo
        let value = i + 5..i + 5 + len;
        if len >= 0x8000 || value.end > d.len() {
            return None;
        }
        i = value.end;
        v.push(Field { id: (record, number), value });
    }
    d[i..].iter().all(|&b| b == 0).then_some(v)
}

/// The resources of a Photoshop block (after its "Photoshop 3.0"): number and where the data is.
pub(crate) fn resources(d: &[u8]) -> Option<Vec<(u16, Range<usize>)>> {
    let (mut v, mut i) = (Vec::new(), 0);
    while i < d.len() && d[i..].iter().any(|&b| b != 0) {
        let h = d.get(i..i + 7)?;
        if !matches!(&h[..4], b"8BIM" | b"8B64" | b"MeSa" | b"AgHg" | b"PHUT" | b"DCSR") {
            return None;
        }
        let name = (1 + h[6] as usize).next_multiple_of(2); // a length and the text, together an even number
        let size = i + 6 + name;
        let len = u32::from_be_bytes(d.get(size..size + 4)?.try_into().ok()?) as usize;
        let data = size + 4..(size + 4).checked_add(len)?;
        if data.end > d.len() {
            return None;
        }
        i = data.end + len % 2;
        v.push((u16::from_be_bytes([h[4], h[5]]), data));
    }
    Some(v)
}

pub(crate) const IIM: u16 = 0x0404;

/// A Photoshop block that holds only these IPTC fields.
pub(crate) fn block(iim: &[u8]) -> Vec<u8> {
    let mut v = b"8BIM\x04\x04\0\0".to_vec();
    v.extend((iim.len() as u32).to_be_bytes());
    v.extend(iim);
    v.resize(v.len().next_multiple_of(2), 0);
    v
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample() -> Vec<u8> {
        let mut v = Vec::new();
        for (n, text) in [(5u8, "Title"), (90, "Paris"), (101, "France"), (120, "A day")] {
            v.extend([0x1C, 2, n, 0, text.len() as u8]);
            v.extend(text.as_bytes());
        }
        v
    }

    #[test]
    fn fields_are_found_in_a_photoshop_block() {
        let d = [&b"8BIM\x04\x25\x03abc\0\0\0\x03xyz\0"[..], &block(&sample())].concat();
        let r = resources(&d).unwrap();
        assert_eq!((r[0].0, &d[r[0].1.clone()], r[1].0), (0x0425, &b"xyz"[..], IIM));
        let iim = &d[r[1].1.clone()];
        let f = fields(iim).unwrap();
        assert_eq!(f.iter().map(|f| f.id.1).collect::<Vec<_>>(), [5, 90, 101, 120]);
        assert_eq!(&iim[f[1].value.clone()], b"Paris");
    }

    #[test]
    fn cut_or_wild_blocks_are_not_read() {
        let d = block(&sample());
        for n in 1..d.len() - 1 {
            assert!(resources(&d[..n]).is_none(), "{n}");
        }
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] = 0xFF;
            for (_, r) in resources(&bad).unwrap_or_default() {
                let _ = fields(&bad[r]);
            }
        }
        assert!(fields(b"\x1C\x02\x5A\0\x09abc").is_none() && fields(b"abc").is_none());
        assert_eq!(fields(b"\0\0").unwrap().len(), 0);
    }
}

//! The place in a GIF: its XMP, an application extension that holds the text as it is, closed by a trailer of 258 bytes
//! which makes it look like the sub-blocks other extensions have.
use super::{Cleaned, Why, blank_xmp};

const XMP: &[u8] = b"\x21\xFF\x0BXMP DataXMP";
const TRAILER: usize = 258;

/// Past the sub-blocks that start at `at`, with the empty one that ends them.
fn blocks(d: &[u8], mut at: usize) -> Result<usize, Why> {
    loop {
        let n = *d.get(at).ok_or(Why::Broken)? as usize;
        at += 1 + n;
        if n == 0 {
            return Ok(at);
        }
    }
}

/// Bytes of the colour table that these flags announce.
fn table(flags: u8) -> usize {
    if flags & 0x80 != 0 { 6 << (flags & 7) } else { 0 }
}

/// The bytes 1, 255, 254 .. 0, 0.
fn is_trailer(v: &[u8]) -> bool {
    v.len() == TRAILER && v[0] == 1 && v[TRAILER - 1] == 0 && v[1..TRAILER - 1].iter().rev().enumerate().all(|(i, &b)| b as usize == i)
}

pub(super) fn clean(d: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    if !d.starts_with(b"GIF87a") && !d.starts_with(b"GIF89a") {
        return Err(Why::Broken);
    }
    let mut at = 13 + table(*d.get(10).ok_or(Why::Broken)?);
    loop {
        match d.get(at).ok_or(Why::Broken)? {
            0x3B => {
                c.unchecked |= d[at + 1..].iter().any(|&b| b != 0);
                return Ok(());
            }
            0x21 if d[at..].starts_with(XMP) => {
                let from = at + XMP.len();
                let end = blocks(d, from)?;
                let text = end.checked_sub(TRAILER).filter(|&t| t >= from && is_trailer(&d[t..end])).ok_or(Why::Unsupported)?;
                blank_xmp(&mut d[from..text], c)?;
                at = end;
            }
            0x21 => at = blocks(d, at + 2)?,
            0x2C => {
                let flags = *d.get(at + 9).ok_or(Why::Broken)?;
                at = blocks(d, at + 11 + table(flags))?; // the descriptor and the smallest code size
            }
            _ => return Err(Why::Broken),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::xmp::tests::SAMPLE;
    use super::super::clean as remove;

    fn sample(xmp: &[u8]) -> Vec<u8> {
        let mut d = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xFF\xFF\xFF".to_vec();
        d.extend(XMP);
        d.extend(xmp);
        d.push(1);
        d.extend((0..=255u8).rev());
        d.push(0);
        d.extend(b"\x21\xF9\x04\0\0\0\0\0");
        d.extend(b"\x2C\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3B");
        d
    }

    #[test]
    fn a_gif_loses_the_place_of_its_xmp() {
        let was = sample(SAMPLE.as_bytes());
        let mut d = was.clone();
        let c = remove(&mut d).unwrap();
        assert!(c.removed >= 4 && !c.unchecked, "{c:?}");
        assert_eq!(d.len(), was.len());
        assert!(!d.windows(5).any(|w| w == b"48,51" || w == b"Paris"));
        assert_eq!(&d[d.len() - 300..], &was[was.len() - 300..]);
        assert_eq!(remove(&mut d), Ok(Cleaned::default()));
    }

    #[test]
    fn what_cannot_be_read_is_refused_and_does_no_harm() {
        assert_eq!(remove(&mut b"GIF89a".to_vec()), Err(Why::Broken));
        assert_eq!(remove(&mut sample(b"<a:b")), Err(Why::Broken));
        let d = sample(SAMPLE.as_bytes());
        for i in 0..d.len() {
            assert!(remove(&mut d[..i].to_vec()).is_err(), "{i}");
            for v in [0, 1, 0x21, 0x2C, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                let _ = remove(&mut bad);
            }
        }
    }
}

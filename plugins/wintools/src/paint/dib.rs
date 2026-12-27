//! The clipboard's picture without a file header (CF_DIB, CF_DIBV5): as a .bmp file for the decoder, and made from pixels.
use super::canvas::Canvas;
use super::files::opaque;

fn long(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// `dib` with the header that makes it a .bmp file; None: not a picture.
pub fn to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let head = long(dib, 0)? as usize;
    let extra = match head {
        12 => {
            let bits = u16::from_le_bytes(dib.get(10..12)?.try_into().ok()?);
            if bits <= 8 { 3usize << bits } else { 0 }
        }
        40..=1000 => {
            let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?);
            let (kind, used) = (long(dib, 16)?, long(dib, 32)? as usize);
            // the masks follow only the old header, the newer ones hold them
            let masks = match (head, kind) {
                (40, 3) => 12,
                (40, 6) => 16,
                _ => 0,
            };
            let colours = if used == 0 && bits <= 8 { 1usize << bits } else { used };
            masks + colours.checked_mul(4)?
        }
        _ => return None,
    };
    let start = 14usize.checked_add(head)?.checked_add(extra)?;
    let all = dib.len().checked_add(14)?;
    if start >= all {
        return None;
    }
    let mut out = Vec::new();
    out.try_reserve_exact(all).ok()?;
    out.extend(b"BM");
    out.extend(u32::try_from(all).ok()?.to_le_bytes());
    out.extend([0; 4]);
    out.extend(u32::try_from(start).ok()?.to_le_bytes());
    out.extend(dib);
    Some(out)
}

/// 24 bits a pixel, which every program reads the same way; transparent parts on white. None: too large.
pub fn from_canvas(c: &Canvas) -> Option<Vec<u8>> {
    let stride = (c.w as usize * 3).div_ceil(4) * 4;
    let size = stride.checked_mul(c.h as usize).filter(|n| *n <= i32::MAX as usize - 40)?;
    let mut out = Vec::new();
    out.try_reserve_exact(40 + size).ok()?;
    for v in [40, c.w as u32, c.h as u32, 1 | 24 << 16, 0, size as u32, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for y in (0..c.h).rev() {
        c.row(y, 0, c.w).iter().for_each(|p| out.extend(&opaque(*p).to_le_bytes()[..3]));
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixels_start_after_header_masks_and_colours() {
        let dib = |head: u32, bits: u16, kind: u32, used: u32| {
            let mut b = vec![0u8; 2000];
            b[..4].copy_from_slice(&head.to_le_bytes());
            b[if head == 12 { 10 } else { 14 }..][..2].copy_from_slice(&bits.to_le_bytes());
            if head > 12 {
                b[16..20].copy_from_slice(&kind.to_le_bytes());
                b[32..36].copy_from_slice(&used.to_le_bytes());
            }
            to_bmp(&b).map(|f| (long(&f, 10).unwrap(), long(&f, 2).unwrap(), f.len()))
        };
        assert_eq!(dib(40, 24, 0, 0), Some((54, 2014, 2014)));
        assert_eq!(dib(40, 32, 3, 0).unwrap().0, 66);
        assert_eq!(dib(124, 32, 3, 0).unwrap().0, 138);
        assert_eq!(dib(40, 8, 0, 0).unwrap().0, 54 + 1024);
        assert_eq!(dib(40, 4, 0, 5).unwrap().0, 54 + 20);
        assert_eq!(dib(12, 1, 0, 0).unwrap().0, 26 + 6);
        assert_eq!([dib(13, 24, 0, 0), dib(40, 8, 0, u32::MAX), dib(u32::MAX, 8, 0, 0)], [None; 3]);
        assert!(to_bmp(&[]).is_none() && to_bmp(&[40, 0, 0, 0, 1]).is_none());
    }

    #[test]
    fn lines_go_from_the_bottom_and_end_on_four_bytes() {
        let c = Canvas { w: 1, h: 2, px: vec![0xFF11_2233, 0] };
        let d = from_canvas(&c).unwrap();
        assert_eq!(d[40..], [255, 255, 255, 0, 0x33, 0x22, 0x11, 0]);
        assert_eq!((long(&d, 4), long(&d, 8), long(&d, 20)), (Some(1), Some(2), Some(8)));
    }
}

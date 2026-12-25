//! The bytes of the clipboard formats. A bitmap is written straight into the clipboard's own memory: it can be a gigabyte.
use windows_sys::Win32::Graphics::Gdi::{BI_BITFIELDS, BI_RGB, BITMAPINFOHEADER, BITMAPV5HEADER, LCS_GM_IMAGES};

const SRGB: u32 = 0x7352_4742; // 'sRGB'
pub(super) const DIB: usize = size_of::<BITMAPINFOHEADER>();
pub(super) const DIB_V5: usize = size_of::<BITMAPV5HEADER>();

fn header<T>(h: &T, out: &mut [u8]) {
    assert!(out.len() >= size_of::<T>());
    unsafe { std::ptr::copy_nonoverlapping((h as *const T).cast(), out.as_mut_ptr(), size_of::<T>()) };
}

/// Clipboard bitmaps are stored from the bottom row up: many programs cannot read the other order.
fn rows(px: &[u8], w: i32, out: &mut [u8], f: impl Fn(&[u8; 4]) -> [u8; 4]) {
    let stride = w as usize * 4;
    for (to, from) in out.chunks_exact_mut(stride).zip(px.chunks_exact(stride).rev()) {
        for (o, p) in to.as_chunks_mut::<4>().0.iter_mut().zip(from.as_chunks::<4>().0) {
            *o = f(p);
        }
    }
}

/// CF_DIB: opaque, what was transparent is white. `px` is premultiplied BGRA from the top row down.
pub(super) fn dib(px: &[u8], w: i32, h: i32, out: &mut [u8]) {
    let head = BITMAPINFOHEADER { biSize: DIB as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, biSizeImage: (w as u32 * 4).wrapping_mul(h as u32), ..Default::default() };
    header(&head, out);
    rows(px, w, &mut out[DIB..], |p| match p[3] {
        255 => *p,
        a => {
            let white = |c: u8| (c as u16 + 255 - a as u16).min(255) as u8;
            [white(p[0]), white(p[1]), white(p[2]), 255]
        }
    });
}

/// CF_DIBV5 with straight alpha.
pub(super) fn dib_v5(px: &[u8], w: i32, h: i32, out: &mut [u8]) {
    let head = BITMAPV5HEADER {
        bV5Size: DIB_V5 as u32,
        bV5Width: w,
        bV5Height: h,
        bV5Planes: 1,
        bV5BitCount: 32,
        bV5Compression: BI_BITFIELDS,
        bV5SizeImage: (w as u32 * 4).wrapping_mul(h as u32),
        bV5RedMask: 0x00FF_0000,
        bV5GreenMask: 0x0000_FF00,
        bV5BlueMask: 0x0000_00FF,
        bV5AlphaMask: 0xFF00_0000,
        bV5CSType: SRGB,
        bV5Intent: LCS_GM_IMAGES as u32,
        ..Default::default()
    };
    header(&head, out);
    rows(px, w, &mut out[DIB_V5..], straight);
}

/// A premultiplied pixel with the colour it had before.
fn straight(p: &[u8; 4]) -> [u8; 4] {
    let a = p[3] as u32;
    match a {
        255 => *p,
        0 => [0; 4],
        _ => {
            let c = |v: u8| ((v as u32 * 255 + a / 2) / a).min(255) as u8;
            [c(p[0]), c(p[1]), c(p[2]), p[3]]
        }
    }
}

/// The whole picture with straight alpha, for the PNG.
pub(super) fn straightened(px: &mut [u8]) {
    for p in px.as_chunks_mut::<4>().0 {
        *p = straight(p);
    }
}

/// CF_HDROP for one file: a DROPFILES of 20 bytes, the path, and an empty one that ends the list.
pub(super) fn hdrop(path: &[u16]) -> Vec<u8> {
    let mut v = 20u32.to_le_bytes().to_vec();
    v.extend([0; 12]); // the drop point, not used here
    v.extend(1u32.to_le_bytes()); // UTF-16
    v.extend(path.iter().chain(&[0, 0]).flat_map(|c| c.to_le_bytes()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX: [[u8; 4]; 4] = [[1, 2, 3, 255], [0, 0, 128, 128], [9, 9, 9, 255], [0, 0, 0, 0]];

    #[test]
    fn a_dib_is_bottom_up_and_opaque_over_white() {
        let mut out = vec![0; DIB + 16];
        dib(&PX.concat(), 2, 2, &mut out);
        assert_eq!(out[..12], [40, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(out[DIB..], [[9, 9, 9, 255], [255, 255, 255, 255], [1, 2, 3, 255], [127, 127, 255, 255]].concat());
    }

    #[test]
    fn a_v5_bitmap_keeps_the_alpha_and_the_full_colour() {
        let mut out = vec![0; DIB_V5 + 16];
        dib_v5(&PX.concat(), 2, 2, &mut out);
        assert_eq!((DIB_V5, out[0]), (124, 124));
        assert_eq!(out[DIB_V5..], [[9, 9, 9, 255], [0, 0, 0, 0], [1, 2, 3, 255], [0, 0, 255, 128]].concat());
        let mut px = PX.concat();
        straightened(&mut px);
        assert_eq!(px[4..8], [0, 0, 255, 128]);
    }

    #[test]
    fn a_file_list_has_its_header_and_two_ends() {
        let v = hdrop(&[b'C' as u16, b':' as u16]);
        assert_eq!(v, [&[20, 0, 0, 0][..], &[0; 12], &[1, 0, 0, 0], &[b'C', 0, b':', 0, 0, 0, 0, 0]].concat());
    }
}

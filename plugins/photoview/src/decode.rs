// Decodes any picture Windows has a codec for into top-down opaque BGRA, rotated by its EXIF orientation,
// transparent pixels composited over `bg` (BGR).
use crate::anim::Film;
use std::{fs::File, os::windows::io::AsRawHandle, path::Path};
use windows::{
    Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::{StructuredStorage::CreateStreamOnHGlobal, *}},
    core::*,
};

pub struct Img {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
    pub alpha: bool, // parts of the file's picture are transparent; here they are blended with the background
}

impl Img {
    /// Premultiplied BGRA over `bg`.
    pub fn over(w: i32, h: i32, mut bgra: Vec<u8>, bg: [u8; 3]) -> Img {
        let alpha = composite_over(&mut bgra, bg) > 0;
        Img { w, h, bgra, alpha }
    }
}

/// What a file has to show.
pub struct Loaded {
    pub img: Img,
    pub pages: u32,                // of a TIFF, 1 for anything else
    pub film: Option<(Film, u32)>, // the rest of an animation, and how long its first frame stays (ms)
    pub kind: GUID,                // the container format: the name of a file can lie
}

pub const MAX_PIXELS: u64 = 250_000_000; // 1 GB of pixels, past any camera; also keeps w * 4 and i32 sizes from overflowing

/// Call once on every thread that decodes.
pub fn com_init() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// EXIF orientation (1..8) -> the WIC transform that makes the picture upright.
fn transform(orientation: u16) -> i32 {
    match orientation {
        2 => 8,      // mirrored
        3 => 2,      // 180
        4 => 16,     // mirrored vertically
        5 => 1 | 8,  // transpose
        6 => 1,      // 90 clockwise
        7 => 3 | 8,  // transverse
        8 => 3,      // 90 counter-clockwise
        _ => 0,
    }
}

pub struct Opened { pub factory: IWICImagingFactory, pub decoder: IWICBitmapDecoder, pub format: GUID }

pub fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn open(path: &Path) -> Result<Opened> {
    unsafe {
        let factory = factory()?;
        let decoder = factory.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let format = decoder.GetContainerFormat()?;
        Ok(Opened { factory, decoder, format })
    }
}

impl Opened {
    fn can_be_animated(&self) -> bool {
        self.format == GUID_ContainerFormatGif || self.format == GUID_ContainerFormatWebp
    }

    fn pages(&self) -> Result<u32> {
        if self.format == GUID_ContainerFormatTiff { Ok(unsafe { self.decoder.GetFrameCount() }?.max(1)) } else { Ok(1) }
    }

    pub fn frame(&self, page: u32) -> Result<IWICBitmapFrameDecode> {
        unsafe { self.decoder.GetFrame(page.min(self.pages()? - 1)) }
    }

    fn page(&self, page: u32) -> Result<(i32, i32, Vec<u8>)> {
        self.upright(&self.frame(page)?, &GUID_WICPixelFormat32bppPBGRA, 4)
    }
}

/// The picture of a file, page `page` of a TIFF.
pub fn load(path: &Path, page: u32, bg: [u8; 3]) -> Result<Loaded> {
    let o = open(path)?;
    if o.can_be_animated() {
        if let Some(mut film) = animated(&o.factory, path) {
            if let Some((img, delay)) = film.first() {
                return Ok(Loaded { img, pages: 1, film: Some((film, delay)).filter(|(m, _)| m.frames() > 1), kind: o.format });
            }
        }
    }
    let (w, h, px) = o.page(page)?;
    Ok(Loaded { img: Img::over(w, h, px, bg), pages: o.pages()?, film: None, kind: o.format })
}

/// The same picture as premultiplied BGRA with its own transparency; `frame` of an animation.
pub fn transparent(path: &Path, page: u32, frame: Option<u32>) -> Result<Img> {
    let o = open(path)?;
    let film = if o.can_be_animated() { animated(&o.factory, path) } else { None };
    let (w, h, bgra) = match film.and_then(|f| f.canvas_at(frame.unwrap_or(0))) {
        Some(c) => c,
        None => o.page(page)?,
    };
    Ok(Img { w, h, bgra, alpha: true })
}

/// An animation keeps its file open while it is shown. Through a handle of ours, which lets others delete, rename and
/// replace the file meanwhile; WIC's own does not.
fn animated(f: &IWICImagingFactory, path: &Path) -> Option<Film> {
    let file = File::open(path).ok()?;
    let dec = unsafe { f.CreateDecoderFromFileHandle(file.as_raw_handle() as usize, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()? };
    Film::open(f, &dec, file)
}

impl Opened {
    /// Width, height and the pixels in `format` (`size` bytes each) of the picture turned as its EXIF says.
    pub fn upright(&self, frame: &IWICBitmapFrameDecode, format: &GUID, size: usize) -> Result<(i32, i32, Vec<u8>)> {
        unsafe {
            let f = &self.factory;
            // the decoder of TIFF does not turn the picture either; the one of HEIC does
            let tag = if self.format == GUID_ContainerFormatTiff { w!("/ifd/{ushort=274}") } else { w!("/app1/ifd/{ushort=274}") };
            let orientation = frame
                .GetMetadataQueryReader()
                .and_then(|q| {
                    let mut v = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::default();
                    q.GetMetadataByName(tag, &mut v)?;
                    u16::try_from(&v)
                })
                .unwrap_or(1);
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(frame, format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut src: IWICBitmapSource = conv.cast()?;
            let (mut w, mut h) = (0u32, 0u32);
            src.GetSize(&mut w, &mut h)?;
            if w as u64 * h as u64 > MAX_PIXELS || w as usize * size > i32::MAX as usize {
                // the release build aborts on a failed allocation: refuse instead
                return Err(Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY));
            }
            let t = transform(orientation);
            if t != 0 {
                // decoded once into memory: the rotator asks pixel by pixel, and straight from a decoder each can cost a whole line
                let whole = f.CreateBitmapFromSource(&src, WICBitmapCacheOnLoad)?;
                let r = f.CreateBitmapFlipRotator()?;
                r.Initialize(&whole, WICBitmapTransformOptions(t))?;
                src = r.cast()?;
                src.GetSize(&mut w, &mut h)?; // a quarter turn swaps them
            }
            let mut px = vec![0u8; w as usize * h as usize * size];
            src.CopyPixels(std::ptr::null(), w * size as u32, &mut px)?;
            Ok((w as i32, h as i32, px))
        }
    }
}

/// Premultiplied BGRA made opaque over `bg`: colour + bg * (1 - alpha). Returns how many pixels needed blending.
/// An opaque pixel (every JPEG, most photos) is already its own result and is skipped.
fn composite_over(bgra: &mut [u8], bg: [u8; 3]) -> usize {
    let mut blended = 0;
    for p in bgra.as_chunks_mut::<4>().0 {
        if p[3] == 255 {
            continue;
        }
        blended += 1;
        let inv = 255 - p[3] as u32;
        for c in 0..3 {
            p[c] = (p[c] as u32 + bg[c] as u32 * inv / 255).min(255) as u8;
        }
        p[3] = 255;
    }
    blended
}

/// Copies a top-down `rw` x `rh` BGRA rectangle starting at `(rx, ry)` from a `sw`-wide image into `out`.
pub fn crop_bgra(src: &[u8], sw: i32, rx: i32, ry: i32, rw: i32, rh: i32, out: &mut Vec<u8>) {
    let row_bytes = rw as usize * 4;
    let total = row_bytes * rh as usize;
    out.resize(total, 0);
    let src_stride = sw as usize * 4;
    let x_off = rx as usize * 4;
    for y in 0..rh as usize {
        let s = (ry as usize + y) * src_stride + x_off;
        let d = y * row_bytes;
        out[d..d + row_bytes].copy_from_slice(&src[s..s + row_bytes]);
    }
}

/// Scales the rectangle `(rx, ry, rw, rh)` of `img` to `dw` x `dh` with WIC's high-quality cubic filter
/// (Fant on a Windows without it): keeps wide/large pictures crisp without copying or scaling off-screen pixels.
pub fn scaled_rect(img: &Img, rx: i32, ry: i32, rw: i32, rh: i32, dw: i32, dh: i32) -> Option<Vec<u8>> {
    if rw <= 0 || rh <= 0 || dw <= 0 || dh <= 0 || rx < 0 || ry < 0 || rx + rw > img.w || ry + rh > img.h {
        return None;
    }
    let mut crop = Vec::new();
    let src_px = if rx == 0 && ry == 0 && rw == img.w && rh == img.h {
        img.bgra.as_slice()
    } else {
        crop_bgra(&img.bgra, img.w, rx, ry, rw, rh, &mut crop);
        crop.as_slice()
    };
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bmp = f.CreateBitmapFromMemory(rw as u32, rh as u32, &GUID_WICPixelFormat32bppBGRA, rw as u32 * 4, src_px).ok()?;
        let sc = f.CreateBitmapScaler().ok()?;
        if sc.Initialize(&bmp, dw as u32, dh as u32, WICBitmapInterpolationModeHighQualityCubic).is_err() {
            sc.Initialize(&bmp, dw as u32, dh as u32, WICBitmapInterpolationModeFant).ok()?;
        }
        let mut out = vec![0u8; dw as usize * dh as usize * 4];
        sc.CopyPixels(std::ptr::null(), dw as u32 * 4, &mut out).ok()?;
        Some(out)
    }
}

/// A PNG file of BGRA pixels with straight alpha.
pub fn png(px: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = CreateStreamOnHGlobal(Default::default(), true)?;
        let enc = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(|| Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        frame.WriteSource(&f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, px)?, std::ptr::null())?;
        frame.Commit()?;
        enc.Commit()?;
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut out = vec![0; size as usize];
        stream.Read(out.as_mut_ptr().cast(), size as u32, None).ok()?;
        Ok(out)
    }
}

/// `img` scaled to `w` x `h` with WIC's high-quality cubic filter (Fant on a Windows without it): a big photo shown
/// small stays sharp and smooth, where GDI's halftone left it soft and jagged.
#[cfg(test)]
pub fn scaled(img: &Img, w: i32, h: i32) -> Option<Vec<u8>> {
    scaled_rect(img, 0, 0, img.w, img.h, w, h)
}

/// `img` turned a quarter clockwise (`cw`) or counter-clockwise: for a photo the camera saved the wrong way up.
pub fn turned(img: &Img, cw: bool) -> Img {
    Img { w: img.h, h: img.w, bgra: quarter::<4>(&img.bgra, img.w as usize, img.h as usize, cw), alpha: img.alpha }
}

/// The pixels, `N` bytes each, turned a quarter.
pub fn quarter<const N: usize>(px: &[u8], w: usize, h: usize, cw: bool) -> Vec<u8> {
    let mut out = vec![0u8; px.len()];
    // Read four scanlines together to write four adjacent pixels per destination row.
    let src = px.as_chunks::<N>().0;
    let dst = out.as_chunks_mut::<N>().0;
    let end = h / 4 * 4;
    for y in (0..end).step_by(4) {
        let nx = if cw { h - y - 4 } else { y };
        let row = |i: usize| &src[i * w..(i + 1) * w];
        let (a, b, c, d) = (row(y), row(y + 1), row(y + 2), row(y + 3));
        for x in 0..w {
            let ny = if cw { x } else { w - 1 - x };
            let pos = ny * h + nx;
            let pixels = if cw { [d[x], c[x], b[x], a[x]] } else { [a[x], b[x], c[x], d[x]] };
            dst[pos..pos + 4].copy_from_slice(&pixels);
        }
    }
    for y in end..h {
        for x in 0..w {
            let (nx, ny) = if cw { (h - 1 - y, x) } else { (y, w - 1 - x) };
            dst[ny * h + nx] = src[y * w + x];
        }
    }
    out
}

/// `img` after `turns` quarter turns clockwise.
pub fn turned_by(img: Img, turns: u8) -> Img {
    match turns & 3 {
        0 => img,
        1 => turned(&img, true),
        2 => turned(&turned(&img, true), true),
        _ => turned(&img, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2x1 PNG, left pixel opaque red, right pixel fully transparent: the right one must come out as the background.
    #[test]
    fn decodes_png_and_composites_alpha_over_background() {
        // 8-bit RGBA, no interlace; IDAT built by hand (stored deflate block) so the test needs no image file.
        fn crc(d: &[u8]) -> u32 {
            let mut c = !0u32;
            for &b in d {
                c ^= b as u32;
                for _ in 0..8 {
                    c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, ty: &[u8], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let mut body = ty.to_vec();
            body.extend(data);
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
        let raw = [0u8, 255, 0, 0, 255, 0, 0, 0, 0]; // filter 0, red opaque, transparent
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        let mut z = vec![0x78, 0x01, 0x01, raw.len() as u8, 0, !(raw.len() as u8), 0xFF];
        z.extend(raw);
        z.extend(((b << 16) | a).to_be_bytes());
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        chunk(&mut png, b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
        chunk(&mut png, b"IDAT", &z);
        chunk(&mut png, b"IEND", &[]);
        let p = std::env::temp_dir().join("photoview-test.png");
        std::fs::write(&p, png).unwrap();
        com_init();
        let img = load(&p, 0, [10, 20, 30]).unwrap().img;
        let own = transparent(&p, 0, None).unwrap();
        let _ = std::fs::remove_file(p);
        assert_eq!((img.w, img.h, img.alpha), (2, 1, true));
        assert_eq!(img.bgra[..4], [0, 0, 255, 255]); // BGRA of opaque red
        assert_eq!(img.bgra[4..8], [10, 20, 30, 255]); // the background, as given (BGR)
        assert_eq!(own.bgra, [0, 0, 255, 255, 0, 0, 0, 0]); // for the clipboard: still transparent
        let again = std::env::temp_dir().join("photoview-test-again.png");
        std::fs::write(&again, super::png(&own.bgra, 2, 1).unwrap()).unwrap();
        assert_eq!(transparent(&again, 0, None).unwrap().bgra, own.bgra);
        let _ = std::fs::remove_file(again);
    }

    #[test]
    fn compositing_blends_only_translucent_pixels_and_matches_the_full_formula() {
        let bg = [24, 22, 22];
        let mut px: Vec<u8> = (0..=255u8).flat_map(|a| (0..=255u8).flat_map(move |v| [v, v.wrapping_mul(7), v.wrapping_add(91), a])).collect();
        let mut expected = px.clone();
        for p in expected.as_chunks_mut::<4>().0 {
            let inv = 255 - p[3] as u32;
            for c in 0..3 {
                p[c] = (p[c] as u32 + bg[c] as u32 * inv / 255).min(255) as u8;
            }
            p[3] = 255;
        }
        assert_eq!(composite_over(&mut px, bg), 255 * 256); // every alpha but 255
        assert_eq!(px, expected);
        let mut opaque = [9u8, 8, 7, 255].repeat(1000);
        assert_eq!(composite_over(&mut opaque, bg), 0, "an opaque photo needs no blending");
        assert_eq!(opaque, [9u8, 8, 7, 255].repeat(1000));
    }

    #[test]
    fn shrinking_keeps_the_colour_and_the_size() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let img = Img { w: 64, h: 48, bgra: [40u8, 120, 200, 255].repeat(64 * 48), alpha: false };
        let out = scaled(&img, 16, 12).expect("WIC scaler");
        assert_eq!(out.len(), 16 * 12 * 4);
        assert!(out.as_chunks::<4>().0.iter().all(|p| p.iter().zip([40u8, 120, 200, 255]).all(|(&a, b)| a.abs_diff(b) <= 1)), "a flat colour stays flat");
    }

    #[test]
    fn scaling_a_cropped_region_keeps_its_colour_and_size() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let (w, h) = (64, 32);
        let mut bgra = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let c = if x < 32 { [0u8, 0, 255, 255] } else { [255u8, 0, 0, 255] };
                let o = (y * w + x) * 4;
                bgra[o..o + 4].copy_from_slice(&c);
            }
        }
        let img = Img { w: w as i32, h: h as i32, bgra, alpha: false };
        let right = scaled_rect(&img, 32, 0, 32, 32, 16, 16).expect("WIC crop scaler");
        assert_eq!(right.len(), 16 * 16 * 4);
        assert!(right.as_chunks::<4>().0.iter().all(|p| p.iter().zip([255u8, 0, 0, 255]).all(|(&a, b)| a.abs_diff(b) <= 1)), "cropped right half stays blue");
        assert_eq!(scaled_rect(&img, 40, 0, 32, 32, 16, 16), None);
    }

    #[test]
    fn quarter_turns_preserve_every_pixel_across_partial_bands() {
        let (w, h) = (67, 35);
        let bgra = (0..w * h).flat_map(|i| [i as u8, (i >> 8) as u8, 42, 255]).collect();
        let img = Img { w, h, bgra, alpha: false };
        for cw in [true, false] {
            let rotated = turned(&img, cw);
            assert_eq!((rotated.w, rotated.h), (h, w));
            for (i, pixel) in rotated.bgra.chunks_exact(4).enumerate() {
                let (x, y) = (i as i32 % h, i as i32 / h);
                let original = if cw { (h - 1 - x) * w + y } else { x * w + (w - 1 - y) };
                assert_eq!(pixel, [original as u8, (original >> 8) as u8, 42, 255]);
            }
        }
    }

    #[test]
    fn a_quarter_turn_moves_the_corners() {
        let px = |v: u8| [v, v, v, 255];
        let img = Img { w: 2, h: 1, bgra: [px(1), px(2)].concat(), alpha: false }; // one row: 1 2
        let cw = turned(&img, true);
        assert_eq!((cw.w, cw.h), (1, 2));
        assert_eq!(cw.bgra, [px(1), px(2)].concat()); // turned right, the row stands up: 1 on top
        let ccw = turned(&img, false);
        assert_eq!(ccw.bgra, [px(2), px(1)].concat()); // turned left: 2 on top
        let back = turned(&cw, false);
        assert_eq!((back.w, back.h), (2, 1));
        assert_eq!(back.bgra, img.bgra);
    }
}

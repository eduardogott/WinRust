//! Pictures from bytes and back, with the decoders and encoders of Windows (WIC).
use super::canvas::{Canvas, fits};
use super::{texts, transform};
use std::path::Path;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_OUTOFMEMORY},
        Graphics::Imaging::*,
        System::{Com::{*, StructuredStorage::{CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2}}, Variant::VARIANT},
    },
    core::*,
};

/// What can be written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format { Png, Jpeg, Bmp }

impl Format {
    pub fn of(p: &Path) -> Option<Format> {
        match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" => Some(Format::Png),
            "jpg" | "jpeg" | "jpe" | "jfif" => Some(Format::Jpeg),
            "bmp" | "dib" => Some(Format::Bmp),
            _ => None,
        }
    }

    fn container(self) -> GUID {
        match self {
            Format::Png => GUID_ContainerFormatPng,
            Format::Jpeg => GUID_ContainerFormatJpeg,
            Format::Bmp => GUID_ContainerFormatBmp,
        }
    }
}

/// No file larger than this is read.
const MAX_FILE: u64 = 1 << 30;

/// Call once on a thread that uses the functions below.
pub fn com_init() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// The picture in a file, upright. Err: what to tell.
pub fn read(p: &Path) -> std::result::Result<Canvas, String> {
    let said = |e: std::io::Error| e.to_string();
    if std::fs::metadata(p).map_err(said)?.len() > MAX_FILE {
        return Err(texts::no_memory().into());
    }
    decode(&std::fs::read(p).map_err(said)?)
}

pub fn decode(bytes: &[u8]) -> std::result::Result<Canvas, String> {
    decoded(bytes).map_err(|e| if e.code() == E_OUTOFMEMORY { texts::no_memory().into() } else { e.message() })
}

fn no_memory() -> Error {
    Error::from_hresult(E_OUTOFMEMORY)
}

/// The EXIF orientation. HEIC and the like are turned by their decoder already.
fn orientation(frame: &IWICBitmapFrameDecode, format: GUID) -> u16 {
    let tag = if format == GUID_ContainerFormatTiff { w!("/ifd/{ushort=274}") } else { w!("/app1/ifd/{ushort=274}") };
    let read = || unsafe {
        let mut v = StructuredStorage::PROPVARIANT::default();
        frame.GetMetadataQueryReader()?.GetMetadataByName(tag, &mut v)?;
        u16::try_from(&v)
    };
    read().unwrap_or(1)
}

fn decoded(bytes: &[u8]) -> Result<Canvas> {
    unsafe {
        let f = factory()?;
        let stream = f.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = f.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        if !fits(w as i64, h as i64) {
            return Err(no_memory());
        }
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut c = Canvas::new(w as i32, h as i32, 0).ok_or_else(no_memory)?;
        let buf = std::slice::from_raw_parts_mut(c.px.as_mut_ptr().cast::<u8>(), c.px.len() * 4);
        conv.CopyPixels(std::ptr::null(), w * 4, buf)?;
        if c.px.iter().all(|p| p >> 24 == 0) && decoder.GetContainerFormat()? == GUID_ContainerFormatBmp {
            c.px.iter_mut().for_each(|p| *p |= 0xFF00_0000); // programs that leave the fourth byte alone
        }
        transform::upright(c, orientation(&frame, decoder.GetContainerFormat()?)).ok_or_else(no_memory)
    }
}

/// The file with the picture. Without transparency in the format, or the picture, what is transparent becomes white.
pub fn encode(c: &Canvas, format: Format) -> Result<Vec<u8>> {
    let alpha = format == Format::Png && c.has_alpha();
    unsafe {
        let f = factory()?;
        let stream = CreateStreamOnHGlobal(Default::default(), true)?;
        let enc = f.CreateEncoder(&format.container(), std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut bag) = (None, None);
        enc.CreateNewFrame(&mut frame, &mut bag)?;
        let frame = frame.ok_or_else(|| Error::from_hresult(E_FAIL))?;
        if let Some(b) = bag.as_ref().filter(|_| format == Format::Jpeg) {
            option(b, "ImageQuality", VARIANT::from(0.92f32));
            option(b, "JpegYCrCbSubsampling", VARIANT::from(WICJpegYCrCbSubsampling444.0 as u8)); // thin coloured lines stay sharp
        }
        frame.Initialize(bag.as_ref())?;
        frame.SetSize(c.w as u32, c.h as u32)?;
        let own = if alpha { GUID_WICPixelFormat32bppBGRA } else { GUID_WICPixelFormat24bppBGR };
        let mut taken = own;
        frame.SetPixelFormat(&mut taken)?;
        if taken != own {
            return Err(Error::from_hresult(E_FAIL));
        }
        let mut line = Vec::new();
        for y in 0..c.h {
            line.clear();
            for p in c.row(y, 0, c.w) {
                if alpha {
                    line.extend(p.to_le_bytes());
                } else {
                    line.extend(&opaque(*p).to_le_bytes()[..3]);
                }
            }
            frame.WritePixels(1, line.len() as u32, &line)?;
        }
        frame.Commit()?;
        enc.Commit()?;
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let size = u32::try_from(size).map_err(|_| no_memory())?;
        let mut out = Vec::new();
        out.try_reserve_exact(size as usize).map_err(|_| no_memory())?;
        out.resize(size as usize, 0);
        let mut got = 0;
        stream.Read(out.as_mut_ptr().cast(), size, Some(&mut got)).ok()?;
        if got != size { Err(Error::from_hresult(E_FAIL)) } else { Ok(out) }
    }
}

/// On white.
pub fn opaque(p: u32) -> u32 {
    if p >> 24 == 255 { p } else { super::canvas::blend(super::canvas::WHITE, p, 255) }
}

fn option(bag: &IPropertyBag2, name: &str, v: VARIANT) {
    let mut name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let p = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
    let _ = unsafe { bag.Write(1, &p, &v) }; // an encoder without it uses its own default
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::WHITE;

    #[test]
    fn the_name_tells_the_format() {
        let f = |s: &str| Format::of(Path::new(s));
        assert_eq!([f("a.PNG"), f("a.jpeg"), f("b.x.bmp"), f("a.gif"), f("a"), f(".png")], [Some(Format::Png), Some(Format::Jpeg), Some(Format::Bmp), None, None, None]);
    }

    #[cfg(windows)]
    #[test]
    fn what_is_written_can_be_read_again() {
        com_init();
        let mut c = Canvas::new(5, 3, WHITE).unwrap();
        c.px[0] = 0xFF10_2030;
        c.px[7] = 0x80FF_0000;
        assert_eq!(decode(&encode(&c, Format::Png).unwrap()).unwrap(), c);
        let mut flat = c.clone();
        flat.over_white();
        assert_eq!(decode(&encode(&c, Format::Bmp).unwrap()).unwrap(), flat);
        let j = decode(&encode(&Canvas::new(40, 30, 0).unwrap(), Format::Jpeg).unwrap()).unwrap();
        assert!((j.w, j.h) == (40, 30) && j.px.iter().all(|p| *p == WHITE), "nothing on JPEG is white");
        assert!(decode(b"not a picture").is_err() && decode(&[]).is_err());
    }

    /// 60000 x 60000 in the header of a BMP: refused before memory is asked for.
    #[cfg(windows)]
    #[test]
    fn a_huge_picture_is_refused_politely() {
        com_init();
        let mut b = encode(&Canvas::new(4, 4, WHITE).unwrap(), Format::Bmp).unwrap();
        b[18..22].copy_from_slice(&60_000i32.to_le_bytes());
        b[22..26].copy_from_slice(&60_000i32.to_le_bytes());
        assert!(decode(&b).is_err());
    }
}

//! Makes the file of a changed picture: decodes the one on the disk again, with all it has (transparency, 16 bits), repeats
//! the changes on it, encodes it and takes the metadata and the colour profile over. For worker threads.
use super::{Step, pixels::{self, Pix, View}};
use crate::{colour, decode::{self, Opened}, meta::{Meta, jpeg, png, tiff}};
use std::path::PathBuf;
use windows::{
    Win32::{
        Graphics::Imaging::*,
        System::{Com::{STREAM_SEEK_END, STREAM_SEEK_SET, StructuredStorage::{CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2}}, Variant::VARIANT},
    },
    core::*,
};
use winrust_common::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Format { Jpeg, Png, Bmp, Tiff, WebP, Heic }

impl Format {
    pub(crate) const ALL: [Format; 6] = [Format::Jpeg, Format::Png, Format::Bmp, Format::Tiff, Format::WebP, Format::Heic];

    fn container(self) -> GUID {
        match self {
            Format::Jpeg => GUID_ContainerFormatJpeg,
            Format::Png => GUID_ContainerFormatPng,
            Format::Bmp => GUID_ContainerFormatBmp,
            Format::Tiff => GUID_ContainerFormatTiff,
            Format::WebP => GUID_ContainerFormatWebp,
            Format::Heic => GUID_ContainerFormatHeif,
        }
    }

    pub(crate) fn of(container: GUID) -> Option<Format> {
        Format::ALL.into_iter().find(|f| f.container() == container)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Format::Jpeg => "JPEG",
            Format::Png => "PNG",
            Format::Bmp => "BMP",
            Format::Tiff => "TIFF",
            Format::WebP => "WebP",
            Format::Heic => "HEIC",
        }
    }

    /// The usual extension first.
    pub(crate) fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Jpeg => &["jpg", "jpeg", "jfif"],
            Format::Png => &["png"],
            Format::Bmp => &["bmp"],
            Format::Tiff => &["tif", "tiff"],
            Format::WebP => &["webp"],
            Format::Heic => &["heic"],
        }
    }

    pub(crate) fn has_quality(self) -> bool {
        matches!(self, Format::Jpeg | Format::WebP | Format::Heic)
    }

    pub(crate) fn has_transparency(self) -> bool {
        !matches!(self, Format::Jpeg | Format::Bmp)
    }

    /// The first four come with Windows; for the others there may be a codec from the Store.
    pub(crate) fn available() -> Vec<Format> {
        let f = decode::factory().ok();
        Format::ALL.into_iter().filter(|x| !matches!(x, Format::WebP | Format::Heic) || f.as_ref().is_some_and(|f| unsafe { f.CreateEncoder(&x.container(), std::ptr::null()) }.is_ok())).collect()
    }
}

/// What to make, and of what.
pub(crate) struct Source {
    pub(crate) path: PathBuf,
    pub(crate) page: u32,
    pub(crate) frame: Option<u32>, // of an animation
    pub(crate) turns: u8,
    pub(crate) steps: Vec<Step>,
}

fn no_memory() -> String {
    t!("Недостаточно памяти для этого изображения.", "Not enough memory for this picture.", ja: "この画像を処理するメモリが足りません。", pt: "Não há memória suficiente para esta imagem.", zh: "内存不足，无法处理这张图片。", es: "No hay memoria suficiente para esta imagen.", de: "Für dieses Bild reicht der Speicher nicht.", fr: "Mémoire insuffisante pour cette image.", tr: "Bu resim için bellek yetersiz.", tw: "記憶體不足，無法處理此圖片。", uk: "Не вистачає пам’яті для цього зображення.").into()
}

fn said(e: Error) -> String {
    e.message()
}

/// Deep pixels take twice the room.
const MOST_DEEP: u64 = 100_000_000;

/// More than 8 bits a channel.
fn is_deep(o: &Opened, frame: &IWICBitmapFrameDecode) -> Result<bool> {
    unsafe {
        let info: IWICPixelFormatInfo = o.factory.CreateComponentInfo(&frame.GetPixelFormat()?)?.cast()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        Ok(info.GetBitsPerPixel()? > 8 * info.GetChannelCount()?.max(1) && w as u64 * h as u64 <= MOST_DEEP)
    }
}

/// A decoder over bytes in memory; it must not outlive them.
fn opened(bytes: &[u8]) -> Result<Opened> {
    unsafe {
        let factory = decode::factory()?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let format = decoder.GetContainerFormat()?;
        Ok(Opened { factory, decoder, format })
    }
}

struct Picture { pix: Pix, icc: Option<Vec<u8>>, dpi: Option<(f64, f64)> }

/// The picture of the file as it is stored, upright.
fn stored(s: &Source, bytes: &[u8], deep: bool) -> Result<Picture> {
    if s.frame.is_some() {
        let i = decode::transparent(&s.path, s.page, s.frame)?;
        let mut pix = Pix { w: i.w, h: i.h, px: i.bgra, deep: false };
        pixels::divide(&mut pix);
        return Ok(Picture { pix, icc: None, dpi: None });
    }
    let o = opened(bytes)?;
    let frame = o.frame(s.page)?;
    let deep = deep && is_deep(&o, &frame).unwrap_or(false);
    let (w, h, px) = if deep { o.upright(&frame, &GUID_WICPixelFormat64bppRGBA, 8)? } else { o.upright(&frame, &GUID_WICPixelFormat32bppBGRA, 4)? };
    let (mut x, mut y) = (0.0, 0.0);
    let dpi = unsafe { frame.GetResolution(&mut x, &mut y) }.is_ok_and(|_| x > 1.0 && y > 1.0).then_some((x, y));
    Ok(Picture { pix: Pix { w, h, px, deep }, icc: colour::rgb_profile(&o.factory, &frame), dpi })
}

fn option(bag: &IPropertyBag2, name: &str, v: VARIANT) {
    let mut name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let p = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
    let _ = unsafe { bag.Write(1, &p, &v) }; // an encoder without it uses its own default
}

/// The pixels as the format takes them: without the alpha when nothing is transparent.
fn row(line: &[u8], deep: bool, alpha: bool, out: &mut Vec<u8>) {
    out.clear();
    match (deep, alpha) {
        (_, true) => out.extend(line),
        (true, false) => line.chunks_exact(8).for_each(|p| out.extend(&p[..6])),
        (false, false) => line.chunks_exact(4).for_each(|p| out.extend(&p[..3])),
    }
}

fn encoded(p: &Picture, format: Format, quality: u8) -> Result<Vec<u8>> {
    let (v, alpha): (View, bool) = (p.pix.view(), p.pix.alpha());
    let (w, h) = (v.w as u32, v.h as u32);
    unsafe {
        let f = decode::factory()?;
        let stream = CreateStreamOnHGlobal(Default::default(), true)?;
        let enc = f.CreateEncoder(&format.container(), std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut bag) = (None, None);
        enc.CreateNewFrame(&mut frame, &mut bag)?;
        let frame = frame.ok_or_else(|| Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
        if let Some(b) = bag.as_ref().filter(|_| format.has_quality()) {
            option(b, "ImageQuality", VARIANT::from(quality.min(100) as f32 / 100.0));
            if format == Format::Jpeg && quality >= 90 {
                option(b, "JpegYCrCbSubsampling", VARIANT::from(WICJpegYCrCbSubsampling444.0 as u8)); // full colour resolution
            }
        }
        frame.Initialize(bag.as_ref())?;
        frame.SetSize(w, h)?;
        if let Some((x, y)) = p.dpi {
            let _ = frame.SetResolution(x, y);
        }
        if let Some(icc) = p.icc.as_ref().filter(|_| matches!(format, Format::WebP | Format::Heic)) {
            // the other formats get it from `finish`
            let c = f.CreateColorContext()?;
            if c.InitializeFromMemory(icc).is_ok() {
                let _ = frame.SetColorContexts(&[Some(c)]);
            }
        }
        let own = match (v.deep, alpha) {
            (false, false) => GUID_WICPixelFormat24bppBGR,
            (false, true) => GUID_WICPixelFormat32bppBGRA,
            (true, false) => GUID_WICPixelFormat48bppRGB,
            (true, true) => GUID_WICPixelFormat64bppRGBA,
        };
        let mut taken = own;
        frame.SetPixelFormat(&mut taken)?;
        let stride = v.px.len() / v.h as usize;
        if taken == own {
            let mut out = Vec::new();
            for line in v.px.chunks_exact(stride) {
                row(line, v.deep, alpha, &mut out);
                frame.WritePixels(1, out.len() as u32, &out)?;
            }
        } else {
            let whole = f.CreateBitmapFromMemory(w, h, if v.deep { &GUID_WICPixelFormat64bppRGBA } else { &GUID_WICPixelFormat32bppBGRA }, stride as u32, v.px)?;
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(&whole, &taken, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            frame.WriteSource(&conv, std::ptr::null())?;
        }
        frame.Commit()?;
        enc.Commit()?;
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut out = pixels::room(usize::try_from(size).ok().filter(|&n| n <= u32::MAX as usize).unwrap_or(usize::MAX)).ok_or_else(|| Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY))?;
        stream.Read(out.as_mut_ptr().cast(), size as u32, None).ok()?;
        Ok(out)
    }
}

/// The file, and the size of its picture.
pub(crate) fn make(s: &Source, format: Format, quality: u8) -> std::result::Result<(Vec<u8>, (i32, i32)), String> {
    let bytes = crate::store::read(&s.path)?;
    let mut p = stored(s, &bytes, matches!(format, Format::Png | Format::Tiff)).map_err(said)?;
    if s.turns & 3 != 0 {
        p.pix = pixels::step(p.pix.view(), &Step::Turn(s.turns)).ok_or_else(no_memory)?;
    }
    for step in &s.steps {
        p.pix = pixels::step(p.pix.view(), step).ok_or_else(no_memory)?;
    }
    if !format.has_transparency() {
        pixels::over_white(&mut p.pix);
    }
    let file = encoded(&p, format, quality).map_err(said)?;
    let meta = Meta::read(&bytes, s.page).tidy(p.pix.w as u32, p.pix.h as u32);
    let icc = p.icc.as_deref();
    let file = match format {
        Format::Jpeg => jpeg::with_meta(&file, &meta, icc),
        Format::Png => png::with_meta(&file, &meta, icc),
        Format::Tiff => tiff::with_meta(&file, &meta, icc),
        _ => Some(file),
    };
    // our own encoder's file that cannot be read: something is very wrong with it
    let file = file.ok_or_else(|| t!("Кодировщик выдал повреждённый файл.", "The encoder made a broken file.", ja: "エンコーダーが壊れたファイルを出力しました。", pt: "O codificador gerou um arquivo danificado.", zh: "编码器生成的文件已损坏。", es: "El codificador generó un archivo dañado.", de: "Der Encoder hat eine beschädigte Datei erzeugt.", fr: "L’encodeur a produit un fichier endommagé.", tr: "Kodlayıcı bozuk bir dosya üretti.", tw: "編碼器產生的檔案已損毀。", uk: "Кодувальник видав пошкоджений файл.").to_string())?;
    Ok((file, (p.pix.w, p.pix.h)))
}

/// Decodes the whole file once, a band at a time, and tells the size of its picture.
pub(crate) fn decodes(bytes: &[u8]) -> Result<(i32, i32)> {
    unsafe {
        let o = opened(bytes)?;
        let frame = o.decoder.GetFrame(0)?;
        let info: IWICPixelFormatInfo = o.factory.CreateComponentInfo(&frame.GetPixelFormat()?)?.cast()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        let stride = (w as u64 * info.GetBitsPerPixel()? as u64).div_ceil(32) * 4;
        let mut band = vec![0u8; stride as usize * 64];
        for y in (0..h).step_by(64) {
            let lines = (h - y).min(64);
            frame.CopyPixels(&WICRect { X: 0, Y: y as i32, Width: w as i32, Height: lines as i32 }, stride as u32, &mut band[..stride as usize * lines as usize])?;
        }
        Ok((w as i32, h as i32))
    }
}

/// For `store::put`: the file on the disk holds a picture of this size.
pub(crate) fn check(bytes: &[u8], size: (i32, i32)) -> std::result::Result<(), String> {
    match decodes(bytes) {
        Ok(s) if s == size => Ok(()),
        Ok(_) => Err(t!("Записанный файл не прошёл проверку.", "The written file did not pass the check.", ja: "書き込んだファイルの検証に失敗しました。", pt: "O arquivo gravado não passou na verificação.", zh: "写入的文件未通过检查。", es: "El archivo escrito no superó la comprobación.", de: "Die geschriebene Datei hat die Prüfung nicht bestanden.", fr: "Le fichier écrit n’a pas passé la vérification.", tr: "Yazılan dosya denetimden geçmedi.", tw: "寫入的檔案未通過檢查。", uk: "Записаний файл не пройшов перевірку.").into()),
        Err(e) => Err(said(e)),
    }
}

#[cfg(test)]
mod tests;

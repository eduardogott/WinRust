//! Pictures that come into a page: from the clipboard, from a file, dropped on it. They are put beside it, in `images`.
use crate::{files, state::*, texts};
use notes_core::links::from_file;
use notes_core::store::{PICTURES, free, safe};
use std::path::Path;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, StructuredStorage::CreateStreamOnHGlobal, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::core::{Interface, Result};
use winrust_gui::gui::*;

pub const KINDS: [&str; 9] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico"];

pub fn is_picture(p: &Path) -> bool {
    p.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn put(name: &str, u: &str) {
    edit(|d| {
        let name = name.replace(['[', ']', '\n'], " ");
        d.insert(&format!("![{name}]({u})"));
    });
}

pub fn ask() {
    if let Some(p) = open_file(main_h(), "*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp;*.tif;*.tiff|*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp;*.tif;*.tiff|") { from(&p) }
}

/// A file that lies in the folder of the page stays there; another one is copied.
pub fn from(p: &Path) {
    let Some(base) = files::beside() else { return };
    let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if p.starts_with(&base) { return put(&name, &from_file(p, Some(&base))) }
    let dir = base.join(PICTURES);
    let to = free(&dir, &safe(&name), &p.extension().unwrap_or_default().to_string_lossy().to_lowercase());
    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(p, &to)) {
        Ok(_) => put(&name, &from_file(&to, Some(&base))),
        Err(e) => say(format!("{}: {e}", texts::failed())),
    }
}

/// `png`: the bytes of a file; `dib`: what Windows has when a picture was copied.
pub fn from_clipboard(png: Option<Vec<u8>>, dib: Option<Vec<u8>>) {
    let Some(b) = png.or_else(|| dib.and_then(|d| to_png(&d).ok())) else { return say(texts::failed()) };
    let Some(base) = files::beside() else { return };
    let dir = base.join(PICTURES);
    let page = with(|a| a.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned())).flatten().unwrap_or_default();
    let to = free(&dir, &safe(&page), "png");
    match winrust_common::style::write_atomic_bytes(&to, &b) {
        Ok(()) => put("", &from_file(&to, Some(&base))),
        Err(e) => say(format!("{}: {e}", texts::failed())),
    }
}

/// A device independent bitmap is a BMP file without its first 14 bytes.
fn as_bmp(d: &[u8]) -> Option<Vec<u8>> {
    let u = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    let (head, bits, how, used) = (u(0)?, u16::from_le_bytes(d.get(14..16)?.try_into().ok()?), u(16)?, u(32)?);
    if !(40..=124).contains(&head) { return None }
    let colours = if used > 0 { used } else if bits <= 8 { 1 << bits } else { 0 };
    // BI_BITFIELDS: three masks after the short head
    let at = 14 + head + colours.checked_mul(4)? + if head == 40 && how == 3 { 12 } else { 0 };
    let mut out = b"BM".to_vec();
    out.extend((d.len() as u32 + 14).to_le_bytes());
    out.extend([0; 4]);
    out.extend(at.to_le_bytes());
    out.extend(d);
    Some(out)
}

fn to_png(d: &[u8]) -> Result<Vec<u8>> {
    let bmp = as_bmp(d).ok_or_else(windows::core::Error::empty)?;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let from = f.CreateStream()?;
        from.InitializeFromMemory(&bmp)?;
        let src: IWICBitmapSource = f.CreateDecoderFromStream(&from, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?.cast()?;
        let to = CreateStreamOnHGlobal(Default::default(), true)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&to, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(windows::core::Error::empty)?;
        frame.Initialize(None)?;
        // without alpha: programs leave rubbish in the fourth byte
        let c = f.CreateFormatConverter()?;
        c.Initialize(&src, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        frame.WriteSource(&c, std::ptr::null())?;
        frame.Commit()?;
        e.Commit()?;
        let mut s = STATSTG::default();
        to.Stat(&mut s, STATFLAG_NONAME)?;
        to.Seek(0, STREAM_SEEK_SET, None)?;
        let mut b = vec![0u8; s.cbSize as usize];
        to.Read(b.as_mut_ptr().cast(), b.len() as u32, None).ok()?;
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_picture_becomes_a_png() {
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let mut d = vec![0u8; 40];
        for (at, v) in [(0, 40u32), (4, 1), (8, 1)] { d[at..at + 4].copy_from_slice(&v.to_le_bytes()) }
        (d[12], d[14]) = (1, 32);
        d.extend([1, 2, 3, 0]);
        assert!(to_png(&d).unwrap().starts_with(b"\x89PNG"));
        assert!(as_bmp(&d[..20]).is_none() && as_bmp(&[255; 60]).is_none());
    }
}

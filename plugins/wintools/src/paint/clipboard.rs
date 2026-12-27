//! Pictures from and to the clipboard: PNG, which keeps the transparency, and the format every program knows.
use super::canvas::Canvas;
use super::files::{self, Format};
use super::{dib, texts};
use crate::gui::*;
use std::path::PathBuf;
use windows_sys::Win32::System::{DataExchange::*, Memory::*};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const CF_DIBV5: u32 = 17;

/// Open while it lives. Another program may have it for a moment.
struct Clipboard;

impl Clipboard {
    fn open(h: HWND) -> Option<Clipboard> {
        for i in 0..10 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            if unsafe { OpenClipboard(h) } != 0 {
                return Some(Clipboard);
            }
        }
        None
    }

    fn get(&self, format: u32) -> Option<Vec<u8>> {
        unsafe {
            let g = GetClipboardData(format);
            if g.is_null() {
                return None;
            }
            let (p, n) = (GlobalLock(g) as *const u8, GlobalSize(g));
            if p.is_null() {
                return None;
            }
            let mut v = Vec::new();
            if v.try_reserve_exact(n).is_ok() {
                v.extend_from_slice(std::slice::from_raw_parts(p, n));
            }
            GlobalUnlock(g);
            Some(v).filter(|v| !v.is_empty())
        }
    }

    fn put(&self, format: u32, b: &[u8]) -> bool {
        unsafe {
            let g = GlobalAlloc(GMEM_MOVEABLE, b.len());
            if g.is_null() {
                return false;
            }
            let p = GlobalLock(g) as *mut u8;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
                GlobalUnlock(g);
                if !SetClipboardData(format, g).is_null() {
                    return true; // Windows owns it now
                }
            }
            GlobalFree(g);
            false
        }
    }

    /// The first file, when files were copied.
    fn file(&self) -> Option<PathBuf> {
        unsafe {
            let g = GetClipboardData(CF_HDROP);
            let mut b = vec![0u16; 32768];
            (!g.is_null() && DragQueryFileW(g, 0, b.as_mut_ptr(), b.len() as u32) > 0).then(|| from_w(&b).into())
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

fn png_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w("PNG").as_ptr()) }
}

pub fn copy(h: HWND, c: &Canvas) -> bool {
    let (png, plain) = (files::encode(c, Format::Png).ok(), dib::from_canvas(c));
    let Some(clip) = Clipboard::open(h) else { return false };
    unsafe { EmptyClipboard() };
    let a = png.is_some_and(|b| clip.put(png_format(), &b));
    let b = plain.is_some_and(|b| clip.put(CF_DIB, &b));
    a || b
}

/// None: no picture there. Err: there is one that cannot be read.
pub fn paste(h: HWND) -> Option<Result<Canvas, String>> {
    let clip = Clipboard::open(h)?;
    let has = |f: u32| unsafe { IsClipboardFormatAvailable(f) } != 0;
    // the bytes first: other programs wait while the clipboard is open
    let mut found: Vec<Vec<u8>> = Vec::new();
    let mut plain = |f: u32| found.extend(Some(f).filter(|f| has(*f)).and_then(|f| clip.get(f)).and_then(|b| if f == png_format() { Some(b) } else { dib::to_bmp(&b) }));
    for f in [png_format(), CF_DIBV5, CF_DIB] {
        plain(f);
    }
    let file = if found.is_empty() { clip.file() } else { None };
    drop(clip);
    if let Some(p) = file {
        return Some(files::read(&p));
    }
    let mut last = None;
    for b in found {
        match files::decode(&b) {
            Ok(c) => return Some(Ok(c)),
            Err(e) => last = Some(Err(if e.is_empty() { texts::no_memory().into() } else { e })),
        }
    }
    last
}

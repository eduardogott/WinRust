//! Ctrl+C: the picture as it is on the screen (turned, this page, this frame) and its file, so that it pastes into editors
//! and into folders. The bytes are made on a thread; the window only hands them over.
mod pack;
use crate::{APP, WM_COPIED, decode::{self, Img}, edit::{self, Step}, toast, wide};
use std::{
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    ptr::{copy_nonoverlapping, null_mut},
    sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*},
    UI::WindowsAndMessaging::PostMessageW,
};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
const CF_DIBV5: u32 = 17;
/// Packing a bigger picture as PNG takes seconds; the bitmaps have the same pixels.
const PNG_MAX_PIXELS: i64 = 16_000_000;

static BUSY: AtomicBool = AtomicBool::new(false);

/// Clipboard formats with their memory, freed unless the clipboard took it.
#[derive(Default)]
pub(crate) struct Blocks(Vec<(u32, usize)>);

impl Drop for Blocks {
    fn drop(&mut self) {
        for (_, h) in self.0.drain(..) {
            unsafe { GlobalFree(h as HGLOBAL) };
        }
    }
}

impl Blocks {
    /// `fill` writes the `len` bytes. False when there is no memory for them.
    fn add(&mut self, format: u32, len: usize, fill: impl FnOnce(&mut [u8])) -> bool {
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, len);
            let p = if h.is_null() || format == 0 { null_mut() } else { GlobalLock(h) as *mut u8 };
            if p.is_null() {
                GlobalFree(h);
                return false;
            }
            fill(std::slice::from_raw_parts_mut(p, len));
            GlobalUnlock(h);
            self.0.push((format, h as usize));
            true
        }
    }

    fn bytes(&mut self, format: u32, data: &[u8]) -> bool {
        self.add(format, data.len(), |to| unsafe { copy_nonoverlapping(data.as_ptr(), to.as_mut_ptr(), data.len()) })
    }

    /// Puts everything on the clipboard.
    fn put(mut self, hwnd: HWND) -> bool {
        // another program may be reading it at this moment
        let opened = (0..6).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            unsafe { OpenClipboard(hwnd) != 0 }
        });
        if !opened || self.0.is_empty() {
            if opened {
                unsafe { CloseClipboard() };
            }
            return false;
        }
        unsafe {
            EmptyClipboard();
            self.0.retain(|&(format, h)| SetClipboardData(format, h as HANDLE).is_null()); // the rest belongs to the clipboard now
            CloseClipboard();
        }
        self.0.is_empty()
    }
}

fn format(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) }
}

struct Job {
    path: PathBuf,
    img: Option<Arc<Img>>,
    page: u32,
    frame: Option<u32>, // of an animation
    turns: u8,
    steps: Vec<Step>, // what was changed and is not in the file
}

impl Job {
    /// The picture with its own transparency: on the screen it is blended with the background, so it is read again. When
    /// that fails (the file is gone), as it is on the screen.
    fn picture(&self) -> Option<Arc<Img>> {
        let shown = self.img.clone()?;
        if !shown.alpha {
            return Some(shown);
        }
        let own = decode::transparent(&self.path, self.page, self.frame).ok().map(|i| decode::turned_by(i, self.turns));
        let own = if self.steps.is_empty() { own } else { own.and_then(|i| edit::applied(&i, &self.steps)) }.map(Arc::new);
        Some(own.unwrap_or(shown))
    }

    /// None = not enough memory for the picture.
    fn pack(&self) -> Option<Blocks> {
        let mut b = Blocks::default();
        if let Some(i) = self.picture() {
            let pixels = i.w as i64 * i.h as i64;
            if pixels <= PNG_MAX_PIXELS {
                let mut px = i.bgra.clone();
                pack::straightened(&mut px);
                if let Ok(png) = decode::png(&px, i.w as u32, i.h as u32) {
                    b.bytes(format("PNG"), &png);
                }
            }
            let len = i.bgra.len();
            // without transparency Windows makes a CF_DIBV5 of the CF_DIB itself when a program asks for one
            if i.alpha && !b.add(CF_DIBV5, pack::DIB_V5 + len, |to| pack::dib_v5(&i.bgra, i.w, i.h, to)) {
                return None;
            }
            if !b.add(CF_DIB, pack::DIB + len, |to| pack::dib(&i.bgra, i.w, i.h, to)) {
                return None;
            }
        }
        if !self.steps.is_empty() {
            return Some(b); // the file does not hold what is on the screen
        }
        // a relative path means something else in another program
        let file = std::path::absolute(&self.path).unwrap_or_else(|_| self.path.clone());
        b.bytes(CF_HDROP, &pack::hdrop(&file.as_os_str().encode_wide().collect::<Vec<_>>()));
        b.bytes(format("Preferred DropEffect"), &1u32.to_le_bytes()); // copy
        Some(b)
    }
}

/// Copies the picture on the screen and its file. Nothing while the next one is loading: the old one is still on the screen.
pub(crate) fn picture(hwnd: HWND) {
    let job = APP.with_borrow(|a| {
        let path = a.files.get(a.idx).filter(|_| !a.loading())?.clone();
        Some(Job { path, img: a.img.clone(), page: a.page, frame: a.player.as_ref().map(|p| p.at), turns: a.turns, steps: edit::steps() })
    });
    let Some(job) = job else { return };
    if BUSY.swap(true, Relaxed) {
        return;
    }
    let h = hwnd as isize;
    std::thread::spawn(move || {
        decode::com_init();
        let p = Box::into_raw(Box::new(job.pack()));
        drop(job);
        if unsafe { PostMessageW(h as HWND, WM_COPIED, 0, p as isize) } == 0 {
            drop(unsafe { Box::from_raw(p) });
            BUSY.store(false, Relaxed);
        }
    });
}

/// WM_COPIED: everything is packed.
pub(crate) fn packed(hwnd: HWND, blocks: Option<Blocks>) {
    BUSY.store(false, Relaxed);
    say(hwnd, blocks.is_some_and(|b| b.put(hwnd)));
}

/// Copies a text (a value of the details panel).
pub(crate) fn text(hwnd: HWND, s: &str) {
    let mut b = Blocks::default();
    let packed = b.bytes(CF_UNICODETEXT, &wide(s).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>());
    say(hwnd, packed && b.put(hwnd));
}

fn say(hwnd: HWND, done: bool) {
    toast::show(hwnd, if done {
        winrust_common::t!("Скопировано", "Copied", ja: "コピーしました", pt: "Copiado", zh: "已复制", cs: "Zkopírováno", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано")
    } else {
        winrust_common::t!("Не удалось скопировать", "Could not copy", ja: "コピーできませんでした", pt: "Não foi possível copiar", zh: "无法复制", cs: "Kopírování se nezdařilo", es: "No se pudo copiar", de: "Kopieren nicht möglich", fr: "Copie impossible", tr: "Kopyalanamadı", tw: "無法複製", ko: "복사할 수 없음", uk: "Не вдалося скопіювати")
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_brings_its_bitmaps_and_its_file() {
        decode::com_init();
        let path = std::env::temp_dir().join("photoview-copy.png");
        std::fs::write(&path, decode::png(&[0, 0, 255, 255, 0, 0, 0, 0], 2, 1).unwrap()).unwrap();
        let img = decode::load(&path, 0, crate::BG).unwrap().img;
        let formats = |img: Option<Img>, turns| {
            let b = Job { path: path.clone(), img: img.map(Arc::new), page: 0, frame: None, turns, steps: Vec::new() }.pack().unwrap();
            let all: Vec<u32> = b.0.iter().map(|b| b.0).collect();
            let v5 = b.0.iter().find(|b| b.0 == CF_DIBV5).map(|b| unsafe {
                let p = GlobalLock(b.1 as HGLOBAL) as *const u8;
                let v = std::slice::from_raw_parts(p, pack::DIB_V5 + 8).to_vec();
                GlobalUnlock(b.1 as HGLOBAL);
                (v[4], v[8], v[pack::DIB_V5..].to_vec())
            });
            (all, v5)
        };
        let (png, effect) = (format("PNG"), format("Preferred DropEffect"));
        let turned = decode::turned(&img, true);
        assert_eq!(formats(Some(turned), 1), (vec![png, CF_DIBV5, CF_DIB, CF_HDROP, effect], Some((1, 2, vec![0, 0, 0, 0, 0, 0, 255, 255]))));
        assert_eq!(formats(Some(Img { alpha: false, ..img }), 0), (vec![png, CF_DIB, CF_HDROP, effect], None));
        assert_eq!(formats(None, 0).0, [CF_HDROP, effect], "a file that cannot be shown is still copied");
        let _ = std::fs::remove_file(path);
    }
}

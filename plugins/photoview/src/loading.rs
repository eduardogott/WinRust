//! Opening a file, moving through its folder and the pages of a TIFF, and the threads that decode.
use crate::{APP, App, BG, DECODING, EXTS, GEN, WM_IMG, album, anim::{self, Ask, Player}, decode::{self, Img}, details, edit, render, title};
use std::{
    path::Path,
    ptr::null,
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::InvalidateRect, UI::WindowsAndMessaging::{KillTimer, PostMessageW}};

/// Shown while a picture is decoded.
const LOADING: &str = "...";

/// lparam of WM_IMG, boxed.
pub(crate) struct Arrival {
    generation: u32,
    what: Result<Shown, String>,
}

struct Shown {
    img: Img,
    pages: u32,
    kind: windows::core::GUID,
    film: Option<(mpsc::Sender<Ask>, u32)>,
}

impl App {
    /// The picture on the screen is still the one before.
    pub(crate) fn loading(&self) -> bool {
        self.note == LOADING
    }
}

pub(crate) fn is_pic(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

pub(crate) fn open(hwnd: HWND, path: &Path) {
    let Some(dir) = path.parent() else { return };
    let mut files = album::sorted(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_pic(p)));
    let idx = album::index_of(&files, path.as_os_str()).unwrap_or_else(|| {
        files.insert(0, path.to_path_buf());
        0
    });
    APP.with_borrow_mut(|a| (a.files, a.idx) = (files, idx));
    load(hwnd);
}

pub(crate) fn load(hwnd: HWND) {
    APP.with_borrow_mut(|a| (a.page, a.pages, a.turns) = (0, 1, 0));
    reload(hwnd);
}

/// Decodes the current page; it is turned like the one before.
fn reload(hwnd: HWND) {
    render::cancel_hq(hwnd);
    edit::forget();
    let found = APP.with_borrow_mut(|a| {
        (a.zoom, a.off) = (None, (0.0, 0.0));
        a.small.clear();
        a.immediate_hq = true;
        a.note = LOADING.into();
        a.player = None; // its thread ends
        a.files.get(a.idx).is_some()
    });
    GEN.fetch_add(1, Relaxed); // also drops a decode still running for a picture that is gone
    if found {
        start_decode(hwnd);
    } else {
        details::refresh(hwnd); // nothing left to tell about
    }
    // also with no picture left (the last one was deleted): the window and its title must not keep showing it
    unsafe {
        KillTimer(hwnd, anim::TIMER);
        InvalidateRect(hwnd, null(), 0);
    }
    title(hwnd);
}

/// Decodes the current picture. At most two at once, so holding an arrow key cannot pile up gigabytes.
fn start_decode(hwnd: HWND) {
    if DECODING.load(Relaxed) >= 2 {
        return; // the one that finishes next starts the newest
    }
    let Some((path, page, turns)) = APP.with_borrow(|a| Some((a.files.get(a.idx)?.clone(), a.page, a.turns))) else { return };
    DECODING.fetch_add(1, Relaxed);
    let (generation, h) = (GEN.load(Relaxed), hwnd as isize);
    std::thread::spawn(move || {
        decode::com_init();
        let post = |what| {
            let p = Box::into_raw(Box::new(Arrival { generation, what }));
            if unsafe { PostMessageW(h as HWND, WM_IMG, 0, p as isize) } == 0 {
                drop(unsafe { Box::from_raw(p) });
            }
        };
        match decode::load(&path, page, BG) {
            Err(e) => post(Err(e.message())),
            Ok(l) => {
                let (tx, rx) = mpsc::channel();
                let (film, delay) = l.film.unzip();
                post(Ok(Shown { img: decode::turned_by(l.img, turns), pages: l.pages, kind: l.kind, film: delay.map(|d| (tx, d)) }));
                if let Some(film) = film {
                    film.serve(h, generation, rx); // this thread stays as long as the animation is shown
                }
            }
        }
    });
}

/// WM_IMG: a decoder is done.
pub(crate) fn arrived(hwnd: HWND, got: Arrival) {
    DECODING.fetch_sub(1, Relaxed);
    if got.generation != GEN.load(Relaxed) {
        start_decode(hwnd); // skipped while the decoders were busy
        return;
    }
    render::cancel_hq(hwnd);
    APP.with_borrow_mut(|a| match got.what {
        Ok(s) => {
            a.img_gen = a.img_gen.wrapping_add(1); // new pixels: the scaled copy is stale even at the same size (#510)
            a.small.clear();
            a.immediate_hq = true;
            (a.img, a.note, a.pages, a.kind) = (Some(Arc::new(s.img)), String::new(), s.pages, s.kind);
            if let Some((asks, delay)) = s.film {
                anim::begin(hwnd, a, Player::new(got.generation, asks, delay));
            }
        }
        Err(e) => (a.img, a.note) = (None, winrust_common::tf!("Не удалось открыть это изображение: {}", "Cannot open this picture: {}", ja: "この画像を開けません: {}", pt: "Não foi possível abrir esta imagem: {}", zh: "无法打开这张图片：{}", es: "No se puede abrir esta imagen: {}", de: "Dieses Bild kann nicht geöffnet werden: {}", fr: "Impossible d’ouvrir cette image : {}", tr: "Bu resim açılamadı: {}", tw: "無法開啟此圖片：{}", uk: "Не вдалося відкрити це зображення: {}", e)),
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    title(hwnd);
    details::refresh(hwnd);
}

pub(crate) fn go(hwnd: HWND, to: impl FnOnce(usize, usize) -> usize) {
    let next = APP.with_borrow(|a| Some(to(a.idx, a.files.len())).filter(|&n| !a.files.is_empty() && n != a.idx));
    if let Some(n) = next.filter(|_| edit::leave(hwnd)) {
        APP.with_borrow_mut(|a| a.idx = n);
        load(hwnd);
    }
}


/// Another page of the same file.
pub(crate) fn turn_page(hwnd: HWND, forward: bool) {
    let next = APP.with_borrow(|a| {
        let to = if forward { (a.page + 1).min(a.pages.saturating_sub(1)) } else { a.page.saturating_sub(1) };
        (a.page != to).then_some(to)
    });
    if let Some(n) = next.filter(|_| edit::leave(hwnd)) {
        APP.with_borrow_mut(|a| a.page = n);
        reload(hwnd);
    }
}

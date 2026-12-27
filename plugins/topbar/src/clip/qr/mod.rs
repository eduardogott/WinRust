//! QR codes on the screen, read without saving or copying anything: the whole picture as soon as the overlay is up, and
//! the selected area again (enlarged when small). Reading happens in another process (`child`), asked from a worker.
use super::*;
use std::sync::{Arc, atomic::AtomicU32};

mod act;
mod card;
pub(crate) mod child;
mod content;
mod scan;
mod wire;

use content::Content;
use wire::Found;

pub(super) use act::{click, hover, key};
pub(super) use card::paint;

/// Posted to the overlay when a reading is done.
pub(super) const FOUND: u32 = WM_APP + 33;

/// The picture in grey, every `step`th pixel of it.
struct Gray {
    pixels: Vec<u8>,
    w: usize,
    h: usize,
    step: usize,
}

struct Mail {
    session: u32,
    gray: Option<Arc<Gray>>, // with the answer about the whole picture
    found: Vec<Found>,
    selected: bool,
}

static SESSION: AtomicU32 = AtomicU32::new(0);
static MAIL: Mutex<Vec<Mail>> = Mutex::new(Vec::new());

struct Code {
    found: Found, // corners in overlay pixels
    content: Content,
    text: String,
}

impl Code {
    fn new(found: Found) -> Self {
        let text = content::text(&found.bytes);
        Self { content: content::classify(&text), text, found }
    }

    fn bounds(&self) -> Rect {
        let c = self.found.corners;
        Rect {
            left: c.iter().map(|p| p.0).min().unwrap_or(0),
            top: c.iter().map(|p| p.1).min().unwrap_or(0),
            right: c.iter().map(|p| p.0).max().unwrap_or(0),
            bottom: c.iter().map(|p| p.1).max().unwrap_or(0),
        }
    }
}

#[derive(Default)]
struct View {
    session: u32,
    gray: Option<Arc<Gray>>,
    codes: Vec<Code>,
    current: usize,
    closed: bool,          // the card was put away
    scanned: Option<Rect>, // the selection read last
    busy: bool,            // reading a selection
    card: Option<card::Card>, // as painted, for the mouse
    badges: Vec<Rect>,
    hover: Option<usize>, // a button of the card
    said: Option<(usize, &'static str)>, // a button says how it went
}

thread_local! {
    static VIEW: RefCell<View> = RefCell::new(View::default());
}

/// Grey from GDI's BGRA rows, taking every `step`th pixel.
fn grey(bgra: &[u8], w: usize, h: usize) -> Gray {
    let mut step = 1;
    while (w / step) * (h / step) > wire::MAX_PIXELS { step += 1; }
    let (gw, gh) = (w / step, h / step);
    let mut pixels = Vec::with_capacity(gw * gh);
    for row in bgra.chunks_exact(w * 4).step_by(step).take(gh) {
        pixels.extend(row.chunks_exact(4).step_by(step).take(gw).map(|p| ((p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8) as u8));
    }
    Gray { pixels, w: gw, h: gh, step }
}

/// The part of the picture under `r` (overlay pixels), twice the size when it is small, and what turns a place in it
/// back into overlay pixels: (left, top, times, over).
fn crop(g: &Gray, r: Rect) -> Option<(Vec<u8>, usize, usize, (i32, i32, i32, i32))> {
    let step = g.step as i32;
    let (l, t) = ((r.left.max(0) / step) as usize, (r.top.max(0) / step) as usize);
    let (rr, b) = (((r.right.max(0) / step) as usize).min(g.w), ((r.bottom.max(0) / step) as usize).min(g.h));
    let (w, h) = (rr.checked_sub(l)?, b.checked_sub(t)?);
    if w < 21 || h < 21 { return None; }
    let times = if w.max(h) <= 800 { 2 } else { 1 };
    let mut out = Vec::with_capacity(w * h * times * times);
    for y in 0..h * times {
        let row = &g.pixels[(t + y / times) * g.w + l..][..w];
        out.extend((0..w * times).map(|x| row[x / times]));
    }
    Some((out, w * times, h * times, (l as i32 * step, t as i32 * step, step, times as i32)))
}

fn placed(found: Vec<Found>, at: (i32, i32, i32, i32)) -> Vec<Found> {
    let (left, top, num, den) = at;
    found.into_iter().map(|mut f| {
        for c in &mut f.corners { *c = (left + c.0 * num / den, top + c.1 * num / den); }
        f
    }).collect()
}

/// The overlay is closing: what is still being read is for nobody, and its picture is not kept.
pub(super) fn end() {
    SESSION.fetch_add(1, Relaxed);
    if let Ok(mut all) = MAIL.lock() { all.clear(); }
    VIEW.take();
}

fn post(window: isize, mail: Mail) {
    if let Ok(mut all) = MAIL.lock() {
        if mail.session != SESSION.load(Relaxed) { return; }
        all.push(mail);
    }
    unsafe { PostMessageW(window as HWND, FOUND, 0, 0); }
}

/// The overlay is on the screen: take its picture and have it read.
pub(super) unsafe fn begin(hw: HWND) {
    let session = SESSION.fetch_add(1, Relaxed) + 1;
    VIEW.set(View { session, ..View::default() });
    if let Ok(mut all) = MAIL.lock() { all.clear(); }
    let Some((bgra, w, h)) = ST.with_borrow(|slot| slot.as_ref().and_then(|s| unsafe {
        let dc = GetDC(null_mut());
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w, biHeight: -s.h, biPlanes: 1, biBitCount: 32, ..zeroed() };
        let mut px = Vec::new();
        let bytes = s.w as usize * s.h as usize * 4;
        let lines = if px.try_reserve_exact(bytes).is_ok() {
            px.resize(bytes, 0);
            GetDIBits(dc, s.orig, 0, s.h as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS)
        } else { 0 };
        ReleaseDC(null_mut(), dc);
        (lines == s.h).then_some((px, s.w as usize, s.h as usize))
    })) else { return };
    let window = hw as isize;
    crate::shared::spawn(move || {
        let gray = Arc::new(grey(&bgra, w, h));
        drop(bgra);
        let found = placed(child::ask(gray.w, gray.h, &gray.pixels), (0, 0, gray.step as i32, 1));
        post(window, Mail { session, gray: Some(gray), found, selected: false });
    });
}

/// Call after input: a selection that has settled is read once more, by itself.
pub(super) unsafe fn selection(hw: HWND) {
    let Some((sel, whole)) = ST.with_borrow(|slot| {
        let s = slot.as_ref()?;
        if s.video || s.drag.is_some() || s.active_stroke.is_some() { return None; }
        let sel = s.sel?;
        Some((sel, sel.w() >= s.w && sel.h() >= s.h))
    }) else { return };
    VIEW.with_borrow_mut(|v| {
        if whole || v.busy || v.scanned == Some(sel) { return; }
        let Some(gray) = v.gray.clone() else { return }; // the first answer calls here again
        v.scanned = Some(sel);
        prefer(v, Some(sel));
        let Some((pixels, w, h, at)) = crop(&gray, sel) else { return };
        let (window, session) = (hw as isize, v.session);
        v.busy = crate::shared::spawn(move || {
            post(window, Mail { session, gray: None, found: placed(child::ask(w, h, &pixels), at), selected: true });
        });
    });
}

fn inside(r: Rect, code: &Code) -> bool {
    let b = code.bounds();
    r.contains(((b.left + b.right) / 2, (b.top + b.bottom) / 2))
}

/// With a selection, the card is about a code in it.
fn prefer(v: &mut View, sel: Option<Rect>) {
    let Some(sel) = sel else { return };
    if v.codes.get(v.current).is_some_and(|c| inside(sel, c)) { return; }
    if let Some(i) = v.codes.iter().position(|c| inside(sel, c)) {
        v.current = i;
        v.said = None;
    }
}

pub(super) unsafe fn answered(hw: HWND) {
    let mail = MAIL.lock().map(|mut all| std::mem::take(&mut *all)).unwrap_or_default();
    let sel = ST.with_borrow(|slot| slot.as_ref().and_then(|s| s.sel));
    let changed = VIEW.with_borrow_mut(|v| {
        let mut changed = false;
        for m in mail.into_iter().filter(|m| m.session == v.session) {
            if m.selected { v.busy = false; }
            if m.gray.is_some() { v.gray = m.gray; }
            for found in m.found {
                if v.codes.len() < wire::MAX_CODES && !v.codes.iter().any(|c| scan::same(&c.found, &found)) {
                    v.codes.push(Code::new(found));
                    changed = true;
                }
            }
        }
        if changed { prefer(v, sel); }
        changed
    });
    if changed { InvalidateRect(hw, null(), 0); }
    selection(hw); // one that waited, or changed meanwhile
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_and_cropped_places_map_back() {
        let (w, h) = (100, 60);
        let mut bgra = vec![0; w * h * 4];
        bgra[(30 * w + 50) * 4..][..4].copy_from_slice(&[255, 255, 255, 0]);
        let g = grey(&bgra, w, h);
        assert_eq!((g.w, g.h, g.step, g.pixels[30 * w + 50]), (100, 60, 1, 255));
        let (px, cw, ch, at) = crop(&g, Rect { left: 40, top: 20, right: 90, bottom: 50 }).unwrap();
        assert_eq!((cw, ch, px.len()), (100, 60, 6000));
        assert_eq!(px[20 * cw + 20], 255); // (10, 10) of the crop, doubled
        let back = placed(vec![Found { corners: [(20, 20); 4], bytes: vec![1] }], at);
        assert_eq!(back[0].corners[0], (50, 30));
        assert!(crop(&g, Rect { left: 0, top: 0, right: 10, bottom: 60 }).is_none());
        assert!(crop(&g, Rect { left: 500, top: 500, right: 900, bottom: 900 }).is_none());
    }
}

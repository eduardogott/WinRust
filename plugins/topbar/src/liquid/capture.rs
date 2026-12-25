//! Backdrop screen capture, surface cache tracking, tracing, and rounded-corner masking.

use super::*;
use super::fade::{Cache, FADE_TIMER};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Area {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

/// The part of a screen copy (`px`: `cw` x `ch` BGRA pixels) from (`ox`, `oy`) as `lw` x `lh` RGBA pixels, each the average of
/// `f` x `f` of the copy's; black where it runs off the copy.
pub(super) fn backdrop(px: &[u32], (cw, ch): (i32, i32), (ox, oy): (i32, i32), (lw, lh): (i32, i32), f: i32) -> Vec<u8> {
    let mut bg = [0u8, 0, 0, 255].repeat((lw * lh) as usize);
    if f == 1 {
        // pixel for pixel, as nearly always: whole rows
        let (x0, x1) = ((-ox).clamp(0, lw), (cw - ox).clamp(0, lw));
        if x0 < x1 {
            for y in (-oy).clamp(0, lh)..(ch - oy).clamp(0, lh) {
                let at = |x: i32| ((oy + y) * cw + ox + x) as usize;
                let out = &mut bg[((y * lw + x0) * 4) as usize..((y * lw + x1) * 4) as usize];
                for (o, p) in out.chunks_exact_mut(4).zip(&px[at(x0)..at(x1)]) {
                    o.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
                }
            }
        }
        return bg;
    }
    averaged(px, (cw, ch), (ox, oy), (lw, lh), f, &mut bg);
    bg
}

fn averaged(px: &[u32], (cw, ch): (i32, i32), (ox, oy): (i32, i32), (lw, lh): (i32, i32), f: i32, bg: &mut [u8]) {
    for ly in 0..lh {
        for lx in 0..lw {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for sy in (0..f).map(|dy| oy + ly * f + dy).filter(|y| (0..ch).contains(y)) {
                for sx in (0..f).map(|dx| ox + lx * f + dx).filter(|x| (0..cw).contains(x)) {
                    let p = px[(sy * cw + sx) as usize];
                    r += p >> 16 & 255;
                    g += p >> 8 & 255;
                    b += p & 255;
                    n += 1;
                }
            }
            if n > 0 {
                let o = ((ly * lw + lx) * 4) as usize;
                bg[o..o + 3].copy_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8]);
            }
        }
    }
}

thread_local! {
    pub(super) static CACHE: RefCell<HashMap<isize, Cache>> = RefCell::new(HashMap::new());
}
pub(super) static SERIAL: AtomicU64 = AtomicU64::new(1);

/// The screen behind `hwnd` changed: its next frame copies it again.
pub(crate) fn refresh(hwnd: HWND) {
    CACHE.with_borrow_mut(|c| {
        if let Some(e) = c.get_mut(&(hwnd as isize)) {
            e.stale = true;
        }
    });
}

thread_local! { pub(super) static HOME: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) }; }

/// Where the window stands when it is not sliding in or out: the next `base` makes its glass for that place
/// instead of where the window is right now.
pub(crate) fn home(at: Option<(i32, i32)>) {
    HOME.set(at);
}

/// Forgets a window that closed.
pub(crate) fn forget(hwnd: HWND) {
    CACHE.with_borrow_mut(|c| c.remove(&(hwnd as isize)));
    unsafe {
        if IsWindow(hwnd) != 0 {
            KillTimer(hwnd, FADE_TIMER);
        }
    }
}

unsafe fn grab(r: Area) -> Vec<u32> {
    let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
    let sdc = GetDC(null_mut());
    if sdc.is_null() {
        return vec![0; (w * h) as usize];
    }
    let dc = CreateCompatibleDC(sdc);
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: 0, ..std::mem::zeroed() };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(sdc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let px = if !dc.is_null() && !bmp.is_null() && !bits.is_null() {
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, w, h, sdc, r.left, r.top, SRCCOPY);
        GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).to_vec();
        SelectObject(dc, old);
        px
    } else {
        vec![0; (w * h) as usize]
    };
    if !bmp.is_null() {
        DeleteObject(bmp);
    }
    if !dc.is_null() {
        DeleteDC(dc);
    }
    ReleaseDC(null_mut(), sdc);
    px
}

static ASIDE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// A window no glass sees behind itself (the dock's notch: the dock stands up over it, and would keep its icons as
/// smudges in its glass).
pub(crate) fn aside(hwnd: HWND) {
    ASIDE.store(hwnd as isize, Relaxed);
}

/// Copies the screen for the glass of `hwnd` (`shown`: it is on screen, and is left out), without the window set aside.
pub(super) unsafe fn grab_for(hwnd: HWND, shown: bool, r: Area) -> Vec<u32> {
    static ONE: Mutex<()> = Mutex::new(()); // two at once would put each other's windows back into the picture
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let aside = ASIDE.load(Relaxed) as HWND;
    let out = !aside.is_null() && aside != hwnd && IsWindowVisible(aside) != 0;
    if out {
        SetWindowDisplayAffinity(aside, 0x11);
        if !shown {
            windows_sys::Win32::Graphics::Dwm::DwmFlush();
        }
    }
    let px = if shown { grab_behind(hwnd, r) } else { grab(r) };
    if out {
        SetWindowDisplayAffinity(aside, 0);
    }
    px
}

/// Copies the screen behind a window that is on screen: the window is left out of screen copies
/// (WDA_EXCLUDEFROMCAPTURE) for just this copy, so screenshots and screen sharing still show it.
unsafe fn grab_behind(hwnd: HWND, r: Area) -> Vec<u32> {
    SetWindowDisplayAffinity(hwnd, 0x11);
    windows_sys::Win32::Graphics::Dwm::DwmFlush();
    let px = grab(r);
    SetWindowDisplayAffinity(hwnd, 0);
    px
}

/// Keeps a new copy. The same picture as before (nothing moved behind the glass): the glass made from it stands.
pub(super) fn keep(e: &mut Cache, at: Area, px: Vec<u32>) {
    if e.cap != at || e.cap_px != px {
        e.cap = at;
        e.cap_px = px;
        e.serial = SERIAL.fetch_add(1, Relaxed);
    }
}

/// The copy asked for by `look_again`, once it is there.
pub(super) fn take_look(e: &mut Cache) {
    let Some((at, got)) = e.look.take() else { return };
    match got.try_recv() {
        Ok(px) => keep(e, at, px),
        Err(TryRecvError::Empty) => e.look = Some((at, got)),
        Err(TryRecvError::Disconnected) => {}
    }
}

/// Copies the screen behind a surface that is on screen on a thread of its own: the copy waits for the compositor and
/// takes 10 to 20 ms, frames the bar would drop. The old glass stays meanwhile; the surface is painted again when the
/// copy is there. False when Windows refuses the thread.
pub(super) fn look_again(e: &mut Cache, hwnd: HWND, at: Area) -> bool {
    let (tx, got) = sync_channel(1);
    let id = hwnd as isize;
    let started = crate::shared::spawn(move || unsafe {
        let t0 = std::time::Instant::now();
        let px = grab_for(id as HWND, true, at);
        trace("look", t0, at.right - at.left, at.bottom - at.top);
        if tx.send(px).is_ok() {
            InvalidateRect(id as HWND, std::ptr::null(), 0);
        }
    });
    if started {
        e.look = Some((at, got));
    }
    started
}

/// Timings for tuning: set WINRUST_GLASS_TRACE to a file name and every capture and render is written there.
pub(super) fn trace(what: &str, t0: std::time::Instant, w: i32, h: i32) {
    static F: OnceLock<Option<String>> = OnceLock::new();
    if let Some(f) = F.get_or_init(|| std::env::var("WINRUST_GLASS_TRACE").ok()) {
        use std::io::Write;
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(o, "[{:>7.1}] {what} {w}x{h} {:.1} ms", since_start(), t0.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

/// Milliseconds since the first trace line: where the time between two steps went.
fn since_start() -> f32 {
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() * 1000.0
}

/// A line in the trace (see `trace`).
pub(crate) fn note(what: &str) {
    static F: OnceLock<Option<String>> = OnceLock::new();
    if let Some(f) = F.get_or_init(|| std::env::var("WINRUST_GLASS_TRACE").ok()) {
        use std::io::Write;
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(o, "[{:>7.1}] {what}", since_start());
        }
    }
}

/// The plain colour of a surface without glass, 0x00RRGGBB.
pub(super) fn flat(mat: Mat, light: bool) -> u32 {
    match (mat, light) {
        (Mat::Bar, true) => 0xECEEF2,
        (Mat::Bar, false) => 0x1E1E22,
        (Mat::Panel, true) => 0xF2F3F6,
        (Mat::Panel, false) => 0x1C1C1F,
        (Mat::Label, true) => 0xFBFBFC,
        (Mat::Label, false) => 0x2C2C30,
    }
}

/// Cuts the rounded corners into an opaque picture: soft edges, alpha premultiplied. Returns the solid span of each row.
pub(super) fn cut(px: &mut [u32], w: i32, h: i32, radius: i32) -> Vec<(i32, i32)> {
    let r = radius.clamp(0, w.min(h) / 2);
    let mut spans = vec![(0, w); h as usize];
    if r == 0 {
        return spans;
    }
    let rf = r as f32;
    for y in 0..h {
        let cy = if y < r { rf } else if y >= h - r { h as f32 - rf } else { continue };
        let py = y as f32 + 0.5;
        let mut first = r;
        for x in 0..r {
            // the same on both sides: the left corner's pixel x mirrors to w - 1 - x
            let fx = x as f32 + 0.5;
            let d = ((fx - rf).powi(2) + (py - cy).powi(2)).sqrt() - rf;
            let a = (0.5 - d).clamp(0.0, 1.0);
            if a >= 1.0 {
                first = first.min(x);
                continue;
            }
            for i in [(y * w + x) as usize, (y * w + w - 1 - x) as usize] {
                let p = px[i];
                let k = |c: u32| ((c & 255) as f32 * a) as u32;
                px[i] = ((a * 255.0) as u32) << 24 | k(p >> 16) << 16 | k(p >> 8) << 8 | k(p);
            }
        }
        spans[y as usize] = (first, w - first);
    }
    spans
}

#[cfg(test)]
mod backdrop_tests {
    use super::*;

    /// The rows copied whole give what averaging one pixel gives, also where the scene runs off the screen copy.
    #[test]
    fn whole_rows_equal_the_average_of_one_pixel() {
        let px: Vec<u32> = (0..50 * 40u32).map(|i| i.wrapping_mul(0x9E37_79B1)).collect();
        for ox in -30..60 {
            for oy in -30..50 {
                let mut want = [0u8, 0, 0, 255].repeat(20 * 15);
                averaged(&px, (50, 40), (ox, oy), (20, 15), 1, &mut want);
                assert!(backdrop(&px, (50, 40), (ox, oy), (20, 15), 1) == want, "{ox},{oy}");
            }
        }
        assert_eq!(backdrop(&[0x0010_2030, 0x0030_4050, 0, 0], (2, 1), (0, 0), (1, 1), 2), [0x20, 0x30, 0x40, 255]);
    }
}

//! Picking: the screen stands still under a full-size window, a magnifier follows the pointer.
//! Left click, Enter or Space takes a colour; with Shift it goes on. Esc or a right click ends it.
pub mod frame;
pub mod lens;
pub mod paint;

use crate::colour::{Format, Rgb};
use frame::Frame;
use lens::{Lens, Rect, ZOOMS};
use paint::Fonts;
use std::{cell::RefCell, ptr::null};
use winrust_gui::{draw, gui::*};
use windows_sys::Win32::{
    Graphics::Gdi::{InvalidateRect, UpdateWindow},
    System::LibraryLoader::GetModuleHandleW,
    UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
};

const TAKEN_TIMER: usize = 1;
const TAKEN_MS: u32 = 900;

pub enum End {
    /// Where the pointer was and the last colour taken, if any.
    Done((i32, i32), Option<Rgb>),
    /// The screen could not be read.
    Failed,
}

pub struct Pick {
    frame: Frame,
    /// Pointer in the picture's coordinates.
    at: (i32, i32),
    monitor: Rect,
    dpi: u32,
    zoom: usize,
    wheel: i32,
    format: Format,
    fonts: Fonts,
    shown: Rect,
    last: Option<Rgb>,
    /// Shift+click: "copied" is shown for a moment.
    taken: Option<bool>,
    /// The button went down here: its release counts, and it never reaches the window below.
    down: (bool, bool),
    armed: bool,
    over: bool,
}

impl Pick {
    fn lens(&self) -> Lens {
        Lens::new(self.zoom, self.dpi)
    }
    fn colour(&self) -> Option<Rgb> {
        self.frame.picture.get(self.at.0, self.at.1)
    }
    fn place(&self) -> Rect {
        self.lens().place(self.at, self.monitor)
    }
}

thread_local! {
    static PICK: RefCell<Option<Pick>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Pick) -> R) -> Option<R> {
    PICK.with_borrow_mut(|p| p.as_mut().map(f))
}

fn pointer() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// Runs until the user is done; `take` is called for each colour and says whether it was copied. The zoom comes back changed.
pub fn run(zoom: &mut usize, format: Format, take: fn(Rgb) -> bool) -> End {
    // physical pixels on every monitor; the program's own window stays as it is
    let old = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let end = session(zoom, format, take);
    unsafe { SetThreadDpiAwarenessContext(old) };
    end
}

fn session(zoom: &mut usize, format: Format, take: fn(Rgb) -> bool) -> End {
    let Some(frame) = Frame::capture() else { return End::Failed };
    let (x, y, w, h) = (frame.x, frame.y, frame.picture.w, frame.picture.h);
    let p = pointer();
    let at = (p.0 - x, p.1 - y);
    let (monitor, dpi) = frame::monitor(&frame, at);
    let mut pick = Pick {
        frame, at, monitor, dpi, zoom: (*zoom).min(ZOOMS.len() - 1), wheel: 0, format, fonts: Fonts::new(dpi),
        shown: Rect { left: 0, top: 0, right: 0, bottom: 0 }, last: None, taken: None, down: (false, false), armed: false, over: false,
    };
    pick.shown = pick.place();
    PICK.set(Some(pick));
    TAKE.set(Some(take));
    let hw = unsafe {
        let class = w_class();
        CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class.as_ptr(), gui_title().as_ptr(), WS_POPUP, x, y, w, h, std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(null()), null())
    };
    if hw.is_null() {
        PICK.set(None);
        return End::Failed;
    }
    unsafe {
        ShowWindow(hw, SW_SHOWNA);
        UpdateWindow(hw);
        winrust_common::fg::force(hw);
        with(|p| p.armed = true);
        let mut m: MSG = std::mem::zeroed();
        while with(|p| !p.over).unwrap_or(false) {
            if !winrust_common::msg::next(&mut m) {
                PostQuitMessage(m.wParam as i32); // the main loop has to see it too
                break;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        DestroyWindow(hw);
    }
    let Some(p) = PICK.take() else { return End::Failed };
    *zoom = p.zoom;
    End::Done((p.at.0 + p.frame.x, p.at.1 + p.frame.y), p.last)
}

thread_local!(static TAKE: std::cell::Cell<Option<fn(Rgb) -> bool>> = const { std::cell::Cell::new(None) });

fn gui_title() -> Vec<u16> {
    w(winrust_common::install::component_label("rust-color"))
}

fn w_class() -> Vec<u16> {
    let class = w("winrust-color-pick");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: unsafe { GetModuleHandleW(null()) },
        lpszClassName: class.as_ptr(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_CROSS) },
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wc) }; // 0 the second time: it is there already
    class
}

fn invalidate(h: HWND, r: Rect) {
    let r = RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    unsafe { InvalidateRect(h, &r, 0) };
}

/// Repaints the magnifier where it was and where it is now.
fn refresh(h: HWND) {
    if let Some((was, is)) = with(|p| {
        let now = p.place();
        (std::mem::replace(&mut p.shown, now), now)
    }) {
        invalidate(h, was);
        invalidate(h, is);
    }
}

/// Reads the pointer again.
fn moved(h: HWND) {
    let (x, y) = pointer();
    let changed = with(|p| {
        let at = (x - p.frame.x, y - p.frame.y);
        if at == p.at {
            return false;
        }
        p.at = at;
        let (monitor, dpi) = frame::monitor(&p.frame, at);
        p.monitor = monitor;
        if dpi != p.dpi {
            p.dpi = dpi;
            p.fonts = Fonts::new(dpi);
        }
        true
    });
    if changed == Some(true) {
        refresh(h);
    }
}

fn zoom_by(h: HWND, steps: i32) {
    with(|p| p.zoom = (p.zoom as i32).saturating_add(steps).clamp(0, ZOOMS.len() as i32 - 1) as usize);
    refresh(h);
}

/// Windows counts 120 for a notch of the wheel; touchpads send less and more often.
fn notches(sum: &mut i32, delta: i32) -> i32 {
    if (delta > 0) != (*sum > 0) {
        *sum = 0;
    }
    *sum += delta;
    let n = *sum / 120;
    *sum -= n * 120;
    n
}

fn take(h: HWND) {
    moved(h);
    let Some(Some(c)) = with(|p| p.colour()) else { return }; // beside the screens
    let more = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let copied = TAKE.get().is_some_and(|f| f(c)); // no borrow here: it works with other windows
    with(|p| {
        p.last = Some(c);
        p.taken = Some(copied);
        p.over = !more;
    });
    if more {
        unsafe { SetTimer(h, TAKEN_TIMER, TAKEN_MS, None) };
        refresh(h);
    }
}

fn stop() {
    with(|p| p.over = true);
}

fn key(h: HWND, vk: u16, repeated: bool) {
    let by = if unsafe { GetKeyState(VK_SHIFT as i32) } < 0 { 10 } else { 1 };
    let (dx, dy) = match vk {
        VK_LEFT => (-by, 0),
        VK_RIGHT => (by, 0),
        VK_UP => (0, -by),
        VK_DOWN => (0, by),
        // a repeat is the key that started picking, still held
        VK_RETURN | VK_SPACE if !repeated => return take(h),
        VK_ESCAPE => return stop(),
        VK_ADD | VK_OEM_PLUS => return zoom_by(h, 1),
        VK_SUBTRACT | VK_OEM_MINUS => return zoom_by(h, -1),
        _ => return,
    };
    let (x, y) = pointer();
    unsafe { SetCursorPos(x + dx, y + dy) }; // Windows keeps it on a monitor
    moved(h);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            with(|p| paint::paint(h, p));
            return 0;
        }
        WM_MOUSEMOVE => moved(h),
        WM_MOUSEWHEEL => {
            let n = with(|p| notches(&mut p.wheel, draw::point(wp as isize).1)).unwrap_or(0);
            if n != 0 {
                zoom_by(h, n);
            }
        }
        WM_LBUTTONDOWN => {
            with(|p| p.down.0 = true);
        }
        WM_RBUTTONDOWN => {
            with(|p| p.down.1 = true);
        }
        WM_LBUTTONUP if with(|p| std::mem::take(&mut p.down.0)) == Some(true) => take(h),
        WM_RBUTTONUP if with(|p| std::mem::take(&mut p.down.1)) == Some(true) => stop(),
        WM_KEYDOWN => key(h, wp as u16, lp & (1 << 30) != 0),
        WM_TIMER if wp == TAKEN_TIMER => {
            unsafe { KillTimer(h, TAKEN_TIMER) };
            with(|p| p.taken = None);
            refresh(h);
        }
        // another window came to the front, or the monitors changed: the still picture is no longer what is there
        WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize && with(|p| p.armed) == Some(true) => stop(),
        WM_DISPLAYCHANGE | WM_CLOSE => stop(),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_counts_whole_notches_and_forgets_on_a_turn() {
        let mut sum = 0;
        assert_eq!([120, 30, 30, 30, 30, -60, -60, -240, 360].map(|d| notches(&mut sum, d)), [1, 0, 0, 0, 1, 0, -1, -2, 3]);
    }
}

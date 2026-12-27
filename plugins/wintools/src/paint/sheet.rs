//! The window inside the window that shows the picture: painting, scrolling, the mouse and the keys without Ctrl.
use super::canvas::Area;
use super::input::{self, Drag, Keys, Then};
use super::state::*;
use super::tools::{TOOLS, Tool};
use super::view::{self, Look};
use super::{bar, commands, options, text, texts};
use crate::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

const CLASS: &str = "wintools-paint-sheet";

pub fn make(parent: HWND) -> HWND {
    let class = w(CLASS);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    ctl(parent, CLASS, "", WS_HSCROLL | WS_VSCROLL | WS_TABSTOP, 0, 1)
}

fn paint(h: HWND) {
    draw::paint(h, |dc, r| {
        let mut clip = r;
        unsafe { GetClipBox(dc, &mut clip) };
        let part = Area::new(clip.left, clip.top, clip.right - clip.left, clip.bottom - clip.top).cut(Area::new(0, 0, r.right, r.bottom));
        let around = theme::strip();
        let frame = with(|a| {
            let look = Look { around: bar::from_gdi(around), grid: a.grid.then_some(0xFFA0_A0A0) };
            let mut buf = std::mem::take(&mut a.buf);
            view::render(&a.view, &a.canvas, a.sel.float(), part, look, &mut buf);
            bar::show(dc, part.x, part.y, part.w, part.h, &buf);
            a.buf = buf;
            a.view.on_screen(a.sel.area())
        });
        let Some(f) = frame.filter(|f| !f.is_empty()) else { return };
        // black dots on a white line are seen on any picture
        unsafe {
            let pen = CreatePen(PS_DOT, 1, 0);
            let (op, ob) = (SelectObject(dc, pen), SelectObject(dc, GetStockObject(NULL_BRUSH)));
            SetBkMode(dc, OPAQUE as i32);
            SetBkColor(dc, 0x00FF_FFFF);
            Rectangle(dc, f.x - 1, f.y - 1, f.right() + 1, f.bottom() + 1);
            SelectObject(dc, op);
            SelectObject(dc, ob);
            DeleteObject(pen);
        }
    });
}

fn down_now(k: u16) -> bool {
    unsafe { GetKeyState(k as i32) < 0 }
}

fn keys(wp: WPARAM) -> Keys {
    Keys { shift: wp as u32 & 4 != 0, ctrl: wp as u32 & 8 != 0, alt: down_now(VK_MENU) } // MK_SHIFT, MK_CONTROL
}

pub fn after(t: Then) {
    match t {
        Then::Nothing => status(),
        Then::Titles => titles(),
        Then::Colours => {
            tools_redraw();
            status();
        }
        Then::Scrolled => all_new(),
        Then::Text(at, colour) => text::ask(at, colour),
    }
}

/// Scrolls by so many pixels of the window.
fn scroll(dx: i32, dy: i32) {
    let moved = with(|a| {
        let old = (a.view.x, a.view.y);
        a.view.scroll_to(old.0.saturating_add(dx), old.1.saturating_add(dy), (a.canvas.w, a.canvas.h));
        old != (a.view.x, a.view.y)
    });
    if moved == Some(true) {
        scroll_bars();
        with(|a| a.refresh_all());
    }
}

fn scroll_message(h: HWND, bar: i32, code: i32) {
    let mut i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..unsafe { std::mem::zeroed() } };
    if unsafe { GetScrollInfo(h, bar, &mut i) } == 0 {
        return;
    }
    let page = i.nPage as i32;
    let by = match code {
        SB_LINEUP => -px(40),
        SB_LINEDOWN => px(40),
        SB_PAGEUP => -page,
        SB_PAGEDOWN => page,
        SB_THUMBTRACK | SB_THUMBPOSITION => i.nTrackPos - i.nPos,
        SB_TOP => i32::MIN / 2,
        SB_BOTTOM => i32::MAX / 2,
        _ => return,
    };
    if bar == SB_HORZ { scroll(by, 0) } else { scroll(0, by) }
}

fn wheel(h: HWND, wp: WPARAM, lp: LPARAM, sideways: bool) {
    let turn = (wp >> 16) as u16 as i16 as i32;
    if wp as u32 & 8 != 0 {
        let (x, y) = draw::point(lp);
        let mut p = POINT { x, y };
        unsafe { ScreenToClient(h, &mut p) };
        return zoom_step(turn > 0, (p.x, p.y));
    }
    let by = turn * px(100) / 120;
    if sideways { scroll(by, 0) } else if wp as u32 & 4 != 0 { scroll(-by, 0) } else { scroll(0, -by) }
}

pub fn zoom_step(up: bool, at: (i32, i32)) {
    let to = with(|a| a.view.next(up)).unwrap_or(100);
    zoom_to(to, at);
}

pub fn zoom_to(zoom: i32, at: (i32, i32)) {
    with(|a| a.view.zoom_at(zoom, at, (a.canvas.w, a.canvas.h)));
    all_new();
}

pub fn set_tool(t: Tool) {
    let settled = with(|a| {
        if t == Tool::Picker && a.tool != t {
            a.before = a.tool;
        }
        // a frame means nothing to the other tools; what is held can still be moved with any
        if t != Tool::Select && a.sel.float().is_none() {
            a.settle();
        }
        a.tool = t;
    });
    if settled.is_some() {
        tools_redraw();
        titles();
    }
}

fn key(k: u16) {
    if down_now(VK_CONTROL) || down_now(VK_MENU) {
        return;
    }
    let step = if down_now(VK_SHIFT) { 10 } else { 1 };
    match k {
        VK_ESCAPE | VK_RETURN => {
            with(|a| {
                if !input::cancel(a) {
                    a.settle();
                }
            });
            titles();
        }
        VK_DELETE | VK_BACK => commands::command(texts::DELETE),
        VK_LEFT => arrow(-step, 0),
        VK_RIGHT => arrow(step, 0),
        VK_UP => arrow(0, -step),
        VK_DOWN => arrow(0, step),
        VK_PRIOR => scroll(0, -client(sheet()).1),
        VK_NEXT => scroll(0, client(sheet()).1),
        VK_OEM_4 => options::size_step(false), // [
        VK_OEM_6 => options::size_step(true),  // ]
        _ => {
            let busy = with(|a| a.drag.is_some()).unwrap_or(true);
            if let Some(t) = TOOLS.iter().find(|t| t.1 as u16 == k).filter(|_| !busy) {
                set_tool(t.0);
            }
        }
    }
}

/// Moves what is selected, or the picture when nothing is.
fn arrow(dx: i32, dy: i32) {
    let moved = with(|a| {
        let s = a.sel.area();
        if s.is_empty() || a.drag.is_some() {
            return false;
        }
        let hole = Some(a.colours[1]);
        input::move_to(a, s.x + dx, s.y + dy, hole);
        true
    });
    if moved == Some(true) { titles() } else { scroll(dx * px(40), dy * px(40)) }
}

fn cursor(h: HWND) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
    }
    let over = with(|a| {
        let q = a.view.pixel(p.x, p.y);
        let on = a.sel.area().has(q.0, q.1) && (a.tool == Tool::Select || a.sel.float().is_some());
        if on || matches!(a.drag, Some(Drag::Move { .. } | Drag::Pan { .. })) { IDC_SIZEALL } else if a.tool == Tool::Text { IDC_IBEAM } else { IDC_CROSS }
    });
    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), over.unwrap_or(IDC_ARROW))) };
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = draw::point(lp);
    match msg {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_SIZE => sheet_sized(x, y),
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            unsafe {
                SetFocus(h);
                if GetCapture() != h {
                    SetCapture(h);
                }
            }
            let button = match msg {
                WM_LBUTTONDOWN => 0,
                WM_RBUTTONDOWN => 1,
                _ => 2,
            };
            let then = with(|a| input::down(a, button, x, y, keys(wp))).unwrap_or(Then::Nothing);
            if with(|a| a.drag.is_none()).unwrap_or(true) {
                unsafe { ReleaseCapture() };
            }
            after(then);
        }
        WM_MOUSEMOVE => {
            if with(|a| a.mouse.is_none()).unwrap_or(false) {
                draw::track_leave(h);
            }
            let then = with(|a| input::motion(a, x, y, keys(wp))).unwrap_or(Then::Nothing);
            after(then);
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_CAPTURECHANGED => {
            let then = with(input::up).unwrap_or(Then::Nothing);
            if msg != WM_CAPTURECHANGED {
                unsafe { ReleaseCapture() };
            }
            if then != Then::Nothing {
                after(then);
            }
        }
        WM_MOUSELEAVE => {
            with(|a| a.mouse = None);
            status();
        }
        WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => {
            cursor(h);
            return 1;
        }
        WM_MOUSEWHEEL => wheel(h, wp, lp, false),
        WM_MOUSEHWHEEL => wheel(h, wp, lp, true),
        WM_HSCROLL => scroll_message(h, SB_HORZ, (wp & 0xffff) as i32),
        WM_VSCROLL => scroll_message(h, SB_VERT, (wp & 0xffff) as i32),
        WM_KEYDOWN => key(wp as u16),
        WM_GETDLGCODE => return (DLGC_WANTARROWS | DLGC_WANTCHARS) as LRESULT,
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

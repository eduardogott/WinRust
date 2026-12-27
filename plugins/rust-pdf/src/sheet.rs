//! The window inside the window: the pages, for reading (`reader`) or for sorting (`board`). Scrolling is here.
use crate::state::*;
use crate::{board, marks, paint, reader};
use pdf_core::desk::tiles;
use pdf_core::worker::{Job, Order};
use winrust_gui::{draw, gui::*};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

const CLASS: &str = "rust-pdf-sheet";
/// Scrolls on while the mouse is held outside.
const DRAGGING: usize = 1;

pub fn make(parent: HWND) -> HWND {
    let class = w(CLASS);
    unsafe {
        let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    ctl(parent, CLASS, "", WS_HSCROLL | WS_VSCROLL | WS_TABSTOP, 0, 1)
}

/// Orders what the view needs: pictures, then those of the next pages; texts, then those for the search.
pub fn wishes(a: &mut App) {
    let (mut draw, mut read) = (Vec::new(), Vec::new());
    let first = a.page();
    let seen = if a.sorting { a.board.seen(a.board_y, a.high) } else { a.column.seen(a.y, a.high) };
    let near = seen.start.saturating_sub(1)..(seen.end + 1).min(a.pages().len());
    for i in seen.clone().chain(near.end.saturating_sub(1)..near.end).chain(near.start..seen.start) {
        let Some(s) = a.pages().get(i).cloned() else { continue };
        let list = if a.sorting { vec![board::tile(&s)] } else {
            let Some((x, y, ..)) = a.column.page(i, a.wide) else { continue };
            // of a very large page only what is seen
            if !seen.contains(&i) && a.scale > 4.0 { continue }
            tiles(&s, a.scale, (a.x - x, a.y - y, a.wide, a.high))
        };
        for t in list.into_iter().filter(|t| t.view.w > 0) {
            if a.pictures.get(&t).is_none() {
                draw.push(Order { file: s.file.clone(), job: Job::Draw(t.view, t.marks) });
            }
        }
        if !a.sorting && !a.known.has(&s) {
            read.push(Order { file: s.file.clone(), job: Job::Text(s.page) });
        }
    }
    let more: Vec<usize> = a.find.left(first).take(8).collect();
    for i in more {
        let s = &a.pages()[i];
        read.push(Order { file: s.file.clone(), job: Job::Text(s.page) });
    }
    if let Some(m) = a.doc.main.clone().filter(|_| a.contents.is_empty() && a.options.contents) {
        read.push(Order { file: m, job: Job::Contents });
    }
    a.drawer.want(draw);
    a.reader.want(read);
}

fn paint_all(h: HWND) {
    draw::paint(h, |dc, r| {
        with(|a| {
            a.pictures.round();
            if a.pages().is_empty() { paint::nothing(dc, &r) } else if a.sorting { board::paint(a, dc, &r) } else { reader::paint(a, dc, &r) }
            wishes(a);
        });
    });
}

pub fn scroll_bars() {
    let Some((h, v)) = with(|a| {
        a.settle();
        let v = if a.sorting { [(SB_HORZ, 0, a.wide, 0), (SB_VERT, a.board.height(), a.high, a.board_y)] } else { [(SB_HORZ, a.column.width, a.wide, a.x), (SB_VERT, a.column.height, a.high, a.y)] };
        (a.sheet as HWND, v)
    }) else { return };
    for (bar, all, page, at) in v {
        let i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMin: 0, nMax: (all - 1).max(0), nPage: page.max(0) as u32, nPos: at, nTrackPos: 0 };
        unsafe { SetScrollInfo(h, bar, &i, 1) };
    }
}

pub fn scroll(dx: i32, dy: i32) {
    let moved = with(|a| {
        let old = (a.x, a.y, a.board_y);
        if a.sorting { a.board_y = a.board_y.saturating_add(dy) } else { (a.x, a.y) = (a.x.saturating_add(dx), a.y.saturating_add(dy)) }
        a.settle();
        old != (a.x, a.y, a.board_y)
    });
    if moved == Some(true) {
        scroll_bars();
        fresh();
    }
}

fn scroll_message(h: HWND, bar: i32, code: i32) {
    let mut i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..unsafe { std::mem::zeroed() } };
    if unsafe { GetScrollInfo(h, bar, &mut i) } == 0 {
        return;
    }
    let page = i.nPage as i32;
    let by = match code {
        SB_LINEUP => -px(60),
        SB_LINEDOWN => px(60),
        SB_PAGEUP => -page * 9 / 10,
        SB_PAGEDOWN => page * 9 / 10,
        SB_THUMBTRACK | SB_THUMBPOSITION => i.nTrackPos - i.nPos,
        SB_TOP => i32::MIN / 2,
        SB_BOTTOM => i32::MAX / 2,
        _ => return,
    };
    if bar == SB_HORZ { scroll(by, 0) } else { scroll(0, by) }
}

/// Another zoom; the point `at` of the view stays where it is.
pub fn zoom(scale: f32, at: (i32, i32)) {
    with(|a| {
        a.fit = Fit::Free;
        a.place_again(Some(scale.clamp(real() * 0.1, real() * 16.0)), at);
    });
    scroll_bars();
    fresh();
}

pub fn zoom_step(up: bool, at: (i32, i32)) {
    const STEPS: [f32; 17] = [0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 3.0, 4.0, 6.0, 10.0, 16.0];
    let now = with(|a| a.scale / real()).unwrap_or(1.0);
    let to = if up { STEPS.into_iter().find(|s| *s > now * 1.01) } else { STEPS.into_iter().rev().find(|s| *s < now * 0.99) };
    if let Some(s) = to {
        zoom(s * real(), at);
    }
}

pub fn fit(f: Fit) {
    with(|a| {
        a.fit = f;
        a.options.fit = f;
        a.options.save();
        a.place_again(None, (a.wide / 2, 0));
    });
    scroll_bars();
    fresh();
}

fn wheel(h: HWND, wp: WPARAM, lp: LPARAM, sideways: bool) {
    let turn = (wp >> 16) as u16 as i16 as i32;
    if wp as u32 & 8 != 0 {
        let (x, y) = draw::point(lp);
        let mut p = POINT { x, y };
        unsafe { ScreenToClient(h, &mut p) };
        if !with(|a| a.sorting).unwrap_or(true) {
            zoom_step(turn > 0, (p.x, p.y));
        }
        return;
    }
    let by = turn * px(120) / 120;
    if sideways { scroll(by, 0) } else if wp as u32 & 4 != 0 { scroll(-by, 0) } else { scroll(0, -by) }
}

fn key(k: u16) {
    let down = |k: u16| unsafe { GetKeyState(k as i32) < 0 };
    let Some((sorting, high)) = with(|a| (a.sorting, a.high)) else { return };
    if down(VK_MENU) || down(VK_CONTROL) && !matches!(k, VK_HOME | VK_END) {
        return;
    }
    match k {
        VK_HOME => scroll(0, i32::MIN / 2),
        VK_END => scroll(0, i32::MAX / 2),
        VK_PRIOR => scroll(0, -high * 9 / 10),
        VK_NEXT => scroll(0, high * 9 / 10),
        VK_SPACE => scroll(0, if down(VK_SHIFT) { -high * 9 / 10 } else { high * 9 / 10 }),
        VK_ESCAPE => crate::commands::escape(),
        VK_DELETE => crate::commands::command(crate::texts::DELETE),
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if sorting => board::arrow(k, down(VK_SHIFT)),
        VK_RETURN if sorting => board::read_chosen(),
        VK_LEFT => scroll(-px(60), 0),
        VK_RIGHT => scroll(px(60), 0),
        VK_UP => scroll(0, -px(60)),
        VK_DOWN => scroll(0, px(60)),
        _ => marks::key(k),
    }
}

/// The mouse is held outside of the view: the pages come to it.
fn drag_on(h: HWND) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
    }
    let (_, high) = client(h);
    let by = if p.y < 0 { p.y } else if p.y > high { p.y - high } else { return };
    scroll(0, by.clamp(-px(60), px(60)));
    moved(p.x, p.y);
}

fn moved(x: i32, y: i32) {
    if with(|a| a.sorting) == Some(true) { board::moved(x, y) } else { reader::moved(x, y) }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = draw::point(lp);
    let sorting = || with(|a| a.sorting).unwrap_or(false);
    match msg {
        WM_PAINT => paint_all(h),
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            let new = with(|a| (a.wide, a.high) != (x, y) && {
                let top = (a.wide / 2, 0);
                (a.wide, a.high) = (x, y);
                a.place_again(None, top);
                true
            });
            if new == Some(true) {
                scroll_bars();
                fresh();
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MBUTTONDOWN => {
            unsafe {
                SetFocus(h);
                SetCapture(h);
                SetTimer(h, DRAGGING, 40, None);
            }
            with(|a| a.notice.clear());
            let twice = msg == WM_LBUTTONDBLCLK;
            if sorting() { board::down(x, y, wp as u32, twice) } else { reader::down(x, y, wp as u32, twice, msg == WM_MBUTTONDOWN) }
        }
        WM_RBUTTONUP => {
            if sorting() && !with(|a| a.board.at(x, y + a.board_y).is_some_and(|i| a.chosen.contains(&i))).unwrap_or(false) {
                board::down(x, y, 0, false);
                with(|a| a.drag = None);
            }
            crate::menus::popup(h, x, y);
        }
        WM_MOUSEMOVE => {
            draw::track_leave(h);
            moved(x, y);
        }
        WM_MOUSELEAVE => reader::left(),
        WM_TIMER if wp == DRAGGING => drag_on(h),
        WM_LBUTTONUP | WM_MBUTTONUP | WM_CAPTURECHANGED => {
            unsafe {
                KillTimer(h, DRAGGING);
            }
            if sorting() { board::up(x, y, msg != WM_CAPTURECHANGED) } else { reader::up(x, y, msg != WM_CAPTURECHANGED) }
            if msg != WM_CAPTURECHANGED {
                unsafe { ReleaseCapture() };
            }
        }
        WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => {
            reader::cursor();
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

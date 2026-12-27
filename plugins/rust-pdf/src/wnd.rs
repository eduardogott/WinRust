//! The window: bars above and below, the contents at the side, the pages in the middle.
use crate::state::*;
use crate::texts::*;
use crate::{bar, busy, commands, contents, files, menus, scanner, search, sheet};
use pdf_core::desk::Tile;
use pdf_core::worker::Done;
use std::path::PathBuf;
use winrust_gui::{draw, gui::*};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP};

const PLUS: u16 = VK_OEM_PLUS;
const MINUS: u16 = VK_OEM_MINUS;

const KEYS: [(bool, u16, usize); 28] = [
    (true, b'O' as u16, OPEN), (true, b'I' as u16, ADD), (true, b'N' as u16, SCAN), (true, b'S' as u16, SAVE), (true, b'P' as u16, PRINT), (true, b'W' as u16, EXIT),
    (true, b'Z' as u16, UNDO), (true, b'Y' as u16, REDO), (true, b'C' as u16, COPY), (true, b'A' as u16, ALL), (true, b'F' as u16, FIND), (false, VK_F3, NEXT),
    (true, b'B' as u16, BOARD), (true, b'R' as u16, RIGHT), (true, VK_DELETE, TAKE_OUT), (true, b'E' as u16, EXTRACT), (true, PLUS, BIGGER), (true, VK_ADD, BIGGER), (true, MINUS, SMALLER), (true, VK_SUBTRACT, SMALLER),
    (true, b'0' as u16, REAL), (true, VK_NUMPAD0, REAL), (true, b'1' as u16, WIDE), (true, b'2' as u16, WHOLE), (true, b'T' as u16, CONTENTS), (true, b'D' as u16, NIGHT), (true, b'G' as u16, GO), (false, VK_F4, BOARD),
];

thread_local!(static FIRST: std::cell::RefCell<(Option<PathBuf>, bool)> = const { std::cell::RefCell::new((None, false)) });
const WM_BEGIN: u32 = WM_APP + 3;

pub fn run(file: Option<PathBuf>, scan: bool) {
    FIRST.set((file, scan));
    let h = window("rust-pdf", program(), 1060, 820, proc, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0);
    unsafe { PostMessageW(h, WM_BEGIN, 0, 0) };
    winrust_gui::gui::run(h, &KEYS);
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (Some((sheet, find, tree)), side) = (with(|a| (a.sheet as HWND, a.find_box as HWND, a.tree as HWND)), contents::shown()) else { return };
    menus::layout(h);
    let top = bar::height(cx);
    let high = cy - top - px(bar::STATUS);
    let left = if side { px(250).min(cx / 3) } else { 0 };
    let wide = px(220).min(cx - px(94 * 4 + 20));
    place(find, cx - wide - px(8), px(5), wide, px(bar::ROW - 10));
    place(tree, 0, top, left, high);
    unsafe { ShowWindow(tree, if side { SW_SHOWNA } else { SW_HIDE }) };
    place(sheet, left, top, cx - left, high);
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, std::ptr::null(), 0) };
}

fn dropped(h: HWND, drop: HDROP) {
    let mut p = POINT { x: 0, y: 0 };
    let mut all: Vec<PathBuf> = Vec::new();
    unsafe {
        DragQueryPoint(drop, &mut p);
        for i in 0..DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) {
            let mut b = vec![0u16; DragQueryFileW(drop, i, std::ptr::null_mut(), 0) as usize + 1];
            DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32);
            all.push(from_w(&b).into());
        }
        DragFinish(drop);
        ClientToScreen(h, &mut p);
        ScreenToClient(sheet_h(), &mut p);
        SetForegroundWindow(h);
    }
    files::dropped(all, p.x, p.y);
}

use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};

/// A picture or a text from the worker threads.
fn worked(lp: LPARAM) {
    let (id, d) = work(lp);
    match d {
        Done::Draw(view, marks, i) => {
            with(|a| {
                a.pictures.put(Tile { file: id, view, marks }, i);
                a.repaint();
            });
        }
        Done::Text(page, t, l) => {
            with(|a| {
                a.known.put(id, page, t, l);
                search::read(a, id, page);
                a.repaint();
            });
            if with(|a| a.find.active()) == Some(true) {
                sheet::scroll_bars();
                titles();
            }
        }
        Done::Contents(e, _) => {
            if with(|a| a.doc.base().is_some_and(|m| m.id == id)) == Some(true) {
                contents::fill(e);
            }
        }
    }
}

fn notified(lp: LPARAM) {
    let (id, code) = notification(lp);
    if id == contents::TREE && code == TVN_SELCHANGEDW {
        let n = unsafe { &*(lp as *const NMTREEVIEWW) };
        // only what the person chose, not what filling the tree does
        if n.action != TVC_UNKNOWN {
            contents::chosen(n.itemNew.hItem);
        }
    }
}

fn command(h: HWND, wp: WPARAM) {
    let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
    match id {
        search::BOX if code == EN_CHANGE => search::typed(h),
        search::BOX => {}
        i if (menus::FIRST..menus::FIRST + 4).contains(&i) => menus::open(i - menus::FIRST),
        i => commands::command(i),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = draw::point(lp);
    match msg {
        WM_CREATE => {
            start(h);
            menus::make(h);
            let (find, tree, sheet) = (search::make(h), contents::make(h), sheet::make(h));
            with(|a| (a.find_box, a.tree, a.sheet) = (find as isize, tree as isize, sheet as isize));
            unsafe { DragAcceptFiles(h, 1) };
        }
        WM_BEGIN => {
            let (file, scan) = FIRST.take();
            if let Some(f) = file {
                files::open(vec![f]);
            }
            if scan {
                scanner::show();
            }
        }
        WM_SIZE if wp != SIZE_MINIMIZED as usize => layout(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(560), y: px(400) } },
        WM_PAINT => bar::paint(h),
        WM_ERASEBKGND => return 1,
        WM_SETFOCUS => _ = unsafe { SetFocus(sheet_h()) },
        WM_WORK => worked(lp),
        busy::WM_BUSY => busy::news(lp),
        WM_NOTIFY => notified(lp),
        WM_TIMER => search::timer(h, wp),
        WM_COMMAND => command(h, wp),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => bar::click(h, at),
        WM_MOUSEMOVE => {
            draw::track_leave(h);
            bar::hover(h, Some(at));
        }
        WM_MOUSELEAVE => bar::hover(h, None),
        WM_DROPFILES => dropped(h, wp as HDROP),
        WM_CLOSE => files::leave(move || {
            // work that goes on is ended first: it writes its files whole or not at all
            busy::stop();
            unsafe { DestroyWindow(main_h()) };
        }),
        WM_QUERYENDSESSION => return !with(|a| a.doc.changed()).unwrap_or(false) as LRESULT,
        WM_DESTROY => {
            menus::end();
            end();
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

//! Paint: a small editor for pictures. The first group of modules knows nothing of Windows, the second one is the window.
mod brush;
mod canvas;
mod fill;
mod history;
mod layer;
mod selection;
mod shapes;
mod sizes;
mod tools;
mod transform;
mod view;

mod bar;
mod clipboard;
mod commands;
mod dib;
mod files;
mod input;
mod options;
mod sheet;
mod state;
mod text;
mod texts;
#[cfg(all(test, windows))]
mod window_tests;

use crate::gui::*;
use state::with;
use std::path::PathBuf;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};

const CLASS: &str = "wintools-paint";

pub fn run(path: Option<PathBuf>) {
    files::com_init();
    let h = window(CLASS, texts::program(), 1230, 850, proc, MAIN, 0);
    state::titles();
    layout(h); // a hidden window is told its size only when it is shown: too late for fitting the picture
    if let Some(p) = path {
        // a new file named on the command line is made when it is saved
        if p.exists() || files::Format::of(&p).is_none() {
            commands::load(p);
        } else {
            with(|a| a.path = Some(p));
            state::titles();
        }
    }
    let ctrl = |k: u16, id| (true, k, id);
    crate::gui::run(h, &[
        ctrl(b'N' as u16, texts::NEW), ctrl(b'O' as u16, texts::OPEN), ctrl(b'S' as u16, texts::SAVE), ctrl(b'W' as u16, texts::EXIT), ctrl(b'Z' as u16, texts::UNDO), ctrl(b'Y' as u16, texts::REDO),
        ctrl(b'X' as u16, texts::CUT), ctrl(b'C' as u16, texts::COPY), ctrl(b'V' as u16, texts::PASTE), ctrl(b'A' as u16, texts::ALL), ctrl(b'E' as u16, texts::RESIZE), ctrl(b'G' as u16, texts::GRID),
        ctrl(VK_OEM_PLUS, texts::BIGGER), ctrl(VK_ADD, texts::BIGGER), ctrl(VK_OEM_MINUS, texts::SMALLER), ctrl(VK_SUBTRACT, texts::SMALLER), ctrl(b'0' as u16, texts::REAL), ctrl(VK_NUMPAD0, texts::REAL),
    ]);
}

fn layout(h: HWND) {
    let (cx, cy) = client(h);
    options::layout(h);
    let top = bar::height(cx);
    place(state::sheet(), 0, top, cx, cy - top - px(bar::STATUS));
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, std::ptr::null(), 0) };
}

fn dropped(drop: HDROP) -> Option<PathBuf> {
    let mut b = vec![0u16; 32768];
    let n = unsafe { DragQueryFileW(drop, 0, b.as_mut_ptr(), b.len() as u32) };
    unsafe { DragFinish(drop) };
    (n > 0).then(|| from_w(&b).into())
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = crate::draw::point(lp);
    match msg {
        WM_CREATE => {
            if !state::start(h) {
                return -1;
            }
            options::make(h);
            let sheet = sheet::make(h);
            with(|a| a.sheet = sheet as isize);
            unsafe { DragAcceptFiles(h, 1) };
        }
        WM_SIZE => layout(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(520), y: px(400) } },
        WM_PAINT => bar::paint(h),
        WM_SETFOCUS => unsafe {
            SetFocus(state::sheet());
        },
        WM_COMMAND if (options::MENUS..options::MENUS + 4).contains(&(wp & 0xffff)) => options::open_menu((wp & 0xffff) - options::MENUS),
        WM_COMMAND => commands::command(wp & 0xffff),
        WM_LBUTTONDOWN => options::click(h, at, 0),
        WM_RBUTTONDOWN => options::click(h, at, 1),
        WM_MOUSEMOVE => {
            crate::draw::track_leave(h);
            options::hover(h, Some(at));
        }
        WM_MOUSELEAVE => options::hover(h, None),
        WM_SYSCOMMAND if wp & 0xfff0 == SC_KEYMENU as usize && lp == 0 => {} // Alt picks a colour here, it does not open a menu
        WM_DROPFILES => {
            if let Some(p) = dropped(wp as HDROP) {
                commands::open(p);
            }
        }
        WM_CLOSE => {
            if commands::may_discard() {
                unsafe { DestroyWindow(h) };
            }
        }
        WM_QUERYENDSESSION => return !with(|a| a.changed()).unwrap_or(false) as LRESULT,
        WM_DESTROY => {
            options::end();
            state::end();
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

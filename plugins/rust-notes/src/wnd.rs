//! The window: bars above and below, the notebooks or the headings at the side, the page in the middle.
use crate::state::*;
use crate::{bar, book, edit as page, files, finder, later, menus, outline, pictures, rescue, texts};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use winrust_gui::{draw, gui::*};

const WM_BEGIN: u32 = WM_APP + 3;

thread_local! {
    static FIRST: RefCell<(Option<PathBuf>, bool)> = const { RefCell::new((None, false)) };
    static SPLITTING: Cell<bool> = const { Cell::new(false) };
}

pub fn run(file: Option<PathBuf>, alone: bool) {
    unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    let alone = alone || file.is_some();
    FIRST.set((file, alone));
    let title = if alone { texts::program_markdown() } else { texts::program_notes() };
    let h = window("rust-notes", title, if alone { 940 } else { 1120 }, 780, proc, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0);
    unsafe { PostMessageW(h, WM_BEGIN, 0, 0) };
    winrust_gui::gui::run(h, &[]);
}

fn side(cx: i32) -> i32 {
    with(|a| if a.pane() { px(a.options.side).min(cx * 2 / 3) } else { 0 }).unwrap_or(0)
}

/// The line between the pane and the page; the mouse can pull it.
pub fn splitter(h: HWND) -> Option<RECT> {
    let (cx, cy) = client(h);
    let x = side(cx);
    (x > 0).then(|| RECT { left: x, top: bar::height(cx), right: x + px(1), bottom: cy - px(bar::STATUS) })
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let Some((sheet, tree, search)) = with(|a| (a.sheet as HWND, a.tree as HWND, a.search_box as HWND)) else { return };
    menus::layout(h);
    let top = bar::height(cx);
    finder::layout(cx, top);
    let (high, left) = (cy - top - px(bar::STATUS), side(cx));
    let head = if search.is_null() { 0 } else { px(34) };
    if !search.is_null() { place(search, px(6), top + px(5), left - px(12), px(25)) }
    place(tree, 0, top + head, left, high - head);
    for c in [tree, search] { unsafe { ShowWindow(c, if left > 0 { SW_SHOWNA } else { SW_HIDE }) }; }
    let gap = if left > 0 { px(4) } else { 0 };
    place(sheet, left + gap, top, cx - left - gap, high);
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

fn dropped(h: HWND, drop: HDROP) {
    let mut all: Vec<PathBuf> = Vec::new();
    unsafe {
        for i in 0..DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) {
            let mut b = vec![0u16; DragQueryFileW(drop, i, std::ptr::null_mut(), 0) as usize + 1];
            DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32);
            all.push(from_w(&b).into());
        }
        DragFinish(drop);
        SetForegroundWindow(h);
    }
    for p in all {
        if pictures::is_picture(&p) {
            if with(|a| a.open) == Some(true) { pictures::from(&p) }
        } else {
            files::open(&p);
        }
    }
}

fn begin(h: HWND) {
    let (file, alone) = FIRST.take();
    if alone {
        if let Some(f) = file { files::load(&f); }
        rescue::offer(h);
    } else {
        book::begin();
    }
    unsafe {
        SetTimer(h, files::LOOK, 3000, None);
        SetFocus(sheet_h());
    }
}

fn command(wp: WPARAM) {
    let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
    match id {
        finder::FIND_BOX => if code == EN_CHANGE { finder::typed() },
        book::SEARCH_BOX => if code == EN_CHANGE { book::search::typed() },
        finder::REPLACE_BOX => {}
        i if (menus::FIRST..menus::FIRST + 5).contains(&i) => menus::open(i - menus::FIRST),
        _ => {}
    }
}

fn made(h: HWND) {
    let alone = FIRST.with_borrow(|f| f.1);
    if !start(h, !alone) {
        // without Direct2D there is no page
        info(h, texts::failed());
        std::process::exit(1);
    }
    menus::make(h);
    let ([find, replace], tree, sheet) = (finder::make(h), book::make(h), page::make(h));
    let search = if alone { std::ptr::null_mut() } else { book::search::make(h) };
    with(|a| (a.find_box, a.replace_box, a.tree, a.sheet, a.search_box) = (find as isize, replace as isize, tree as isize, sheet as isize, search as isize));
    unsafe { DragAcceptFiles(h, 1) };
}

fn timer(id: usize) {
    match id {
        files::SAVE => files::tick(),
        files::LOOK => if unsafe { GetForegroundWindow() } == main_h() { files::look() },
        outline::TIMER => outline::fill(),
        book::search::TIMER => book::search::begin(),
        _ => {}
    }
}

fn mouse(h: HWND, msg: u32, at: (i32, i32)) {
    let on_line = || splitter(h).is_some_and(|r| at.0 >= r.left - px(2) && at.0 < r.left + px(5) && at.1 >= r.top && at.1 < r.bottom);
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => if !bar::click(h, at) && on_line() {
            SPLITTING.set(true);
            unsafe { SetCapture(h) };
        },
        WM_MOUSEMOVE if SPLITTING.get() => {
            with(|a| a.options.side = (at.0 * 96 / px(96)).clamp(120, 900));
            layout(h);
            fresh();
        }
        WM_MOUSEMOVE if book::drag::moved(h, at) => {}
        WM_MOUSEMOVE => {
            draw::track_leave(h);
            bar::hover(h, Some(at));
            if on_line() { unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_SIZEWE)) }; }
        }
        _ => {
            if SPLITTING.replace(false) { with(|a| a.options.save()); }
            book::drag::done(h, at, msg == WM_LBUTTONUP);
            unsafe { ReleaseCapture() };
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => made(h),
        WM_BEGIN => begin(h),
        WM_SIZE if wp != SIZE_MINIMIZED as usize => layout(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(460), y: px(360) } },
        WM_PAINT => bar::paint(h),
        WM_ERASEBKGND => return 1,
        WM_SETFOCUS => _ = unsafe { SetFocus(sheet_h()) },
        WM_ACTIVATE if wp & 0xffff != 0 => {
            files::look();
            book::again();
            return unsafe { DefWindowProcW(h, msg, wp, lp) };
        }
        page::pictures::WM_PICTURE => {
            if with(|a| {
                let any = a.view.pictures.take();
                if any { a.view.again() }
                any
            }) == Some(true) { fresh() }
        }
        later::WM_LATER => later::done(wp, lp),
        WM_NOTIFY => return book::notified(lp),
        WM_TIMER => timer(wp),
        WM_COMMAND => command(wp),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MOUSEMOVE | WM_LBUTTONUP => mouse(h, msg, draw::point(lp)),
        WM_CAPTURECHANGED => if lp as HWND != h && lp != 0 { mouse(h, msg, (0, 0)) },
        WM_MOUSELEAVE => bar::hover(h, None),
        WM_DROPFILES => dropped(h, wp as HDROP),
        WM_CLOSE => if files::leave() { unsafe { DestroyWindow(h) }; },
        // a page is saved, and a file asks: Windows waits for that
        WM_QUERYENDSESSION => {
            rescue::write();
            return (with(|a| a.book) == Some(true) && files::store() || with(|a| a.doc.changed()) != Some(true)) as LRESULT;
        }
        WM_DESTROY => {
            book::end();
            end();
            unsafe { PostQuitMessage(0) };
        }
        _ => {
            let r = unsafe { DefWindowProcW(h, msg, wp, lp) };
            if msg == winrust_common::style::msg() {
                with(|a| {
                    a.view.gfx.new_look();
                    a.view.again();
                });
                fresh();
            }
            return r;
        }
    }
    0
}

//! The mouse: the highlight follows it, on the map and in the lists.
use crate::{layout::{APP, View}, menu};
use std::ptr::null;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::InvalidateRect, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub(crate) fn client(hwnd: HWND) -> RECT {
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(hwnd, &mut rc) };
    rc
}

fn point(lp: LPARAM) -> (i32, i32) { ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32) }

pub(crate) fn moved(hwnd: HWND, wp: WPARAM, lp: LPARAM) {
    let (rc, y) = (client(hwnd), point(lp).1);
    let dirty = APP.with_borrow_mut(|a| {
        if std::mem::replace(&mut a.mouse, lp) == lp { return vec![]; }
        if a.view == View::Map { return a.hover(lp, rc); }
        a.drag &= wp & 1 != 0; // MK_LBUTTON: let go outside the window
        if a.drag {
            a.drag_to(y, rc.right, rc.bottom);
            return vec![rc];
        }
        match a.row_at(y, rc.bottom) { Some(n) if n != a.row => { a.row = n; vec![rc] } _ => vec![] }
    });
    for r in dirty { unsafe { InvalidateRect(hwnd, &r, 0) }; }
}

pub(crate) fn click(hwnd: HWND, lp: LPARAM) {
    let (rc, (x, y)) = (client(hwnd), point(lp));
    let act = APP.with_borrow_mut(|a| {
        let on = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if let Some(n) = a.tabs(rc.right).iter().position(on) {
            let view = [View::Map, View::Types][n];
            if (a.view == View::Map) != (view == View::Map) || a.view == View::Files { a.show(view); }
            return false;
        }
        if a.view == View::Map {
            a.hot = a.hit(lp);
            return true;
        }
        if a.bar(rc.right, rc.bottom).is_some_and(|b| on(&b.0)) {
            a.drag = true;
            a.drag_to(y, rc.right, rc.bottom);
            return false;
        }
        let n = a.row_at(y, rc.bottom);
        if let Some(n) = n { a.row = n; }
        n.is_some()
    });
    if act { menu::activate(hwnd, unsafe { GetKeyState(VK_CONTROL as i32) } < 0); }
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

pub(crate) fn wheel(hwnd: HWND, wp: WPARAM) {
    thread_local!(static REST: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }); // touchpads turn the wheel by parts of a notch
    let turned = REST.get() + (wp >> 16) as i16 as i32;
    let rows = turned * 3 / 120;
    REST.set(turned - rows * 40);
    if rows == 0 { return; }
    let rc = client(hwnd);
    APP.with_borrow_mut(|a| if a.view != View::Map {
        a.scroll(a.top as i64 - rows as i64, rc.bottom);
        if let Some(n) = a.row_at(point(a.mouse).1, rc.bottom) { a.row = n; }
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

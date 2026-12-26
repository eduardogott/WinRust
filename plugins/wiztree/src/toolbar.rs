//! What a view can do besides its rows: as buttons above the list, and the same commands in its context menu.
use crate::{dups, grew, layout::{APP, App, View}, mouse::client, paint::Canvas, wide};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::{ClientToScreen, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER}, UI::WindowsAndMessaging::*};
use winrust_common::style::pal;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cmd { Find, Stop, LeastMenu, Least(u64), KeepNewest, KeepOldest, KeepHere, Clear, Delete, OpenAll, CloseAll, Again, BaseMenu, Base(u64), Forget }

/// A line of a context menu. `on`: with a check mark.
pub(crate) struct Item { pub(crate) cmd: Cmd, pub(crate) text: String, pub(crate) key: String, pub(crate) on: bool }

/// Ids of view commands in the context menu start here.
pub(crate) const FIRST: usize = 100;

impl Item {
    pub(crate) fn new(cmd: Cmd, text: &str) -> Item { Item { cmd, text: text.into(), key: String::new(), on: false } }
}

/// The view's buttons, from left to right; the ones that do not fit are left to the menu. The first is the one to press.
pub(crate) fn draw(a: &mut App, c: &Canvas, items: Vec<(Cmd, String)>) {
    let (k, p) = (a.k(), pal());
    let (row, top, pad, gap) = ((26.0 * k) as i32, a.bars().0, (12.0 * k) as i32, (6.0 * k) as i32);
    let mut x = pad;
    a.buttons.clear();
    for (n, (cmd, text)) in items.into_iter().enumerate() {
        let r = RECT { left: x, top, right: x + c.width(&text) + 2 * pad, bottom: top + row - gap / 2 };
        if r.right > c.w - pad && n > 0 { break; }
        c.fill(&r, if n == 0 { p.accent } else if a.over == Some(n) { p.line } else { p.active });
        if n == 0 && a.over == Some(0) { c.frame(&r, p.text); }
        c.text(&text, r, if n == 0 { on(p.accent) } else { p.text }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        x = r.right + gap;
        a.buttons.push((r, cmd));
    }
}

/// Black or white, whichever can be read on `c`.
pub(crate) fn on(c: u32) -> u32 {
    let (r, g, b) = (c & 0xFF, c >> 8 & 0xFF, c >> 16 & 0xFF);
    if r * 299 + g * 587 + b * 114 > 150_000 { 0 } else { 0x00FF_FFFF }
}

pub(crate) fn hit(a: &App, x: i32, y: i32) -> Option<usize> {
    a.buttons.iter().position(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

pub(crate) unsafe fn append(m: HMENU, first: usize, items: &[Item]) {
    for (n, i) in items.iter().enumerate() {
        let s = if i.key.is_empty() { i.text.clone() } else { format!("{}\t{}", i.text, i.key) };
        unsafe { AppendMenuW(m, if i.on { MF_STRING | MF_CHECKED } else { MF_STRING }, first + n, wide(&s).as_ptr()) };
    }
}

/// A menu under the button of `cmd` (or in the corner, when it did not fit).
fn choose(hwnd: HWND, cmd: Cmd, items: Vec<Item>) {
    let mut at = APP.with_borrow(|a| {
        let r = a.buttons.iter().find(|b| b.1 == cmd).map(|b| b.0);
        r.map_or(POINT { x: 0, y: a.bars().0 }, |r| POINT { x: r.left, y: r.bottom })
    });
    unsafe {
        ClientToScreen(hwnd, &mut at);
        let m = CreatePopupMenu();
        append(m, FIRST, &items);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, std::ptr::null());
        DestroyMenu(m);
        if let Some(i) = (picked as usize).checked_sub(FIRST).and_then(|n| items.get(n)) { run(hwnd, i.cmd); }
    }
}

/// What the context menu of the view has besides the lines for one file.
pub(crate) fn menu(a: &App) -> Vec<Item> {
    match a.view { View::Dups => dups::menu(a), View::Grew => grew::menu(a), _ => vec![] }
}

pub(crate) fn run(hwnd: HWND, cmd: Cmd) {
    match cmd {
        Cmd::LeastMenu => choose(hwnd, cmd, dups::sizes(&APP.with_borrow(|a| a.dups.least))),
        Cmd::BaseMenu => choose(hwnd, cmd, APP.with_borrow(grew::bases)),
        Cmd::Base(_) | Cmd::Forget => grew::run(hwnd, cmd),
        _ => dups::run(hwnd, cmd),
    }
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, &client(hwnd), 0) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn button_texts_can_be_read_on_the_accent() {
        assert_eq!((super::on(0x00FF_FFFF), super::on(0), super::on(0x00FF_840A)), (0, 0x00FF_FFFF, 0x00FF_FFFF)); // white, black, the blue of the default style
    }
}

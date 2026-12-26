//! The keyboard: moves the highlight over the map and does what the mouse does.
use crate::{dups, layout::{APP, App, View}, menu, mouse::client, toolbar::{self, Cmd}, trash, ui::{fixed_drives, rescan, up}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::InvalidateRect, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
use winrust_common::shortcuts::{Action, MOD_CONTROL, current_mods, get};

/// The cell next to `from` in the direction (dx, dy): the nearest one on that side, and of those the one most in line.
pub(crate) fn beside(cells: &[(RECT, u32)], from: usize, (dx, dy): (i32, i32)) -> Option<usize> {
    let a = cells.get(from)?.0;
    let gap = |r: &RECT| if dx > 0 { r.left - a.right } else if dx < 0 { a.left - r.right } else if dy > 0 { r.top - a.bottom } else { a.top - r.bottom };
    // how far the cell's own span is from the middle of this one, across the direction of the move
    let off = |r: &RECT| {
        let (lo, hi, at) = if dx != 0 { (r.top, r.bottom, (a.top + a.bottom) / 2) } else { (r.left, r.right, (a.left + a.right) / 2) };
        (lo - at).max(at - hi).max(0)
    };
    // cells that touch may overlap by a pixel of rounding
    (0..cells.len()).filter(|&n| n != from && gap(&cells[n].0) >= -1).min_by_key(|&n| (off(&cells[n].0) + gap(&cells[n].0).max(0), n))
}

impl App {
    /// An arrow key: true when the highlight moved.
    pub(crate) fn step(&mut self, to: (i32, i32)) -> bool {
        let n = match self.hot { Some(n) if n < self.cells.len() => beside(&self.cells, n, to), _ => (!self.cells.is_empty()).then_some(0) };
        if n.is_some() { self.hot = n; }
        n.is_some()
    }
}

/// How many rows of a list a key goes.
fn rows(vk: u32, hwnd: HWND) -> Option<i64> {
    let page = || APP.with_borrow(|a| a.grid(client(hwnd).bottom).2) as i64 - 1;
    Some(match vk as u16 { VK_UP => -1, VK_DOWN => 1, VK_PRIOR => -page(), VK_NEXT => page(), VK_HOME => i64::MIN, VK_END => i64::MAX, _ => return None })
}

/// The key of a view: to it, and from it back to the map.
fn flip(hwnd: HWND, to: View) {
    APP.with_borrow_mut(|a| a.show(if a.tab() == to { View::Map } else { to }));
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

/// False: not one of ours, Windows gets it (Alt+F4, Shift+F10).
pub(crate) unsafe fn down(hwnd: HWND, vk: u32) -> bool {
    let mods = current_mods();
    let is = |a: Action| get(a).matches(mods, vk);
    let view = APP.with_borrow(|a| a.view);
    let arrow = match vk as u16 { VK_LEFT => Some((-1, 0)), VK_RIGHT => Some((1, 0)), VK_UP => Some((0, -1)), VK_DOWN => Some((0, 1)), _ => None };
    // the configurable ones first: somebody may have put one of them on a key used below
    if is(Action::DiskUp) {
        up(hwnd);
    } else if is(Action::DiskRefresh) {
        rescan(hwnd, APP.with_borrow(|a| a.drive));
    } else if is(Action::DiskNextDrive) {
        let (d, all) = (APP.with_borrow(|a| a.drive), fixed_drives());
        if let Some(n) = all.iter().position(|&c| c == d) {
            rescan(hwnd, all[(n + 1) % all.len()]);
        }
    } else if is(Action::DiskDelete) {
        if view == View::Dups { toolbar::run(hwnd, Cmd::Delete); } else { trash::delete(hwnd); }
    } else if vk == VK_ESCAPE as u32 && mods == 0 && APP.with_borrow(dups::stop) {
        // a search or a deletion was running: only that ends
    } else if vk == VK_ESCAPE as u32 && mods == 0 {
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
    } else if vk == VK_RETURN as u32 && (mods == 0 || mods == MOD_CONTROL) {
        menu::activate(hwnd, mods == MOD_CONTROL);
    } else if vk == b'C' as u32 && mods == MOD_CONTROL {
        menu::copy_path(hwnd);
    } else if is(Action::DiskTypes) {
        flip(hwnd, View::Types);
    } else if is(Action::DiskDups) {
        flip(hwnd, View::Dups);
    } else if is(Action::DiskGrew) {
        flip(hwnd, View::Grew);
    } else if view == View::Dups && mods == 0 && matches!(vk as u16, VK_SPACE | VK_LEFT | VK_RIGHT) {
        let h = client(hwnd).bottom;
        APP.with_borrow_mut(|a| if vk == VK_SPACE as u32 { dups::tick(a) } else { dups::fold(a, vk == VK_RIGHT as u32, h) });
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    } else if let Some(by) = rows(vk, hwnd).filter(|_| mods == 0 && view != View::Map) {
        let h = client(hwnd).bottom;
        APP.with_borrow_mut(|a| a.go(by, h));
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    } else if let Some(to) = arrow.filter(|_| mods == 0) {
        if APP.with_borrow_mut(|a| a.step(to)) { unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) }; }
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_to_the_neighbour_in_line() {
        // a big cell on the left; on the right two rows, the lower one split in two
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let cells: Vec<_> = [r(0, 0, 100, 100), r(100, 0, 200, 40), r(100, 40, 150, 100), r(150, 40, 200, 100)].into_iter().zip(1..).collect();
        let go = |from, to| beside(&cells, from, to);
        assert_eq!((go(0, (1, 0)), go(0, (-1, 0)), go(0, (0, 1))), (Some(2), None, None));
        assert_eq!((go(1, (-1, 0)), go(1, (0, 1)), go(1, (0, -1))), (Some(0), Some(2), None));
        assert_eq!((go(2, (1, 0)), go(3, (-1, 0)), go(3, (0, -1))), (Some(3), Some(2), Some(1)));
        assert_eq!(go(9, (1, 0)), None);
        let mut a = App { cells, ..Default::default() };
        assert!(a.step((1, 0)));
        assert_eq!(a.hot, Some(0), "the first key only shows where the highlight is");
        assert!(a.step((1, 0)) && !a.step((0, 1)));
        assert_eq!(a.hot, Some(2));
        assert!(!App::default().step((1, 0)));
    }
}

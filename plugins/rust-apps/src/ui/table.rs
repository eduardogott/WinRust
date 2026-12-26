//! The list view calls `winrust-gui` has no name for: rows with an icon, check boxes, the sort arrow.
use windows_sys::Win32::UI::Controls::*;
use winrust_gui::gui::{self, *};

/// Adds a row at the end; `param` is the caller's number for it.
pub fn add(list: HWND, param: usize, image: i32, cells: &[&str]) {
    let at = send(list, LVM_GETITEMCOUNT, 0, 0) as i32;
    let mut t = w(cells.first().copied().unwrap_or(""));
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.mask, it.iItem, it.pszText, it.lParam, it.iImage) = (LVIF_TEXT | LVIF_PARAM | LVIF_IMAGE, at, t.as_mut_ptr(), param as isize, image);
    send(list, LVM_INSERTITEMW, 0, &it as *const _ as isize);
    for (col, cell) in cells.iter().enumerate().skip(1) {
        set_cell(list, at as usize, col, cell);
    }
}

pub fn set_cell(list: HWND, at: usize, col: usize, text: &str) {
    let mut t = w(text);
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.iSubItem, it.pszText) = (col as i32, t.as_mut_ptr());
    send(list, LVM_SETITEMTEXTW, at, &it as *const _ as isize);
}

pub fn set_image(list: HWND, at: usize, image: i32) {
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.mask, it.iItem, it.iImage) = (LVIF_IMAGE, at as i32, image);
    send(list, LVM_SETITEMW, 0, &it as *const _ as isize);
}

pub fn param(list: HWND, at: usize) -> Option<usize> {
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.mask, it.iItem) = (LVIF_PARAM, at as i32);
    (send(list, LVM_GETITEMW, 0, &mut it as *mut _ as isize) != 0).then_some(it.lParam as usize)
}

/// Where the row with this number is shown.
pub fn find(list: HWND, param: usize) -> Option<usize> {
    let mut f: LVFINDINFOW = unsafe { std::mem::zeroed() };
    (f.flags, f.lParam) = (LVFI_PARAM, param as isize);
    let at = send(list, LVM_FINDITEMW, usize::MAX, &f as *const _ as isize);
    (at >= 0).then_some(at as usize)
}

fn state(list: HWND, at: usize, value: u32, mask: u32) {
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.state, it.stateMask) = (value, mask);
    send(list, LVM_SETITEMSTATE, at, &it as *const _ as isize);
}

pub fn select(list: HWND, at: usize) {
    state(list, at, LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
    send(list, LVM_ENSUREVISIBLE, at, 0);
}

pub fn checkboxes(list: HWND) {
    let style = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_CHECKBOXES | LVS_EX_INFOTIP;
    send(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, style as isize);
}

pub fn set_checked(list: HWND, at: usize, on: bool) {
    state(list, at, (if on { 2 } else { 1 }) << 12, LVIS_STATEIMAGEMASK);
}

pub fn checked(list: HWND, at: usize) -> bool {
    send(list, LVM_GETITEMSTATE, at, LVIS_STATEIMAGEMASK as isize) >> 12 == 2
}

pub fn width(list: HWND, col: usize, px: i32) {
    send(list, LVM_SETCOLUMNWIDTH, col, px.max(0) as isize);
}

/// The arrow in the heading the list is sorted by.
pub fn arrow(list: HWND, cols: usize, col: usize, down: bool) {
    let header = send(list, LVM_GETHEADER, 0, 0) as HWND;
    for i in 0..cols {
        let mut h: HDITEMW = unsafe { std::mem::zeroed() };
        h.mask = HDI_FORMAT;
        gui::send(header, HDM_GETITEMW, i, &mut h as *mut _ as isize);
        h.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
        if i == col {
            h.fmt |= if down { HDF_SORTDOWN } else { HDF_SORTUP };
        }
        gui::send(header, HDM_SETITEMW, i, &h as *const _ as isize);
    }
}

//! The list of the comparison window as a table: the column headers, sorting by a click on one, and the cells.
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use crate::sync::order;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

const LVIS_ONE: u32 = 1; // focused

/// Names the columns and draws the header as the program's other lists have it.
pub(super) unsafe fn setup(view: &View, list: HWND) {
    for (i, title) in texts::columns().into_iter().enumerate() {
        let mut col: LVCOLUMNW = std::mem::zeroed();
        let title = w(title);
        col.mask = LVCF_TEXT;
        col.pszText = title.as_ptr() as _;
        SendMessageW(list, LVM_SETCOLUMNW, i, &col as *const _ as isize);
    }
    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    if !hdr.is_null() {
        let light = winrust_common::style::style().light();
        SetWindowTheme(hdr, w(if light { "ItemsView" } else { "DarkMode_ItemsView" }).as_ptr(), ptr::null());
    }
    // the header tells the list what to draw; `view` lives until the window is destroyed
    SetWindowSubclass(list, Some(sub), 3, view as *const View as usize);
}

unsafe extern "system" fn sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, data: usize) -> LRESULT {
    if m == WM_NOTIFY {
        let nm = &*(lp as *const NMCUSTOMDRAW);
        if nm.hdr.code == NM_CUSTOMDRAW && nm.hdr.hwndFrom == SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND {
            if let Some(view) = (data as *const View).as_ref() {
                let o = view.order.get();
                return ui::header_draw(nm.hdr.hwndFrom, nm, Some((o.col, o.asc)));
            }
        }
    }
    DefSubclassProc(h, m, wp, lp)
}

impl View {
    /// A click on the header of column `col`.
    pub(super) fn sort_by(&self, col: usize) {
        self.order.set(self.order.get().click(col));
        self.reorder();
        unsafe { InvalidateRect(SendMessageW(self.control(LIST), LVM_GETHEADER, 0, 0) as HWND, ptr::null(), 1) };
    }

    /// Makes the rows again for the same items: the selection and the keyboard's row go with them.
    pub(super) fn reorder(&self) {
        let list = self.control(LIST);
        let selected = self.selected();
        let at = unsafe { SendMessageW(list, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize) } as usize;
        let focused = self.shown.borrow().get(at).copied();
        unsafe {
            let mut it: LVITEMW = std::mem::zeroed();
            it.stateMask = LVIS_SELECTED | LVIS_ONE;
            SendMessageW(list, LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize);
        }
        self.show();
        let (rows, focus) = {
            let shown = self.shown.borrow();
            (order::rows_of(&shown, &selected), focused.and_then(|n| shown.iter().position(|&s| s == n)))
        };
        unsafe {
            let mut it: LVITEMW = std::mem::zeroed();
            (it.state, it.stateMask) = (LVIS_SELECTED, LVIS_SELECTED);
            for row in rows { SendMessageW(list, LVM_SETITEMSTATE, row, &it as *const _ as isize); }
            if let Some(row) = focus {
                (it.state, it.stateMask) = (LVIS_ONE, LVIS_ONE);
                SendMessageW(list, LVM_SETITEMSTATE, row, &it as *const _ as isize);
                SendMessageW(list, LVM_ENSUREVISIBLE, row, 0);
            }
        }
    }

    pub(super) fn cell(&self, it: &mut LVITEMW) {
        if it.mask & LVIF_TEXT == 0 || it.cchTextMax < 1 { return; }
        let items = self.items.borrow();
        let Some(i) = self.shown.borrow().get(it.iItem as usize).and_then(|&n| items.get(n)) else { return };
        let of = |m: Option<plan::Meta>| match m {
            Some(m) if m.dir => "📁".to_string(),
            Some(m) => format!("{}  {}", size_text(m.size), date_text(m.time)),
            None => "—".into(),
        };
        let text = match it.iSubItem as usize {
            order::NAME => i.rel.to_string_lossy().into_owned(),
            order::LEFT => of(i.left),
            order::ACTION => texts::act(i.act).into(),
            order::RIGHT => of(i.right),
            _ => texts::state(i.state).into(),
        };
        let wide: Vec<u16> = text.encode_utf16().take(it.cchTextMax as usize - 1).chain([0]).collect();
        unsafe { ptr::copy_nonoverlapping(wide.as_ptr(), it.pszText, wide.len()) };
    }
}

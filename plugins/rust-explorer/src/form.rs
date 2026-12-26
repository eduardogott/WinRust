//! The host of our own small modal dialogs (batch rename, passwords): real child controls in the look of the "New file type"
//! dialog, so Tab, Space, Enter and Esc work and screen readers read them. What stands in one is a `Page`.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::*;
use crate::newfile::dialog::button;
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}, Shell::{DefSubclassProc, SetWindowSubclass}}};

pub(crate) const OK: usize = 1; // what IsDialogMessage sends for Enter
pub(crate) const CANCEL: usize = 2; // and for Esc
const WM_LEAVE: u32 = 0x02A3; // WM_MOUSELEAVE
const EM_SETCUEBANNER: u32 = 0x1501;

/// How a button looks: the main one, one that is switched on, or any other.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look { Plain, Main, On }

pub(crate) struct Form {
    pub(crate) win: HWND,
    done: Cell<Option<usize>>,
    hot: Cell<isize>, // the button under the pointer
    font: isize,
    small: isize,
    brush: HBRUSH, // the edits' background
    back: HBRUSH, // the window's
    pills: RefCell<Vec<RECT>>, // drawn behind the edits
}

pub(crate) trait Page {
    /// Makes the controls in a client area of `w` x `h`; returns the one that gets the focus.
    fn build(&self, f: &Form, w: i32, h: i32) -> HWND;
    /// WM_COMMAND of a control, also `OK` for Enter. `CANCEL` closes the form by itself.
    fn command(&self, f: &Form, id: usize, code: u32);
    fn look(&self, id: usize) -> Look { if id == OK { Look::Main } else { Look::Plain } }
    fn paint(&self, _f: &Form, _dc: HDC) {}
    fn message(&self, _f: &Form, _msg: u32, _wp: WPARAM, _lp: LPARAM) -> Option<LRESULT> { None }
}

struct Host<'a> { form: Form, page: &'a dyn Page }

pub(crate) fn area(x: i32, y: i32, w: i32, h: i32) -> RECT { RECT { left: ui::sc(x), top: ui::sc(y), right: ui::sc(x + w), bottom: ui::sc(y + h) } }

impl Form {
    /// Closes the form; `run` returns `id`.
    pub(crate) fn close(&self, id: usize) { self.done.set(Some(id)); unsafe { PostMessageW(self.win, WM_NULL, 0, 0) }; }

    unsafe fn child(&self, class: &str, text: &str, style: u32, r: RECT, id: usize) -> HWND {
        CreateWindowExW(0, w(class).as_ptr(), w(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, r.left, r.top, r.right - r.left, r.bottom - r.top, self.win, id as _, GetModuleHandleW(ptr::null()), ptr::null())
    }

    pub(crate) fn label(&self, r: RECT, text: &str, id: usize) -> HWND {
        const SS_NOPREFIX: u32 = 0x80;
        const SS_ENDELLIPSIS: u32 = 0x4000;
        unsafe {
            let c = self.child("STATIC", text, SS_NOPREFIX | SS_ENDELLIPSIS, r, id);
            SendMessageW(c, WM_SETFONT, self.small as usize, 0);
            c
        }
    }

    /// An edit box on a pill that fills `r`. Make its label just before it: that is the name a screen reader gives it.
    pub(crate) fn edit(&self, r: RECT, id: usize, text: &str, cue: &str, style: i32) -> HWND {
        self.pills.borrow_mut().push(r);
        let inner = RECT { left: r.left + ui::sc(10), top: r.top + ui::sc(6), right: r.right - ui::sc(10), bottom: r.bottom - ui::sc(5) };
        unsafe {
            let c = self.child("EDIT", text, WS_TABSTOP | (ES_AUTOHSCROLL | style) as u32, inner, id);
            SendMessageW(c, WM_SETFONT, self.font as usize, 0);
            if !cue.is_empty() { SendMessageW(c, EM_SETCUEBANNER, 1, w(cue).as_ptr() as isize); }
            c
        }
    }

    pub(crate) fn button(&self, r: RECT, id: usize, text: &str) -> HWND {
        unsafe {
            let c = self.child("BUTTON", text, WS_TABSTOP | BS_OWNERDRAW as u32, r, id);
            SendMessageW(c, WM_SETFONT, self.font as usize, 0);
            SetWindowSubclass(c, Some(button_sub), 1, 0);
            c
        }
    }

    /// A report list without a header, in our colours; its rows are asked for (LVN_GETDISPINFO).
    pub(crate) fn list(&self, r: RECT, id: usize, columns: &[i32]) -> HWND { self.report(r, id, columns, LVS_NOCOLUMNHEADER | LVS_SINGLESEL) }

    /// The same list with a header and any number of rows selected.
    pub(crate) fn table(&self, r: RECT, id: usize, columns: &[i32]) -> HWND { self.report(r, id, columns, 0) }

    fn report(&self, r: RECT, id: usize, columns: &[i32], style: u32) -> HWND {
        unsafe {
            let c = self.child("SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS | style, r, id);
            let light = winrust_common::style::style().light();
            SetWindowTheme(c, w(if light { "Explorer" } else { "DarkMode_Explorer" }).as_ptr(), ptr::null());
            for (m, color) in [(LVM_SETBKCOLOR, ui::pill()), (LVM_SETTEXTBKCOLOR, ui::pill()), (LVM_SETTEXTCOLOR, ui::pal().text)] { SendMessageW(c, m, 0, color as isize); }
            SendMessageW(c, WM_SETFONT, self.small as usize, 0);
            SendMessageW(c, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
            for (i, &cx) in columns.iter().enumerate() {
                let mut col: LVCOLUMNW = std::mem::zeroed();
                col.mask = LVCF_WIDTH;
                col.cx = cx;
                SendMessageW(c, LVM_INSERTCOLUMNW, i, &col as *const _ as isize);
            }
            c
        }
    }
}

pub(crate) fn text_of(c: HWND) -> String {
    unsafe {
        let mut buf = vec![0u16; GetWindowTextLengthW(c).max(0) as usize + 1];
        let n = GetWindowTextW(c, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

pub(crate) fn set_text(c: HWND, text: &str) { if text_of(c) != text { unsafe { SetWindowTextW(c, w(text).as_ptr()) }; } }

/// Hover for the owner-drawn buttons: the form keeps which one the pointer is on.
unsafe extern "system" fn button_sub(c: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if m == WM_MOUSEMOVE || m == WM_LEAVE {
        let host = GetWindowLongPtrW(GetParent(c), GWLP_USERDATA) as *const Host;
        if let Some(host) = host.as_ref() {
            let now = if m == WM_MOUSEMOVE { c as isize } else { 0 };
            if host.form.hot.replace(now) != now {
                InvalidateRect(c, ptr::null(), 0);
                if now != 0 { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: c, dwHoverTime: 0 }); }
            }
        }
    }
    DefSubclassProc(c, m, wp, lp)
}

unsafe fn draw_button(host: &Host, d: &DRAWITEMSTRUCT) {
    let (dc, r, p) = (d.hDC, d.rcItem, ui::pal());
    ui::fill(dc, r, p.bg, 0);
    let look = host.page.look(d.CtlID as usize);
    let hot = host.form.hot.get() == d.hwndItem as isize || d.itemState & ODS_SELECTED != 0;
    let mut face = r;
    if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 { // a ring round the button the keyboard is on
        ui::fill(dc, r, p.text, ui::sc(16));
        let ring = ui::sc(2);
        ui::fill(dc, RECT { left: r.left + ring / 2, top: r.top + ring / 2, right: r.right - ring / 2, bottom: r.bottom - ring / 2 }, p.bg, ui::sc(16));
        face = RECT { left: r.left + ring, top: r.top + ring, right: r.right - ring, bottom: r.bottom - ring };
    }
    let old = SelectObject(dc, host.form.font as HGDIOBJ);
    SetBkMode(dc, TRANSPARENT as i32);
    let label = text_of(d.hwndItem);
    if d.itemState & ODS_DISABLED != 0 {
        ui::fill(dc, face, winrust_common::style::mix(p.bg, p.text, 0.05), ui::sc(16));
        ui::text(dc, &label, face, winrust_common::style::mix(p.bg, p.dim, 0.6), DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else if look == Look::On {
        ui::fill(dc, face, winrust_common::style::mix(p.bg, p.accent, if hot { 0.40 } else { 0.30 }), ui::sc(16));
        ui::text(dc, &label, face, p.text, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else {
        button(dc, face, &label, look == Look::Main, hot);
    }
    SelectObject(dc, old);
}

unsafe fn paint(host: &Host) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(host.form.win, &mut ps);
    FillRect(dc, &ps.rcPaint, host.form.back);
    for r in host.form.pills.borrow().iter() { ui::fill(dc, *r, ui::pill(), ui::sc(8)); }
    let old = SelectObject(dc, host.form.small as HGDIOBJ);
    SetBkMode(dc, TRANSPARENT as i32);
    host.page.paint(&host.form, dc);
    SelectObject(dc, old);
    EndPaint(host.form.win, &ps);
}

unsafe extern "system" fn form_proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(host) = (GetWindowLongPtrW(hw, GWLP_USERDATA) as *const Host).as_ref() else { return DefWindowProcW(hw, msg, wp, lp) };
    if let Some(r) = host.page.message(&host.form, msg, wp, lp) { return r; }
    match msg {
        WM_PAINT => { paint(host); 0 }
        WM_ERASEBKGND => 1,
        WM_DRAWITEM => { draw_button(host, &*(lp as *const DRAWITEMSTRUCT)); 1 }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            // a read-only or disabled edit asks as a static
            let edit = host.form.pills.borrow().iter().any(|r| { let mut c: RECT = std::mem::zeroed(); GetWindowRect(lp as HWND, &mut c); MapWindowPoints(ptr::null_mut(), hw, &mut c as *mut RECT as *mut POINT, 2); c.left >= r.left && c.right <= r.right && c.top >= r.top && c.bottom <= r.bottom });
            SetTextColor(wp as HDC, if edit { ui::pal().text } else { ui::pal().dim });
            SetBkColor(wp as HDC, if edit { ui::pill() } else { ui::pal().bg });
            if edit { host.form.brush as LRESULT } else { host.form.back as LRESULT }
        }
        WM_COMMAND => {
            let (id, code) = (wp & 0xFFFF, (wp >> 16) as u32);
            if id == CANCEL { host.form.close(CANCEL) } else { host.page.command(&host.form, id, code) }
            0
        }
        WM_CLOSE => { host.form.close(CANCEL); 0 }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}

/// Shows `page` in a `cw` x `ch` (DIP) dialog over `h` and waits for it; returns the id it was closed with (`CANCEL` also
/// when it could not be shown).
pub(crate) fn run(h: HWND, title: &str, cw: i32, ch: i32, page: &dyn Page) -> usize {
    unsafe {
        let inst = GetModuleHandleW(ptr::null());
        let cls = w("RxForm");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(form_proc), hInstance: inst, lpszClassName: cls.as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
        let owner = if desk() || h.is_null() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) };
        let focus = GetFocus();
        let (style, ex) = (WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME);
        let mut work: RECT = std::mem::zeroed();
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTOPRIMARY), &mut mi) != 0 { work = mi.rcWork; } else { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0); }
        let mut r = RECT { left: 0, top: 0, right: ui::sc(cw), bottom: ui::sc(ch) };
        AdjustWindowRectEx(&mut r, style, 0, ex);
        let (ww, wh) = ((r.right - r.left).min(work.right - work.left), (r.bottom - r.top).min(work.bottom - work.top));
        let mut over = work;
        if !owner.is_null() && IsIconic(owner) == 0 { GetWindowRect(owner, &mut over); }
        let x = ((over.left + over.right - ww) / 2).clamp(work.left, (work.right - ww).max(work.left));
        let y = ((over.top + over.bottom - wh) / 2).clamp(work.top, (work.bottom - wh).max(work.top));
        let win = CreateWindowExW(ex, cls.as_ptr(), w(title).as_ptr(), style, x, y, ww, wh, owner, ptr::null_mut(), inst, ptr::null());
        if win.is_null() { return CANCEL; }
        let form = Form {
            win, done: Cell::new(None), hot: Cell::new(0), font: ui::font(14, 400, ui::ui_face()), small: ui::font(13, 400, ui::ui_face()),
            brush: CreateSolidBrush(ui::pill()), back: CreateSolidBrush(ui::pal().bg), pills: RefCell::default(),
        };
        let host = Host { form, page };
        SetWindowLongPtrW(win, GWLP_USERDATA, &host as *const Host as isize);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(win, &mut cr);
        let first = page.build(&host.form, cr.right, cr.bottom);
        ui::dark_title(win);
        if !owner.is_null() { EnableWindow(owner, 0); }
        ShowWindow(win, SW_SHOW);
        SetForegroundWindow(win);
        SetFocus(first);
        let mut msg: MSG = std::mem::zeroed();
        while host.form.done.get().is_none() {
            if !winrust_common::msg::next(&mut msg) { PostQuitMessage(msg.wParam as i32); break; }
            if IsDialogMessageW(win, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if !owner.is_null() { EnableWindow(owner, 1); }
        DestroyWindow(win); // `host` outlives it
        if !owner.is_null() { SetForegroundWindow(owner); SetFocus(focus); }
        for o in [host.form.font as HGDIOBJ, host.form.small as HGDIOBJ, host.form.brush as HGDIOBJ, host.form.back as HGDIOBJ] { DeleteObject(o); }
        host.form.done.get().unwrap_or(CANCEL)
    }
}

//! A modal window with a text, a list and a row of buttons. The caller takes its clicks and worker messages one by one,
//! so that nothing runs inside the window procedure.
use super::{Msg, WM_WORK, table};
use std::{cell::RefCell, collections::VecDeque};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use winrust_gui::{gui::*, theme};

/// The id of the button that closes without doing anything; also Esc and the window's close box.
pub const CLOSE: usize = IDCANCEL as usize;

pub enum Event {
    Click(usize),
    /// The program is ending.
    Quit,
    Work(Msg),
}

thread_local! {
    static EVENTS: RefCell<VecDeque<(isize, Event)>> = const { RefCell::new(VecDeque::new()) };
}

pub struct Sheet {
    pub h: HWND,
    pub list: HWND,
    owner: HWND,
    buttons: Vec<HWND>,
}

fn push(h: HWND, e: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back((h as isize, e)));
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Enter on no button arrives as IDOK: it must not start anything
        WM_COMMAND if lp != 0 && wp >> 16 == BN_CLICKED as usize => push(h, Event::Click(wp & 0xffff)),
        WM_COMMAND if wp & 0xffff == CLOSE => push(h, Event::Click(CLOSE)),
        WM_CLOSE => push(h, Event::Click(CLOSE)),
        WM_WORK => push(h, Event::Work(unsafe { super::taken(lp) })),
        WM_SIZE => layout(h),
        WM_GETMINMAXINFO => {
            let m = unsafe { &mut *(lp as *mut MINMAXINFO) };
            (m.ptMinTrackSize.x, m.ptMinTrackSize.y) = (px(520), px(320));
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

/// Text on top, buttons right-aligned at the bottom, the list between them.
fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (mut at, mut text, mut list) = (cx - px(12), None, None);
    let mut child = unsafe { GetWindow(h, GW_CHILD) };
    let mut buttons = vec![];
    while !child.is_null() {
        match unsafe { GetDlgCtrlID(child) } {
            100 => text = Some(child),
            101 => list = Some(child),
            _ => buttons.push(child),
        }
        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
    for b in buttons.into_iter().rev() {
        let bx = button_width(b);
        at -= bx;
        place(b, at, cy - px(40), bx, px(30));
        at -= px(8);
    }
    if let (Some(t), Some(l)) = (text, list) {
        place(t, px(12), px(10), cx - px(24), px(58));
        place(l, px(12), px(74), cx - px(24), cy - px(122));
    }
    unsafe { InvalidateRect(h, std::ptr::null(), 1) };
}

fn button_width(b: HWND) -> i32 {
    use windows_sys::Win32::UI::Controls::BCM_GETIDEALSIZE;
    let mut s: SIZE = unsafe { std::mem::zeroed() };
    send(b, BCM_GETIDEALSIZE, 0, &mut s as *mut _ as isize);
    (s.cx + px(24)).max(px(96))
}

impl Sheet {
    /// `buttons`: (id, label), left to right; the last one is what Enter presses at first.
    pub fn open(owner: HWND, title: &str, intro: &str, cols: &[(&str, i32)], buttons: &[(usize, &str)]) -> Sheet {
        let h = window("winrust-apps-sheet", title, 900, 520, proc, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0);
        ctl(h, "STATIC", intro, 0x80, 0, 100); // SS_NOPREFIX: names may hold "&"
        let list = list(h, 101, cols);
        let buttons: Vec<HWND> = buttons.iter().enumerate().map(|(i, &(id, label))| {
            let def = if i + 1 == buttons.len() { BS_DEFPUSHBUTTON } else { 0 };
            ctl(h, "BUTTON", label, WS_TABSTOP | def as u32, 0, id)
        }).collect();
        theme::attach(h);
        // owned: it stays above the window it stops
        unsafe { SetWindowLongPtrW(h, GWLP_HWNDPARENT, owner as isize) };
        layout(h);
        unsafe {
            if !owner.is_null() {
                EnableWindow(owner, 0);
            }
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            if let Some(&last) = buttons.last() {
                SetFocus(last);
            }
        }
        Sheet { h, list, owner, buttons }
    }

    pub fn enable(&self, on: bool) {
        for &b in &self.buttons {
            unsafe { EnableWindow(b, on as i32) };
        }
        unsafe { EnableWindow(self.list, on as i32) };
        if on && unsafe { GetFocus() }.is_null() {
            unsafe { SetFocus(self.list) };
        }
    }

    /// Waits for the next click or message.
    pub fn next(&self) -> Event {
        let mine = self.h as isize;
        loop {
            let e = EVENTS.with_borrow_mut(|q| q.iter().position(|e| e.0 == mine).and_then(|i| q.remove(i)));
            if let Some((_, e)) = e {
                return e;
            }
            unsafe {
                let mut m: MSG = std::mem::zeroed();
                if !winrust_common::msg::next(&mut m) {
                    PostQuitMessage(m.wParam as i32); // the outer loop ends too
                    return Event::Quit;
                }
                if IsDialogMessageW(self.h, &m) == 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
    }

    pub fn selected(&self) -> Option<usize> {
        winrust_gui::gui::selected(self.list).and_then(|i| table::param(self.list, i))
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            if !self.owner.is_null() {
                EnableWindow(self.owner, 1);
            }
            DestroyWindow(self.h);
            // a later window may get the same handle
            EVENTS.with_borrow_mut(|q| q.retain(|e| e.0 != self.h as isize));
            if !self.owner.is_null() {
                SetForegroundWindow(self.owner);
            }
        }
    }
}

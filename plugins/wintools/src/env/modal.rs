//! A small modal window: the controls' commands are queued and looked at outside the window procedure.
use crate::{gui::*, theme};
use std::cell::RefCell;

thread_local! {
    static QUEUE: RefCell<Vec<(usize, u32)>> = const { RefCell::new(Vec::new()) };
}

fn queue(id: usize, code: u32) {
    QUEUE.with_borrow_mut(|q| q.push((id, code)));
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    const DM_GETDEFID: u32 = WM_USER;
    match msg {
        WM_COMMAND => queue(wp & 0xffff, (wp >> 16) as u32),
        WM_CLOSE => queue(IDCANCEL as usize, 0),
        WM_NOTIFY => {
            let (id, code) = notification(lp);
            // the list: a double click, and Delete
            if code == NM_DBLCLK {
                queue(id, code);
            }
            if code == LVN_KEYDOWN && unsafe { (*(lp as *const NMLVKEYDOWN)).wVKey } == VK_DELETE {
                queue(id, code);
            }
        }
        // Enter presses the button that has the focus
        DM_GETDEFID => {
            let focus = unsafe { GetFocus() };
            let mut class = [0u16; 16];
            unsafe { GetClassNameW(focus, class.as_mut_ptr(), 16) };
            let is_button = from_w(&class).eq_ignore_ascii_case("button");
            let id = if is_button { unsafe { GetDlgCtrlID(focus) as u32 } } else { IDOK as u32 };
            return (0x534B_0000 | (id & 0xffff)) as LRESULT;
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

/// `build` makes the controls and returns the one to begin with; `on` gets each command until it returns the answer.
pub fn run(owner: HWND, title: &str, width: i32, height: i32, build: impl FnOnce(HWND) -> HWND, mut on: impl FnMut(HWND, usize, u32) -> Option<bool>) -> bool {
    let h = window("wintools-env-dialog", title, width, height, proc, WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME);
    let focus = build(h);
    theme::attach(h);
    QUEUE.with_borrow_mut(Vec::clear);
    unsafe {
        EnableWindow(owner, 0);
        crate::anim::open(h);
        ShowWindow(h, SW_SHOW);
        SetFocus(focus);
        let mut answer = None;
        let mut m: MSG = std::mem::zeroed();
        while answer.is_none() {
            if !winrust_common::msg::next(&mut m) {
                PostQuitMessage(0); // the program is ending: pass it on to the outer loop
                answer = Some(false);
                break;
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            while let Some((id, code)) = QUEUE.with_borrow_mut(|q| (!q.is_empty()).then(|| q.remove(0))) {
                answer = if id == IDCANCEL as usize { Some(false) } else { on(h, id, code) };
                if answer.is_some() {
                    break;
                }
            }
        }
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
        answer.unwrap_or(false)
    }
}

pub fn label(h: HWND, words: &str, x: i32, y: i32, width: i32) {
    place(ctl(h, "STATIC", words, 0x80, 0, 0), px(x), px(y), px(width), px(18)); // SS_NOPREFIX
}

pub fn edit(h: HWND, id: usize, value: &str, x: i32, y: i32, width: i32) -> HWND {
    let e = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, id);
    send(e, EM_SETLIMITTEXT, 40000, 0);
    set_text(e, value);
    place(e, px(x), px(y), px(width), px(24));
    e
}

pub fn check(h: HWND, id: usize, words: &str, on: bool, x: i32, y: i32, width: i32) {
    let c = ctl(h, "BUTTON", words, WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, id);
    send(c, BM_SETCHECK, on as usize, 0);
    place(c, px(x), px(y), px(width), px(22));
}

pub fn checked(h: HWND, id: usize) -> bool {
    send(item(h, id), BM_GETCHECK, 0, 0) == 1
}

pub fn button(h: HWND, id: usize, words: &str, x: i32, y: i32, width: i32) {
    let style = if id == IDOK as usize { BS_DEFPUSHBUTTON as u32 } else { 0 };
    let b = ctl(h, "BUTTON", words, WS_TABSTOP | style, 0, id);
    if id == IDOK as usize {
        set_kind(b, KIND_ACCENT);
    }
    place(b, px(x), px(y), px(width), px(28));
}

pub fn ok_cancel(h: HWND) {
    let (cx, cy) = client(h);
    let (w96, h96) = (cx * 96 / px(96), cy * 96 / px(96));
    button(h, IDOK as usize, "OK", w96 - 232, h96 - 40, 106);
    button(h, IDCANCEL as usize, winrust_common::t!("Отмена", "Cancel", tw: "取消", uk: "Скасувати", es: "Cancelar", pt: "Cancelar", de: "Abbrechen", fr: "Annuler"), w96 - 118, h96 - 40, 106);
}

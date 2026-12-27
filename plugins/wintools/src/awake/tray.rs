//! The icon that stays while the window is closed: the time left, and a small menu.
use crate::{gui::*, theme};
use std::cell::{Cell, OnceCell};
use windows_sys::Win32::UI::Shell::*;
use winrust_common::t;

pub const MESSAGE: u32 = WM_APP + 1;
pub const STOP: usize = 101;
pub const MORE: usize = 102;
pub const OPEN: usize = 103;
pub const EXIT: usize = 104;

thread_local! {
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static NEW_WAY: Cell<bool> = const { Cell::new(false) }; // NOTIFYICON_VERSION_4 messages
    static LABELS: OnceCell<[usize; 4]> = const { OnceCell::new() };
}

fn data(h: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    (d.hWnd, d.uID) = (h, 1);
    d
}

fn copy(to: &mut [u16], s: &str) {
    let n = to.len() - 1;
    to.iter_mut().zip(s.encode_utf16().take(n).chain([0])).for_each(|(d, c)| *d = c);
}

/// Adds the icon or renews its tip.
pub fn show(h: HWND, tip: &str) {
    let mut d = data(h);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    d.uCallbackMessage = MESSAGE;
    d.hIcon = send(h, WM_GETICON, ICON_SMALL as usize, 0) as _;
    copy(&mut d.szTip, tip);
    if SHOWN.get() && unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) } != 0 {
        return;
    }
    SHOWN.set(unsafe { Shell_NotifyIconW(NIM_ADD, &d) } != 0);
    d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    NEW_WAY.set(unsafe { Shell_NotifyIconW(NIM_SETVERSION, &d) } != 0);
}

pub fn hide(h: HWND) {
    if SHOWN.replace(false) {
        unsafe { Shell_NotifyIconW(NIM_DELETE, &data(h)) };
    }
}

pub fn shown() -> bool {
    SHOWN.get()
}

/// Explorer started again and forgot the icon.
pub fn lost() -> bool {
    SHOWN.replace(false)
}

#[derive(PartialEq)]
pub enum Click {
    Open,
    Menu,
    Other,
}

pub fn click(lp: LPARAM) -> Click {
    const SELECT: u32 = WM_USER; // NIN_SELECT, and +1 is NIN_KEYSELECT
    let m = lp as u32 & 0xFFFF;
    match m {
        SELECT | 0x401 => Click::Open,
        WM_CONTEXTMENU => Click::Menu,
        WM_LBUTTONUP if !NEW_WAY.get() => Click::Open,
        WM_RBUTTONUP if !NEW_WAY.get() => Click::Menu,
        _ => Click::Other,
    }
}

/// The command picked, 0 for none. `timed`: +30 min means something.
pub fn menu(h: HWND, timed: bool) -> usize {
    let labels = LABELS.with(|l| {
        *l.get_or_init(|| {
            [
                t!("Остановить", "Stop", tw: "停止", uk: "Зупинити", es: "Detener", pt: "Parar", de: "Beenden des Wachhaltens", fr: "Arrêter"),
                t!("+30 мин", "+30 min", tw: "+30 分鐘", uk: "+30 хв"),
                t!("Открыть", "Open", tw: "開啟", uk: "Відкрити", es: "Abrir", pt: "Abrir", de: "Öffnen", fr: "Ouvrir"),
                t!("Выход", "Exit", tw: "結束", uk: "Вихід", es: "Salir", pt: "Sair", de: "Schließen", fr: "Quitter"),
            ]
            .map(theme::add_menu_label)
        })
    });
    unsafe {
        let m = CreatePopupMenu();
        for (id, label) in [STOP, MORE, OPEN, EXIT].into_iter().zip(labels) {
            if id != MORE || timed {
                AppendMenuW(m, MF_OWNERDRAW, id, label as *const u16);
            }
        }
        theme::menu_bg(m);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(h); // else a click elsewhere does not close it
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, std::ptr::null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(m);
        picked as usize
    }
}

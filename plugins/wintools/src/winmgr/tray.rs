//! The icon in the tray: a small menu, and a note when a shortcut could not do its work.
use crate::{gui::*, theme};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows_sys::Win32::UI::Shell::*;
use winrust_common::t;

pub const MESSAGE: u32 = WM_APP + 1;
pub const PIN: usize = 101;
pub const OPEN: usize = 102;
pub const QUIT: usize = 103;
/// + the number of the layout.
pub const LAYOUT: usize = 200;

thread_local! {
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static NEW_WAY: Cell<bool> = const { Cell::new(false) }; // NOTIFYICON_VERSION_4 messages
    static LABELS: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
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

pub fn show(h: HWND) {
    if SHOWN.get() {
        return;
    }
    let mut d = data(h);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    d.uCallbackMessage = MESSAGE;
    d.hIcon = send(h, WM_GETICON, ICON_SMALL as usize, 0) as _;
    copy(&mut d.szTip, &text(h));
    SHOWN.set(unsafe { Shell_NotifyIconW(NIM_ADD, &d) } != 0);
    d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    NEW_WAY.set(unsafe { Shell_NotifyIconW(NIM_SETVERSION, &d) } != 0);
}

pub fn balloon(h: HWND, words: &str) {
    let mut d = data(h);
    d.uFlags = NIF_INFO;
    d.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
    copy(&mut d.szInfoTitle, &text(h));
    copy(&mut d.szInfo, words);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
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
pub fn lost() {
    SHOWN.set(false);
}

#[derive(PartialEq)]
pub enum Click {
    Open,
    Menu,
    Other,
}

pub fn click(lp: LPARAM) -> Click {
    const SELECT: u32 = WM_USER; // NIN_SELECT, and +1 is NIN_KEYSELECT
    match lp as u32 & 0xFFFF {
        SELECT | 0x401 => Click::Open,
        WM_CONTEXTMENU => Click::Menu,
        WM_LBUTTONUP if !NEW_WAY.get() => Click::Open,
        WM_RBUTTONUP if !NEW_WAY.get() => Click::Menu,
        _ => Click::Other,
    }
}

fn label(s: &str) -> *const u16 {
    LABELS.with_borrow_mut(|l| *l.entry(s.to_string()).or_insert_with(|| theme::add_menu_label(s))) as *const u16
}

/// The command picked, 0 for none. `layouts`: their names.
pub fn menu(h: HWND, layouts: &[String]) -> usize {
    unsafe {
        let m = CreatePopupMenu();
        let item = |id: usize, words: &str| AppendMenuW(m, MF_OWNERDRAW, id, label(words));
        let line = || AppendMenuW(m, MF_OWNERDRAW | MF_SEPARATOR, 0, label(""));
        item(PIN, t!("Активное окно поверх всех: да / нет", "Pin or unpin the active window", pt: "Fixar ou soltar a janela ativa", es: "Fijar o soltar la ventana activa", de: "Aktives Fenster anheften oder lösen", fr: "Épingler ou détacher la fenêtre active", tw: "釘選或取消釘選使用中的視窗", uk: "Активне вікно поверх усіх: так / ні"));
        if !layouts.is_empty() {
            line();
            let restore = t!("Восстановить", "Restore", pt: "Restaurar", es: "Restaurar", de: "Wiederherstellen", fr: "Restaurer", tw: "還原", uk: "Відновити");
            for (i, name) in layouts.iter().enumerate() {
                item(LAYOUT + i, &format!("{restore}: {}", name.replace('&', "&&")));
            }
        }
        line();
        item(OPEN, t!("Открыть", "Open", tw: "開啟", uk: "Відкрити", es: "Abrir", pt: "Abrir", de: "Öffnen", fr: "Ouvrir"));
        item(QUIT, t!("Выход", "Quit", tw: "結束", uk: "Вихід", es: "Salir", pt: "Sair", de: "Beenden", fr: "Quitter"));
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

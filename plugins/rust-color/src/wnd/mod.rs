//! The window: its controls, what they do, and how the state of `app` gets into them.
use crate::{
    app, colour::{FORMATS, Format, Rgb, SHADES, parse, shades}, layout::{self, Layout}, menu, paint, resident, swatches,
};
use std::cell::Cell;
use winrust_common::{shortcuts as sc, t, tf};
use winrust_gui::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::{GetDC, InvalidateRect, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RedrawWindow, ReleaseDC};

mod controls;
mod show;

pub use controls::clear_label;
pub use show::{show_colour, show_history, show_status, show_stay};
use controls::controls;
use show::{arrange, rects};

pub const CLASS: &str = "winrust-color";

const PICK: usize = 100;
const EDIT: usize = 101;
const LESS: usize = 102;
const SLIDER: usize = 103;
const MORE: usize = 104;
const SHADE: usize = 105;
const FORMAT: usize = 106;
pub const LIST: usize = 107;
const CLEAR: usize = 108;
pub const HISTORY: usize = 109;
const STAY: usize = 110;
const KEYS: usize = 111;
const STATUS: usize = 112;
/// Texts beside the controls: type, lightness, format, history.
const LABELS: usize = 120;

const WM_PICK: u32 = WM_APP + 3;
const TBM_GETPOS: u32 = WM_USER; // not in windows-sys

thread_local! {
    /// The window writes into its own controls: their notices are not the user's.
    static OWN: Cell<bool> = const { Cell::new(false) };
    /// The colour before the user began to type: a text that is no colour brings it back.
    static TYPED_OVER: Cell<Rgb> = const { Cell::new(crate::colour::BLACK) };
}

pub fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(app::main_h(), id as i32) }
}

fn own(f: impl FnOnce()) {
    let was = OWN.replace(true);
    f();
    OWN.set(was);
}

pub fn create() -> HWND {
    let h = window(CLASS, winrust_common::install::component_label("rust-color"), layout::START.0, layout::START.1, proc, MAIN, 0);
    app::start(h);
    controls(h);
    theme::attach(h);
    sc::allow_broadcast(h);
    unsafe { ChangeWindowMessageFilterEx(h, app::WM_START, MSGFLT_ALLOW, std::ptr::null_mut()) };
    show_colour();
    swatches::select(item(SHADE), SHADES / 2);
    show_history();
    show_stay();
    show_status();
    arrange(h);
    unsafe { SetFocus(item(PICK)) };
    h
}

pub fn choose_format(f: Format) {
    app::with(|a| a.store.set(crate::store::Settings { format: f, ..a.store.settings }));
    show_colour();
}

pub fn remove(c: Rgb) {
    app::with(|a| a.store.remove(c));
    show_history();
}

pub fn clear_history() {
    let ask = t!("Удалить все цвета из истории?", "Delete all colours from the history?", ja: "履歴の色をすべて削除しますか？", pt: "Excluir todas as cores do histórico?", zh: "要删除历史记录中的所有颜色吗？", cs: "Odstranit z historie všechny barvy?", es: "¿Eliminar todos los colores del historial?", de: "Alle Farben aus dem Verlauf löschen?", fr: "Supprimer toutes les couleurs de l’historique ?", tr: "Geçmişteki tüm renkler silinsin mi?", tw: "要刪除記錄中的所有色彩嗎？", ko: "기록의 모든 색을 삭제할까요?", uk: "Видалити всі кольори з історії?");
    if confirm(app::main_h(), ask) {
        app::with(|a| a.store.clear());
        show_history();
        unsafe { SetFocus(item(PICK)) }; // the button is gone now
    }
}

fn lightness(percent: i32) {
    if let Some(c) = app::with(|a| a.tone.set(percent)) {
        app::set(c);
    }
}

fn typed() {
    let s = text(item(EDIT));
    match parse(&s) {
        Some(c) => {
            app::set(c);
            app::say(String::new(), false);
        }
        None if s.trim().is_empty() => {
            app::set(TYPED_OVER.get());
            app::say(String::new(), false);
        }
        None => {
            app::set(TYPED_OVER.get());
            app::say(t!("Это не цвет. Примеры: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", "Not a colour. Examples: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", ja: "色ではありません。例: #3366CC、rgb(51, 102, 204)、hsl(220, 60%, 50%)、tomato", pt: "Não é uma cor. Exemplos: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", zh: "不是颜色。示例：#3366CC、rgb(51, 102, 204)、hsl(220, 60%, 50%)、tomato", es: "No es un color. Ejemplos: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", de: "Keine Farbe. Beispiele: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", fr: "Ce n’est pas une couleur. Exemples : #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", tr: "Renk değil. Örnekler: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato", tw: "不是色彩。範例：#3366CC、rgb(51, 102, 204)、hsl(220, 60%, 50%)、tomato", uk: "Це не колір. Приклади: #3366CC, rgb(51, 102, 204), hsl(220, 60%, 50%), tomato").into(), true);
        }
    }
}

fn copy_row() {
    if let Some(&f) = selected(item(LIST)).and_then(|i| FORMATS.get(i)) {
        app::copy(f);
    }
}

/// Ctrl+C where nothing else takes it: the row, or the colour in the format of the picker. true = it was that.
pub fn key(m: &MSG) -> bool {
    let down = |k| unsafe { GetKeyState(k as i32) } < 0;
    let main = app::main_h();
    if m.message != WM_KEYDOWN || m.wParam != b'C' as usize || !down(VK_CONTROL) || down(VK_MENU) || down(VK_SHIFT)
        || m.hwnd == item(EDIT) || unsafe { GetAncestor(m.hwnd, GA_ROOT) } != main
    {
        return false;
    }
    if m.hwnd == item(LIST) && selected(m.hwnd).is_some() {
        copy_row();
    } else {
        if let Some(c) = swatches::selected(m.hwnd) {
            app::set(c);
        }
        app::copy(app::format());
    }
    true
}

/// Enter: what it means depends on where it was pressed.
fn enter(h: HWND) {
    let f = unsafe { GetFocus() };
    match unsafe { GetDlgCtrlID(f) } as usize {
        LIST => copy_row(),
        EDIT => {
            if let Some(c) = parse(&text(f)) {
                TYPED_OVER.set(c);
                app::copy(app::format());
            }
        }
        id @ (SHADE | HISTORY) => used(id, f),
        PICK | LESS | MORE | CLEAR | STAY | KEYS if f != h => {
            send(f, BM_CLICK, 0, 0);
        }
        _ => {}
    }
}

/// A click or Enter on a small square.
fn used(id: usize, from: HWND) {
    let Some(c) = swatches::selected(from) else { return };
    app::set(c);
    if id == SHADE {
        swatches::select(from, SHADES / 2); // the row moved: the colour is in the middle again
    }
}

fn looked(from: HWND) {
    match swatches::looked_at(from) {
        Some(c) => set_text(item(STATUS), &paint::describe(c)),
        None => show_status(),
    }
}

fn command(h: HWND, wp: WPARAM, from: HWND) {
    let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
    match (id, code) {
        (PICK, BN_CLICKED) => {
            unsafe { PostMessageW(h, WM_PICK, 0, 0) };
        }
        (EDIT, EN_CHANGE) if !OWN.get() => typed(),
        (EDIT, EN_SETFOCUS) => TYPED_OVER.set(app::with(|a| a.colour).unwrap_or_default()),
        (EDIT, EN_KILLFOCUS) => {
            if parse(&text(from)).is_none() {
                app::say(String::new(), false); // the text goes, and what was said about it
            }
            show_colour();
        }
        (LESS | MORE, BN_CLICKED) => {
            let now = app::with(|a| a.tone.percent()).unwrap_or(50);
            lightness((now + if id == MORE { 1 } else { -1 }).clamp(0, 100));
        }
        (FORMAT, CBN_SELCHANGE) => {
            if let Some(&f) = FORMATS.get(send(from, CB_GETCURSEL, 0, 0) as usize) {
                choose_format(f);
            }
        }
        (SHADE | HISTORY, swatches::USE) if !from.is_null() => used(id, from),
        (HISTORY, swatches::REMOVE) => {
            if let Some(c) = swatches::selected(from) {
                remove(c);
            }
        }
        (SHADE | HISTORY, swatches::LOOK) => looked(from),
        (CLEAR, BN_CLICKED) => clear_history(),
        (STAY, BN_CLICKED) => {
            app::set_stay(!app::with(|a| a.stay).unwrap_or(false));
            show_stay();
        }
        (KEYS, BN_CLICKED) => {
            sc::open_tool(Some(sc::Tool::Color.id()));
        }
        (1, _) => enter(h),
        (2, _) => {
            send(h, WM_CLOSE, 0, 0);
        }
        _ => {}
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if h != app::main_h() {
        return unsafe { DefWindowProcW(h, msg, wp, lp) }; // still being made
    }
    if msg == sc::msg() {
        app::shortcuts_changed();
        return 0;
    }
    match msg {
        WM_SIZE => arrange(h),
        WM_GETMINMAXINFO => unsafe {
            // never more than the screen: at 200 % on a small one the window opens smaller than that
            let m = &mut *(lp as *mut MINMAXINFO);
            m.ptMinTrackSize = POINT { x: px(layout::MIN.0).min(m.ptMaxSize.x), y: px(layout::MIN.1).min(m.ptMaxSize.y) };
        },
        WM_PAINT => draw::paint(h, |dc, r| paint::window(dc, r, &rects(h))),
        WM_COMMAND => command(h, wp, lp as HWND),
        WM_HSCROLL if lp == item(SLIDER) as isize => lightness(send(lp as HWND, TBM_GETPOS, 0, 0) as i32),
        WM_NOTIFY => {
            let (id, code) = notification(lp);
            if (id, code) == (LIST, NM_CLICK) && unsafe { (*(lp as *const NMITEMACTIVATE)).iItem } >= 0 {
                copy_row();
            }
        }
        WM_DRAWITEM => {
            let d = unsafe { &*(lp as *const DRAWITEMSTRUCT) };
            if d.CtlID as usize == STAY {
                paint::switch(d, app::with(|a| a.stay).unwrap_or(false));
            }
            return 1;
        }
        WM_CONTEXTMENU => menu::open(h, wp as HWND, lp),
        WM_LBUTTONDOWN if draw::inside(&rects(h).before, draw::point(lp)) => {
            if let Some(c) = app::with(|a| a.before) {
                app::set(c);
            }
        }
        WM_PICK | WM_HOTKEY => app::pick(),
        app::WM_START => if wp == 1 { app::pick() } else { app::show() },
        app::WM_STORED => {
            if let Some(e) = app::with(|a| a.store.take()).flatten() {
                app::say(e, true);
            }
            show_history();
        }
        WM_CLOSE => {
            unsafe { ShowWindow(h, SW_HIDE) };
            app::leave_if_done();
        }
        WM_ENDSESSION if wp != 0 => app::end(),
        WM_DESTROY => {
            app::end();
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

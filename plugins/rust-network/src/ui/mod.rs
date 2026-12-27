//! The window: a page with programs above and the connections of the chosen one below, and a page with what is blocked.
mod actions;
mod cells;
mod commands;
mod layout;
mod lists;
mod menu;
mod state;
mod usage;

use crate::{
    data::{self, Order},
    single, watch,
};
use layout::layout;
use state::State;
use std::cell::{Cell, RefCell};
use winrust_common::{t, tf};
use winrust_gui::gui::*;

/// Start argument: take the place of the window that restarts itself as administrator.
pub const REPLACE: &str = "--replace";

// Control ids, in Tab order.
const PAGE_CONNS: usize = 1;
const PAGE_BLOCKS: usize = 2;
const FILTER: usize = 3;
const INTERNET: usize = 4;
const CHANGE: usize = 5; // block or unblock what is chosen
const PROGRAMS: usize = 6;
const CONNS: usize = 7;
const BLOCKS: usize = 8;
const WARNING: usize = 9;
const STATUS: usize = 10;
const PAGE_USAGE: usize = 11;
const USAGE: usize = 12;
const CLEAR: usize = 13;
const NOTIFY: usize = 14;
const SPEED: usize = 15; // opens the speed test
const LISTS: [usize; 4] = [PROGRAMS, CONNS, BLOCKS, USAGE];
/// Static control styles (winuser.h).
const SS_NOPREFIX: u32 = 0x80;
const SS_ENDELLIPSIS: u32 = 0x4000;
// Keys that no single control owns.
const K_TAB: usize = 40;
const K_ENTER: usize = 41;
const K_ESC: usize = 42;

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::new());
    static CTL: Cell<[isize; SPEED + 1]> = const { Cell::new([0; SPEED + 1]) };
    /// The page with the blocked programs is open.
    static BLOCKED: Cell<bool> = const { Cell::new(false) };
    static NOTE: RefCell<String> = const { RefCell::new(String::new()) };
    /// Where the keyboard was when the window lost it.
    static FOCUS: Cell<isize> = const { Cell::new(0) };
}

fn ctl_h(id: usize) -> HWND {
    CTL.get()[id] as HWND
}

fn nothing_blocked() -> &'static str {
    t!("Здесь ещё ничего не заблокировано.", "Nothing is blocked here yet.", pt: "Nada está bloqueado aqui ainda.", es: "Aquí aún no hay nada bloqueado.", de: "Hier ist noch nichts blockiert.", fr: "Rien n’est encore bloqué ici.", tw: "這裡尚未封鎖任何程式。", uk: "Тут ще нічого не заблоковано.")
}

/// A line that stands in the status bar until it is cleared with "".
fn note(h: HWND, s: &str) {
    NOTE.set(s.into());
    show(h);
}

fn status() -> String {
    let note = NOTE.with_borrow(String::clone);
    if !note.is_empty() {
        return note;
    }
    STATE.with_borrow(|s| {
        if usage::OPEN.get() {
            return s.usage.detail().unwrap_or_default();
        }
        if BLOCKED.get() {
            let hint = t!("Если программа при обновлении сменит папку, заблокируйте её снова.", "A program that updates itself into a new folder has to be blocked again.", pt: "Um programa que se atualiza para uma nova pasta precisa ser bloqueado de novo.", es: "Un programa que se actualiza en otra carpeta hay que bloquearlo de nuevo.", de: "Ein Programm, das sich in einen neuen Ordner aktualisiert, muss erneut blockiert werden.", fr: "Un programme qui se met à jour dans un nouveau dossier doit être bloqué à nouveau.", tw: "程式若更新到新資料夾，需要重新封鎖。", uk: "Якщо програма під час оновлення змінить папку, заблокуйте її знову.");
            return if s.firewall.blocks.is_empty() { format!("{} {hint}", nothing_blocked()) } else { hint.into() };
        }
        if !s.ready {
            return t!("Загрузка…", "Loading…", pt: "Carregando…", es: "Cargando…", de: "Wird geladen…", fr: "Chargement…", tw: "載入中…", uk: "Завантаження…").into();
        }
        let (programs, conns) = s.count();
        tf!("Программ: {programs}, соединений: {conns}", "Programs: {programs}, connections: {conns}", pt: "Programas: {programs}, conexões: {conns}", es: "Programas: {programs}, conexiones: {conns}", de: "Programme: {programs}, Verbindungen: {conns}", fr: "Programmes : {programs}, connexions : {conns}", tw: "程式：{programs}，連線：{conns}", uk: "Програм: {programs}, з’єднань: {conns}")
    })
}

fn set_text_once(h: HWND, s: &str) {
    if text(h) != s {
        set_text(h, s); // the same text again would flicker every two seconds
    }
}

/// Puts everything on the screen again: after new data, a key in the filter, another sort or choice.
fn show(h: HWND) {
    let needle = text(ctl_h(FILTER));
    let internet = send(ctl_h(INTERNET), BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let rows = STATE.with_borrow_mut(|s| {
        let [a, b, c] = s.arrange(&needle, internet);
        [a, b, c, s.usage.arrange(&needle)]
    });
    for (id, rows) in LISTS.into_iter().zip(rows) {
        lists::fill(id, rows);
    }
    let (blocked, count, health) = STATE.with_borrow(|s| (BLOCKED.get() || s.chosen().is_some_and(|p| s.blocked(p)), s.firewall.blocks.len(), s.firewall.health));
    set_text_once(ctl_h(CHANGE), if blocked { menu::unblock() } else { menu::block() });
    set_text_once(ctl_h(PAGE_BLOCKS), &page_name(count));
    set_text_once(ctl_h(STATUS), &status());
    let warning = if usage::OPEN.get() { usage::explanation() } else { actions::health_text(health).to_string() };
    if text(ctl_h(WARNING)) != warning {
        set_text(ctl_h(WARNING), &warning);
        layout(h);
    }
}

fn page_name(blocked: usize) -> String {
    let name = t!("Заблокированные", "Blocked", pt: "Bloqueados", es: "Bloqueados", de: "Blockiert", fr: "Bloqués", tw: "已封鎖", uk: "Заблоковані");
    if blocked == 0 { name.into() } else { format!("{name} ({blocked})") }
}

/// The accent line under the open page and the switched-on filter.
fn mark(id: usize, on: bool) {
    unsafe {
        SetPropW(ctl_h(id), w("wr-active").as_ptr(), on as usize as HANDLE);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(ctl_h(id), std::ptr::null(), 0);
    }
}

fn open_page(h: HWND, page: usize) {
    BLOCKED.set(page == PAGE_BLOCKS);
    usage::OPEN.set(page == PAGE_USAGE);
    for id in [PAGE_CONNS, PAGE_BLOCKS, PAGE_USAGE] {
        mark(id, id == page);
    }
    // the explanation of this page stands where the warning does: put the right one there before the sizes are made
    set_text(ctl_h(WARNING), "");
    show(h);
    layout(h);
}

fn create(h: HWND) {
    let button = |label: &str, style: i32, id: usize| ctl(h, "BUTTON", label, WS_TABSTOP | style as u32, 0, id);
    let mut c = [0isize; SPEED + 1];
    c[PAGE_CONNS] = button(t!("Соединения", "Connections", pt: "Conexões", es: "Conexiones", de: "Verbindungen", fr: "Connexions", tw: "連線", uk: "З’єднання"), BS_PUSHBUTTON, PAGE_CONNS) as isize;
    c[PAGE_BLOCKS] = button(&page_name(0), BS_PUSHBUTTON, PAGE_BLOCKS) as isize;
    c[PAGE_USAGE] = button(t!("Трафик", "Data use", ja: "データ使用量", pt: "Uso de dados", zh: "流量使用", es: "Uso de datos", de: "Datenverbrauch", fr: "Données utilisées", tw: "資料用量", uk: "Трафік"), BS_PUSHBUTTON, PAGE_USAGE) as isize;
    c[SPEED] = button(&crate::speedtest::label(), BS_PUSHBUTTON, SPEED) as isize;
    c[FILTER] = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, FILTER) as isize;
    c[INTERNET] = button(t!("Только интернет", "Only internet", pt: "Só internet", es: "Solo internet", de: "Nur Internet", fr: "Internet seulement", tw: "僅網際網路", uk: "Лише інтернет"), BS_AUTOCHECKBOX | BS_PUSHLIKE, INTERNET) as isize;
    c[CHANGE] = button(menu::block(), BS_PUSHBUTTON, CHANGE) as isize;
    for id in LISTS {
        c[id] = lists::make(h, id) as isize;
    }
    c[CLEAR] = button(usage::clear_label(), BS_PUSHBUTTON, CLEAR) as isize;
    c[NOTIFY] = button(usage::notify_label(), BS_AUTOCHECKBOX | BS_PUSHLIKE, NOTIFY) as isize;
    for id in [WARNING, STATUS] {
        c[id] = ctl(h, "STATIC", "", SS_NOPREFIX | if id == STATUS { SS_ENDELLIPSIS } else { 0 }, 0, id) as isize;
    }
    CTL.set(c);
    send(ctl_h(FILTER), EM_SETLIMITTEXT, 200, 0);
    send(ctl_h(FILTER), EM_SETCUEBANNER, 1, w(t!("Поиск: программа, адрес, порт, имя", "Search: program, address, port, name", pt: "Pesquisar: programa, endereço, porta, nome", es: "Buscar: programa, dirección, puerto, nombre", de: "Suche: Programm, Adresse, Port, Name", fr: "Rechercher : programme, adresse, port, nom", tw: "搜尋：程式、位址、連接埠、名稱", uk: "Пошук: програма, адреса, порт, ім’я")).as_ptr() as isize);
    LISTS.into_iter().for_each(lists::titles);
    menu::make(h);
    watch::sync();
    usage::show_notify(ctl_h(NOTIFY));
    open_page(h, PAGE_CONNS);
    single::listen(h);
    data::start(h);
}

/// A new look at the tables came in.
fn snapshot(h: HWND) {
    let Some(s) = data::take_snapshot() else { return };
    let (first, speed) = (STATE.with_borrow(|state| !state.ready), s.speed);
    STATE.with_borrow_mut(|state| state.take(s));
    lists::show_speed(speed);
    show(h);
    if first && !BLOCKED.get() {
        lists::choose_first(PROGRAMS);
    }
    usage::apply_wanted(h);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE => {
            data::order(Order::Visible(wp as u32 != SIZE_MINIMIZED));
            if wp as u32 != SIZE_MINIMIZED {
                layout(h);
            }
        }
        WM_GETMINMAXINFO if ctl_h(STATUS) as isize != 0 => {
            unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = layout::least(h) };
        }
        data::WM_SNAPSHOT => snapshot(h),
        data::WM_ICONS => lists::add_icons(),
        actions::WM_DONE => actions::finished(h),
        m if m == single::msg() => single::show(h),
        // Windows gives the keyboard to the window itself when it comes back to the front
        WM_ACTIVATE => {
            if wp & 0xffff == WA_INACTIVE as usize {
                FOCUS.set(unsafe { GetFocus() } as isize);
            } else {
                return unsafe { DefWindowProcW(h, msg, wp, lp) };
            }
        }
        WM_SETFOCUS => {
            let last = FOCUS.get() as HWND;
            let ours = CTL.get().iter().any(|&c| c != 0 && c == last as isize) && unsafe { IsWindowVisible(last) } != 0;
            unsafe { SetFocus(if ours { last } else { ctl_h(commands::main_list()) }) };
        }
        WM_NOTIFY => {
            let (id, _) = notification(lp);
            if LISTS.contains(&id) {
                match unsafe { lists::notify(id, lp) } {
                    Ok(r) => return r,
                    Err(e) => commands::list_event(h, id, e),
                }
            }
        }
        WM_CONTEXTMENU => match CTL.get().iter().position(|&c| c != 0 && c == wp as isize) {
            Some(id @ (PROGRAMS | CONNS | BLOCKS | USAGE)) => menu::open(h, id, lp),
            _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
        },
        WM_COMMAND if lp == 0 => commands::command(h, wp & 0xffff),
        WM_COMMAND => match (wp & 0xffff, (wp >> 16) as u32) {
            (FILTER, EN_CHANGE) => show(h),
            (page @ (PAGE_CONNS | PAGE_BLOCKS | PAGE_USAGE), BN_CLICKED) => open_page(h, page),
            (CLEAR, BN_CLICKED) => usage::clear(h),
            (SPEED, BN_CLICKED) => crate::speedtest::open(h),
            (NOTIFY, BN_CLICKED) => usage::toggle_notify(h, ctl_h(NOTIFY)),
            (INTERNET, BN_CLICKED) => {
                mark(INTERNET, send(ctl_h(INTERNET), BM_GETCHECK, 0, 0) == BST_CHECKED as isize);
                show(h);
            }
            (CHANGE, BN_CLICKED) => commands::change(h, None),
            _ => {}
        },
        WM_COPYDATA => {
            if let Some(path) = unsafe { single::shown(lp) } {
                usage::want(h, path);
            }
            return 1;
        }
        WM_DESTROY => {
            data::stop_speed();
            data::meter::flush(true);
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub use layout::measure;

pub fn run(wanted: Option<&str>) {
    let h = window(single::CLASS, winrust_common::install::component_label("rust-network"), 1040, 680, proc, MAIN, 0);
    if let Some(path) = wanted {
        usage::want(h, path.to_string());
    }
    winrust_gui::gui::run(h, &[(false, VK_F5, menu::REFRESH), (true, b'F' as u16, menu::FIND), (true, b'T' as u16, menu::SPEED), (false, VK_TAB, K_TAB), (false, VK_RETURN, K_ENTER), (false, VK_ESCAPE, K_ESC)]);
}

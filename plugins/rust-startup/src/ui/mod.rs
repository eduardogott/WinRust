//! The window: filter and switches above, the list, the chosen entry with its buttons below.
mod actions;
mod details;
mod layout;
mod list;
mod load;
mod menu;
mod open;
mod paint;
mod received;
mod state;
mod switch;

use crate::{single, watch};
use paint::{paint, tell_hint};
use received::received;
use state::{Group, State};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_common::t;
use winrust_gui::gui::*;

const FILTER: usize = 10;
const GROUP: usize = 11;
const HIDE: usize = 12;
const TELL: usize = 13;
const LIST: usize = 14;
const COMMAND: usize = 15;
// commands that only keys send
const KEY_REFRESH: usize = 40;
const KEY_SEARCH: usize = 41;
const KEY_TAB: usize = 42;
const KEY_ENTER: usize = 43;
const KEY_ESCAPE: usize = 44;

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::new());
    static MAIN_WINDOW: Cell<isize> = const { Cell::new(0) };
    /// The entry to choose once the list is read (`--show`).
    static SHOW: RefCell<Option<String>> = const { RefCell::new(None) };
    static UNREAD: RefCell<String> = const { RefCell::new(String::new()) };
    /// What came of the last action.
    static NOTE: RefCell<String> = const { RefCell::new(String::new()) };
    /// Where the keyboard was when the window lost it.
    static FOCUS: Cell<isize> = const { Cell::new(0) };
}

fn ctl_h(id: usize) -> HWND {
    unsafe { GetDlgItem(MAIN_WINDOW.get() as HWND, id as i32) }
}

/// A button that has nothing to do at all is hidden; one that cannot act right now is grey.
fn wanted(button: HWND) -> bool {
    unsafe { GetWindowLongW(button, GWL_STYLE) as u32 & WS_VISIBLE != 0 }
}

fn repaint() {
    unsafe { InvalidateRect(MAIN_WINDOW.get() as HWND, std::ptr::null(), 0) };
}

/// The list again from what is known, and what hangs on the choice.
fn refill() {
    STATE.with_borrow_mut(State::arrange);
    list::fill();
    chosen_changed();
}

fn chosen_changed() {
    let command = STATE.with_borrow(|s| s.chosen().map_or(String::new(), |r| crate::entry::info::clean_long(&r.entry.command)));
    set_text(ctl_h(COMMAND), &command);
    actions::update();
    layout::layout(MAIN_WINDOW.get() as HWND);
}

/// Everything in sight again, so that the entry `id` can be.
fn show_entry(h: HWND, id: String) {
    set_text(ctl_h(FILTER), "");
    send(ctl_h(GROUP), CB_SETCURSEL, 0, 0);
    STATE.with_borrow_mut(|s| {
        (s.group, s.hide_microsoft) = (Group::All, false);
        s.needle.clear();
    });
    unsafe { InvalidateRect(ctl_h(HIDE), std::ptr::null(), 0) };
    SHOW.set(Some(id));
    load::start(h);
}

/// Keys that a dialog would handle by itself; this window is none.
fn key_command(h: HWND, id: usize) {
    let (focus, combo) = (unsafe { GetFocus() }, ctl_h(GROUP));
    if focus == combo && send(combo, CB_GETDROPPEDSTATE, 0, 0) != 0 {
        send(combo, CB_SHOWDROPDOWN, 0, 0);
        return;
    }
    match id {
        KEY_REFRESH => load::start(h),
        KEY_SEARCH => unsafe {
            SetFocus(ctl_h(FILTER));
            send(ctl_h(FILTER), EM_SETSEL, 0, -1);
        },
        KEY_TAB => unsafe {
            let next = GetNextDlgTabItem(h, focus, (GetKeyState(VK_SHIFT as i32) < 0) as i32);
            SetFocus(next);
        },
        KEY_ENTER if focus == ctl_h(LIST) => actions::command(h, actions::FILE),
        KEY_ENTER if focus == ctl_h(FILTER) => unsafe {
            SetFocus(ctl_h(LIST));
        },
        KEY_ENTER => {
            send(focus, BM_CLICK, 0, 0);
        }
        KEY_ESCAPE => set_text(ctl_h(FILTER), ""),
        _ => {}
    }
}

fn create(h: HWND) {
    MAIN_WINDOW.set(h as isize);
    single::listen(h);
    let filter = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, FILTER);
    let cue = w(t!("Поиск: имя, издатель, команда (Ctrl+F)", "Search: name, publisher, command (Ctrl+F)", ja: "検索: 名前、発行元、コマンド (Ctrl+F)", pt: "Pesquisar: nome, editor, comando (Ctrl+F)", zh: "搜索：名称、发布者、命令 (Ctrl+F)", es: "Buscar: nombre, editor, comando (Ctrl+F)", de: "Suchen: Name, Herausgeber, Befehl (Strg+F)", fr: "Rechercher : nom, éditeur, commande (Ctrl+F)", tr: "Ara: ad, yayımcı, komut (Ctrl+F)", tw: "搜尋：名稱、發行者、命令 (Ctrl+F)", ko: "검색: 이름, 게시자, 명령 (Ctrl+F)", uk: "Пошук: ім’я, видавець, команда (Ctrl+F)"));
    send(filter, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
    let group = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, GROUP);
    for g in Group::ALL {
        send(group, CB_ADDSTRING, 0, w(g.label()).as_ptr() as isize);
    }
    send(group, CB_SETCURSEL, 0, 0);
    switch::make(h, t!("Скрыть Microsoft", "Hide Microsoft entries", ja: "Microsoft の項目を隠す", pt: "Ocultar itens da Microsoft", zh: "隐藏 Microsoft 条目", es: "Ocultar entradas de Microsoft", de: "Microsoft-Einträge ausblenden", fr: "Masquer les entrées Microsoft", tr: "Microsoft girdilerini gizle", tw: "隱藏 Microsoft 項目", ko: "Microsoft 항목 숨기기", uk: "Приховати Microsoft"), HIDE);
    switch::make(h, t!("Сообщать о новых записях", "Tell me about new entries", ja: "新しい項目を通知する", pt: "Avisar sobre novas entradas", zh: "有新条目时通知我", es: "Avisarme de entradas nuevas", de: "Neue Einträge melden", fr: "Signaler les nouvelles entrées", tr: "Yeni girdileri bana bildir", tw: "有新項目時通知我", ko: "새 항목 알림", uk: "Повідомляти про нові записи"), TELL);
    list::make(h);
    list::titles();
    ctl(h, "EDIT", "", WS_TABSTOP | (ES_AUTOHSCROLL | ES_READONLY) as u32, WS_EX_CLIENTEDGE, COMMAND);
    actions::make(h);
    menu::make();
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE => layout::layout(h),
        WM_GETMINMAXINFO if MAIN_WINDOW.get() != 0 => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = layout::least(h) },
        WM_PAINT => paint(h),
        WM_DRAWITEM => {
            let d = unsafe { &*(lp as *const DRAWITEMSTRUCT) };
            match d.CtlID as usize {
                HIDE => switch::paint(d, STATE.with_borrow(|s| s.hide_microsoft), false),
                TELL => switch::paint(d, watch::on(), !watch::on()),
                _ => {}
            }
            return 1;
        }
        WM_NOTIFY => {
            if unsafe { (*(lp as *const NMHDR)).idFrom } == LIST {
                match unsafe { list::notify(lp) } {
                    Ok(r) => return r,
                    Err(list::Event::Chosen(row)) => {
                        STATE.with_borrow_mut(|s| s.chosen = row.and_then(|i| s.row(i)).map(|r| r.id.clone()));
                        chosen_changed();
                    }
                    Err(list::Event::Column(col)) => {
                        if let Some(&col) = state::COLS.get(col) {
                            STATE.with_borrow_mut(|s| s.sort_by(col));
                            list::titles();
                            refill();
                        }
                    }
                    Err(list::Event::Open) => actions::command(h, actions::FILE),
                    Err(list::Event::Key(VK_DELETE)) => actions::command(h, actions::DELETE),
                    Err(list::Event::Key(VK_C)) if unsafe { GetKeyState(VK_CONTROL as i32) } < 0 => actions::command(h, actions::COPY),
                    Err(list::Event::Key(_)) => {}
                }
            }
        }
        WM_CONTEXTMENU if wp as HWND == ctl_h(LIST) => menu::open(h, lp),
        WM_COMMAND => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            match id {
                FILTER if code == EN_CHANGE => {
                    let needle = text(ctl_h(FILTER));
                    STATE.with_borrow_mut(|s| s.needle = needle);
                    refill();
                }
                GROUP if code == CBN_SELCHANGE => {
                    let at = send(ctl_h(GROUP), CB_GETCURSEL, 0, 0).max(0) as usize;
                    STATE.with_borrow_mut(|s| s.group = *Group::ALL.get(at).unwrap_or(&Group::All));
                    refill();
                }
                HIDE if code == BN_CLICKED => {
                    STATE.with_borrow_mut(|s| s.hide_microsoft = !s.hide_microsoft);
                    unsafe { InvalidateRect(ctl_h(HIDE), std::ptr::null(), 0) };
                    refill();
                }
                TELL if code == BN_CLICKED => {
                    if !watch::set(!watch::on()) {
                        actions::fail(h, t!("Не удалось изменить настройку.", "Could not change the setting.", ja: "設定を変更できませんでした。", pt: "Não foi possível alterar a configuração.", zh: "无法更改设置。", es: "No se pudo cambiar el ajuste.", de: "Die Einstellung konnte nicht geändert werden.", fr: "Impossible de modifier le réglage.", tr: "Ayar değiştirilemedi.", tw: "無法變更設定。", ko: "설정을 변경할 수 없습니다.", uk: "Не вдалося змінити налаштування."));
                    }
                    unsafe { InvalidateRect(ctl_h(TELL), std::ptr::null(), 0) };
                    load::start(h); // the value shows up in the list, or leaves it
                }
                KEY_REFRESH..=KEY_ESCAPE => key_command(h, id),
                _ if code == BN_CLICKED => actions::command(h, id),
                _ => {}
            }
        }
        WM_COPYDATA => {
            if let Some(id) = unsafe { single::called(lp) } {
                unsafe {
                    ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
                    SetForegroundWindow(h);
                }
                if let Some(id) = id {
                    show_entry(h, id);
                }
            }
            return 1;
        }
        load::LOADED..=load::DONE => unsafe { received(msg, wp, lp) },
        actions::CHANGED => actions::changed(h, lp),
        WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize => FOCUS.set(unsafe { GetFocus() } as isize),
        WM_SETFOCUS => unsafe {
            let last = FOCUS.get() as HWND;
            SetFocus(if IsChild(h, last) != 0 { last } else { ctl_h(LIST) });
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn run(show: Option<&str>) {
    SHOW.set(show.map(str::to_string));
    let title = winrust_common::install::component_label("rust-startup");
    let h = window(single::CLASS, title, 980, 660, proc, MAIN, 0);
    layout::layout(h);
    watch::sync(); // the switch is on: the watcher runs
    load::start(h);
    unsafe { SetFocus(ctl_h(LIST)) };
    let keys = [
        (false, VK_F5, KEY_REFRESH), (true, b'F' as u16, KEY_SEARCH), (false, VK_TAB, KEY_TAB),
        (false, VK_RETURN, KEY_ENTER), (false, VK_ESCAPE, KEY_ESCAPE),
    ];
    winrust_gui::gui::run(h, &keys);
}

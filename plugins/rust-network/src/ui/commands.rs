//! What a key, a button or a menu command means for what is chosen, and where the keyboard goes.
use super::{BLOCKED, BLOCKS, CHANGE, CLEAR, CONNS, CTL, FILTER, INTERNET, K_ENTER, K_ESC, K_TAB, LISTS, NOTIFY, PAGE_BLOCKS, PAGE_CONNS, PAGE_USAGE, PROGRAMS, REPLACE, SPEED, STATE, USAGE, actions, ctl_h, lists::{self, Event}, menu, show, usage};
use crate::data::{self, Order};
use winrust_common::t;
use winrust_gui::gui::*;

pub fn main_list() -> usize {
    if usage::OPEN.get() { USAGE } else if BLOCKED.get() { BLOCKS } else { PROGRAMS }
}

pub fn focus(id: usize) {
    unsafe { SetFocus(ctl_h(id)) };
    if LISTS.contains(&id) {
        lists::choose_first(id);
    }
}

fn focused() -> usize {
    let f = unsafe { GetFocus() } as isize;
    CTL.get().iter().position(|&c| c != 0 && c == f).unwrap_or(0)
}

/// The exe the commands are about: of the chosen block, or of the chosen program.
fn chosen_path() -> Option<String> {
    STATE.with_borrow(|s| if usage::OPEN.get() { s.usage.chosen_path() } else if BLOCKED.get() { s.chosen_block().map(|b| b.path.clone()) } else { s.chosen().and_then(|p| p.path.clone()) })
}

/// The button and Delete: blocks what is not blocked, and the other way round.
pub fn change(h: HWND, wanted: Option<bool>) {
    let Some(path) = chosen_path() else {
        let chosen = !BLOCKED.get() && !usage::OPEN.get() && STATE.with_borrow(|s| s.chosen().is_some());
        return info(h, if chosen {
            t!("У этой строки нет файла программы: это сама Windows или уже закрытые соединения. Заблокировать её нельзя.", "This row has no program file: it is Windows itself, or connections that are already closed. It cannot be blocked.", pt: "Esta linha não tem arquivo de programa: é o próprio Windows ou conexões já fechadas. Não pode ser bloqueada.", es: "Esta fila no tiene archivo de programa: es el propio Windows o conexiones ya cerradas. No se puede bloquear.", de: "Zu dieser Zeile gibt es keine Programmdatei: Es ist Windows selbst, oder die Verbindungen sind schon geschlossen. Sie lässt sich nicht blockieren.", fr: "Cette ligne n’a pas de fichier de programme : c’est Windows lui-même, ou des connexions déjà fermées. Impossible de la bloquer.", tw: "此列沒有程式檔案：它是 Windows 本身，或是已關閉的連線，無法封鎖。", uk: "У цього рядка немає файлу програми: це сама Windows або вже закриті з’єднання. Заблокувати його не можна.")
        } else {
            t!("Сначала выберите программу в списке.", "Choose a program in the list first.", pt: "Escolha primeiro um programa na lista.", es: "Elija primero un programa de la lista.", de: "Wählen Sie zuerst ein Programm in der Liste.", fr: "Choisissez d’abord un programme dans la liste.", tw: "請先在清單中選擇程式。", uk: "Спочатку виберіть програму у списку.")
        });
    };
    let blocked = BLOCKED.get() || STATE.with_borrow(|s| if usage::OPEN.get() { s.firewall.blocks.iter().any(|b| b.whole() && crate::firewall::rules::same_path(&b.path, &path)) } else { s.chosen().is_some_and(|p| s.blocked(p)) });
    if wanted.is_some_and(|w| w == blocked) {
        return; // "Block" from the menu for what is blocked already
    }
    if blocked { actions::unblock(h, &path) } else { actions::block(h, &path) }
}

fn copy(h: HWND, address: bool) {
    let what = if address {
        STATE.with_borrow(|s| s.chosen_conn().map(|c| c.remote.unwrap_or(c.local).ip().to_string()))
    } else {
        chosen_path()
    };
    actions::copy(h, &what.unwrap_or_default());
}

pub fn command(h: HWND, id: usize) {
    match id {
        menu::REFRESH => data::order(Order::Refresh),
        menu::BLOCK => change(h, Some(true)),
        menu::UNBLOCK => change(h, Some(false)),
        menu::BLOCK_FILE => actions::block_file(h),
        menu::UNBLOCK_ALL => actions::unblock_all(h),
        menu::COPY | menu::LOOK_UP if BLOCKED.get() || usage::OPEN.get() => {} // about a connection, and none is in sight
        menu::COPY => copy(h, true),
        menu::COPY_PATH => copy(h, false),
        menu::FOLDER => {
            if let Some(path) = chosen_path() {
                actions::folder(&path);
            }
        }
        menu::LOOK_UP => actions::look_up(),
        menu::ELEVATE => elevate(h, REPLACE),
        menu::SPEED => crate::speedtest::open(h),
        menu::FIND => {
            focus(FILTER);
            send(ctl_h(FILTER), EM_SETSEL, 0, -1);
        }
        K_TAB => unsafe {
            let next = GetNextDlgTabItem(h, GetFocus(), (GetKeyState(VK_SHIFT as i32) < 0) as i32);
            if let Some(id) = CTL.get().iter().position(|&c| c != 0 && c == next as isize) {
                focus(id);
            }
        },
        K_ENTER => match focused() {
            FILTER => focus(main_list()),
            PROGRAMS => focus(CONNS),
            id @ (PAGE_CONNS | PAGE_BLOCKS | PAGE_USAGE | SPEED | INTERNET | CHANGE | CLEAR | NOTIFY) => drop(send(ctl_h(id), BM_CLICK, 0, 0)),
            _ => {}
        },
        K_ESC if focused() == FILTER => set_text(ctl_h(FILTER), ""),
        _ => {}
    }
}

pub fn list_event(h: HWND, id: usize, e: Event) {
    match e {
        Event::Chosen(row) => {
            STATE.with_borrow_mut(|s| match id {
                PROGRAMS => s.choose_program(row),
                CONNS => s.choose_conn(row),
                USAGE => s.usage.choose(row),
                _ => s.choose_block(row),
            });
            show(h);
        }
        Event::Column(col) => {
            lists::sort(id, col);
            show(h);
        }
        Event::Key(VK_DELETE) => {
            if id != CONNS {
                change(h, None);
            }
        }
        Event::Key(vk) => {
            if vk == b'C' as u16 && unsafe { GetKeyState(VK_CONTROL as i32) } < 0 {
                copy(h, id == CONNS);
            }
        }
        Event::Open => command(h, menu::FOLDER),
    }
}

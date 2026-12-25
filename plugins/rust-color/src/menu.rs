//! The right-click menus of the formats and of the history.
use crate::{app, swatches, wnd};
use std::{cell::RefCell, collections::HashMap, ptr::null};
use winrust_common::t;
use winrust_gui::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;

/// Opens a menu; the chosen id. An id of 0 is a line.
fn popup(h: HWND, p: POINT, items: &[(usize, &'static str)]) -> usize {
    // the theme keeps every label it is given, so each is given once
    thread_local!(static LABELS: RefCell<HashMap<&'static str, usize>> = RefCell::new(HashMap::new()));
    unsafe {
        let m = CreatePopupMenu();
        for &(id, label) in items {
            let data = LABELS.with_borrow_mut(|l| *l.entry(label).or_insert_with(|| theme::add_menu_label(label)));
            AppendMenuW(m, MF_OWNERDRAW | if id == 0 { MF_SEPARATOR } else { 0 }, id, data as *const u16);
        }
        theme::menu_bg(m);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
        DestroyMenu(m);
        cmd.max(0) as usize
    }
}

fn copy_label() -> &'static str {
    t!("Копировать\tCtrl+C", "Copy\tCtrl+C", ja: "コピー\tCtrl+C", pt: "Copiar\tCtrl+C", zh: "复制\tCtrl+C", cs: "Kopírovat\tCtrl+C", es: "Copiar\tCtrl+C", de: "Kopieren\tCtrl+C", fr: "Copier\tCtrl+C", tr: "Kopyala\tCtrl+C", tw: "複製\tCtrl+C", ko: "복사\tCtrl+C", uk: "Копіювати\tCtrl+C")
}

/// WM_CONTEXTMENU: `lp` is the screen point, or -1 from the keyboard.
pub fn open(h: HWND, from: HWND, lp: LPARAM) {
    let (x, y) = draw::point(lp);
    let mouse = (lp as i32 != -1).then_some(POINT { x, y });
    if from == wnd::item(wnd::LIST) {
        formats(h, from, mouse);
    } else if from == wnd::item(wnd::HISTORY) {
        history(h, from, mouse);
    }
}

fn formats(h: HWND, list: HWND, mouse: Option<POINT>) {
    let Some(row) = selected(list) else { return }; // a right click selects the row first
    let p = mouse.unwrap_or_else(|| {
        let mut r = RECT { left: LVIR_BOUNDS as i32, top: 0, right: 0, bottom: 0 };
        send(list, LVM_GETITEMRECT, row, &mut r as *mut _ as isize);
        let mut p = POINT { x: r.left, y: r.bottom };
        unsafe { ClientToScreen(list, &mut p) };
        p
    });
    let Some(&f) = crate::colour::FORMATS.get(row) else { return };
    match popup(h, p, &[
        (1, copy_label()),
        (2, t!("Копировать пипеткой в этом виде", "Copy picked colours like this", ja: "取得した色をこの形式でコピー", pt: "Copiar as cores capturadas assim", zh: "取色时按此格式复制", es: "Copiar así los colores capturados", de: "Aufgenommene Farben so kopieren", fr: "Copier ainsi les couleurs prélevées", tr: "Seçilen renkleri böyle kopyala", tw: "取色時以此格式複製", uk: "Копіювати піпеткою в цьому вигляді")),
    ]) {
        1 => {
            app::copy(f);
        }
        2 => wnd::choose_format(f),
        _ => {}
    }
}

fn history(h: HWND, cells: HWND, mouse: Option<POINT>) {
    if mouse.is_some_and(|p| !swatches::select_at(cells, p)) {
        return;
    }
    let Some(c) = swatches::selected(cells) else { return };
    let p = mouse.unwrap_or_else(|| swatches::menu_point(cells));
    match popup(h, p, &[
        (1, t!("Взять этот цвет", "Use this colour", ja: "この色を使う", pt: "Usar esta cor", zh: "使用此颜色", es: "Usar este color", de: "Diese Farbe verwenden", fr: "Utiliser cette couleur", tr: "Bu rengi kullan", tw: "使用此色彩", uk: "Узяти цей колір")),
        (2, copy_label()),
        (3, t!("Убрать из истории\tDel", "Remove from the history\tDel", ja: "履歴から削除\tDel", pt: "Remover do histórico\tDel", zh: "从历史记录中移除\tDel", es: "Quitar del historial\tDel", de: "Aus dem Verlauf entfernen\tDel", fr: "Retirer de l’historique\tDel", tr: "Geçmişten kaldır\tDel", tw: "從記錄中移除\tDel", uk: "Прибрати з історії\tDel")),
        (0, ""),
        (4, wnd::clear_label()),
    ]) {
        1 => app::set(c),
        2 => {
            app::set(c);
            app::copy(app::format());
        }
        3 => wnd::remove(c),
        4 => wnd::clear_history(),
        _ => {}
    }
}

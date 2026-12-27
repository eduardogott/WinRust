//! What the lists, the slider and the lines of text show.
use super::sys::{self, Win};
use super::ui::{self, item};
use super::{change, keys, layouts, own};
use crate::gui::*;
use std::cell::RefCell;
use winrust_common::{t, tf};

#[derive(Clone, PartialEq)]
struct Row {
    win: Win,
    pinned: bool,
    opacity: u8,
}

thread_local! {
    static ROWS: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    static ICONS: std::cell::Cell<HIMAGELIST> = const { std::cell::Cell::new(0) };
    static NAMES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn say(h: HWND, words: &str) {
    set_text(item(h, ui::STATUS), words);
}

/// For what a shortcut or the tray did: with the window hidden, a note says it.
pub fn tell(h: HWND, words: &str) {
    say(h, words);
    if unsafe { IsWindowVisible(h) } == 0 {
        super::tray::balloon(h, words);
    }
}

fn cell(list: HWND, row: usize, col: i32, words: &str) {
    let mut s = w(words);
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    it.iSubItem = col;
    it.pszText = s.as_mut_ptr();
    send(list, LVM_SETITEMTEXTW, row, &it as *const _ as isize);
}

fn cells(list: HWND, i: usize, r: &Row) {
    cell(list, i, 0, &r.win.title);
    cell(list, i, 1, r.win.program());
    let yes = t!("да", "yes", pt: "sim", es: "sí", de: "ja", fr: "oui", tw: "是", uk: "так");
    cell(list, i, 2, if r.pinned { yes } else { "" });
    cell(list, i, 3, &format!("{} %", r.opacity));
}

fn icons(list: HWND) -> HIMAGELIST {
    let mut il = ICONS.get();
    if il == 0 {
        il = unsafe { ImageList_Create(px(16), px(16), ILC_COLOR32 | ILC_MASK, 8, 8) };
        send(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, il);
        ICONS.set(il);
    }
    il
}

/// The open windows. Only what changed is touched: the selection and the scroll position stay.
pub fn windows(h: HWND) {
    let mut rows: Vec<Row> = sys::list(own()).into_iter().map(|win| Row { pinned: change::is_pinned(win.h), opacity: change::opacity_of(win.hwnd()), win }).collect();
    let before = ROWS.with_borrow(|r| r.clone());
    // Windows lists them front to back: a row would jump away whenever another window is clicked
    rows.sort_by_key(|r| before.iter().position(|b| b.win.h == r.win.h).unwrap_or(usize::MAX));
    if rows == before {
        return;
    }
    let list = item(h, ui::LIST);
    let same = rows.len() == before.len() && rows.iter().zip(&before).all(|(a, b)| a.win.h == b.win.h);
    let chosen = selected(list).and_then(|i| before.get(i)).map(|r| r.win.h);
    ROWS.set(rows.clone());
    if same {
        rows.iter().enumerate().for_each(|(i, r)| cells(list, i, r));
    } else {
        let il = icons(list);
        send(list, WM_SETREDRAW, 0, 0);
        clear(list);
        unsafe { ImageList_Remove(il, -1) };
        for (i, r) in rows.iter().enumerate() {
            let mut it: LVITEMW = unsafe { std::mem::zeroed() };
            it.mask = LVIF_IMAGE;
            it.iItem = i as i32;
            it.iImage = unsafe { ImageList_ReplaceIcon(il, -1, sys::icon(r.win.hwnd())) };
            send(list, LVM_INSERTITEMW, 0, &it as *const _ as isize);
            cells(list, i, r);
        }
        send(list, WM_SETREDRAW, 1, 0);
        if let Some(i) = chosen.and_then(|w| rows.iter().position(|r| r.win.h == w)) {
            select(list, i);
        }
        unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(list, std::ptr::null(), 1) };
    }
    selected_changed(h);
}

pub fn select(list: HWND, i: usize) {
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.state, it.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
    send(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
    send(list, LVM_ENSUREVISIBLE, i, 0);
}

/// The window chosen in the list.
pub fn chosen(h: HWND) -> Option<HWND> {
    let i = selected(item(h, ui::LIST))?;
    ROWS.with_borrow(|r| r.get(i).map(|r| r.win.hwnd()))
}

pub fn selected_changed(h: HWND) {
    let target = chosen(h);
    let percent = target.map_or(super::opacity::FULL, change::opacity_of);
    let slider = item(h, ui::SLIDER);
    send(slider, TBM_SETPOS, 1, percent as isize);
    for id in [ui::SLIDER, ui::PIN] {
        unsafe { EnableWindow(item(h, id), target.is_some() as i32) };
    }
    opacity(h, percent);
}

pub fn opacity(h: HWND, percent: u8) {
    let words = tf!("Непрозрачность: {percent} %", "Opacity: {percent} %", pt: "Opacidade: {percent} %", es: "Opacidad: {percent} %", de: "Deckkraft: {percent} %", fr: "Opacité : {percent} %", tw: "不透明度：{percent} %", uk: "Непрозорість: {percent} %");
    let c = item(h, ui::OPACITY);
    if text(c) != words {
        set_text(c, &words);
    }
}

/// The saved layouts, with the last used one chosen.
pub fn layouts(h: HWND) {
    let list = item(h, ui::LAYOUTS);
    let before = chosen_layout(h);
    clear(list);
    let (file, damaged) = match layouts::load() {
        Ok(f) => f,
        Err(e) => {
            NAMES.set(vec![]);
            return say(h, &format!("{}: {e}", cannot_read()));
        }
    };
    for l in &file.layouts {
        row(list, &[&l.name, &l.windows.len().to_string()]);
    }
    NAMES.set(file.layouts.iter().map(|l| l.name.clone()).collect());
    let want = before.unwrap_or(file.last.clone()).to_lowercase();
    if let Some(i) = file.layouts.iter().position(|l| l.name.to_lowercase() == want) {
        select(list, i);
    }
    if damaged {
        say(h, t!("Часть файла расположений не читается; при сохранении его копия останется рядом (.bak).", "Part of the layouts file cannot be read; a copy (.bak) is kept when it is saved.", pt: "Parte do arquivo de disposições está ilegível; uma cópia (.bak) fica ao salvar.", es: "Parte del archivo de disposiciones no se puede leer; al guardar queda una copia (.bak).", de: "Ein Teil der Datei ist unlesbar; beim Speichern bleibt eine Kopie (.bak).", fr: "Une partie du fichier est illisible ; une copie (.bak) est gardée à l’enregistrement.", tw: "部分配置檔無法讀取；儲存時會保留一份副本（.bak）。", uk: "Частина файлу розташувань не читається; під час збереження поруч лишиться копія (.bak)."));
    }
}

pub fn cannot_read() -> &'static str {
    t!("Не удалось прочитать или записать расположения окон", "The window layouts could not be read or written", pt: "Não foi possível ler ou gravar as disposições", es: "No se pudieron leer ni guardar las disposiciones", de: "Die Fensteranordnungen konnten nicht gelesen oder gespeichert werden", fr: "Impossible de lire ou d’écrire les dispositions", tw: "無法讀取或寫入視窗配置", uk: "Не вдалося прочитати чи записати розташування вікон")
}

pub fn chosen_layout(h: HWND) -> Option<String> {
    let i = selected(item(h, ui::LAYOUTS))?;
    NAMES.with_borrow(|n| n.get(i).cloned())
}

/// The shortcuts as they are set now.
pub fn keys(h: HWND) {
    let [pin, more, less, restore] = keys::ACTIONS.map(|a| winrust_common::shortcuts::get(a).display());
    let words = tf!(
        "Активное окно: поверх всех {pin}; менее прозрачное {more}; прозрачнее {less}. Восстановить расположение: {restore}.",
        "Active window: on top {pin}; less see-through {more}; more see-through {less}. Restore the last layout: {restore}.",
        pt: "Janela ativa: no topo {pin}; menos transparente {more}; mais transparente {less}. Restaurar a disposição: {restore}.",
        es: "Ventana activa: encima {pin}; menos transparente {more}; más transparente {less}. Restaurar la disposición: {restore}.",
        de: "Aktives Fenster: Vordergrund {pin}; deckender {more}; durchsichtiger {less}. Letzte Anordnung: {restore}.",
        fr: "Fenêtre active : premier plan {pin} ; plus opaque {more} ; plus transparente {less}. Dernière disposition : {restore}.",
        tw: "使用中的視窗：最上層 {pin}；較不透明 {more}；較透明 {less}。還原上次的配置：{restore}。",
        uk: "Активне вікно: поверх усіх {pin}; менш прозоре {more}; прозоріше {less}. Відновити розташування: {restore}."
    );
    set_text(item(h, ui::KEYS), &words);
}

//! A PATH-like value as a list of folders: add, edit, remove, reorder. Missing and doubled ones are marked, never removed.
use super::modal::{self, item};
use super::vars::{self, Mark};
use crate::gui::*;
use windows_sys::Win32::{
    Storage::FileSystem::GetDriveTypeW,
    System::Environment::ExpandEnvironmentStringsW,
    UI::Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW, SHGetPathFromIDListW},
};
use winrust_common::t;

const LIST: usize = 1001;
const ADD_FOLDER: usize = 1010;
const ADD: usize = 1011;
const EDIT: usize = 1012;
const REMOVE: usize = 1013;
const UP: usize = 1014;
const DOWN: usize = 1015;

fn expand(s: &str) -> String {
    let mut b = vec![0u16; 32768];
    let n = unsafe { ExpandEnvironmentStringsW(w(s).as_ptr(), b.as_mut_ptr(), b.len() as u32) } as usize;
    if n == 0 || n > b.len() { s.into() } else { from_w(&b) }
}

/// None for what is not looked at: network places may keep the window waiting.
fn exists(path: &str) -> Option<bool> {
    let b = path.as_bytes();
    if b.get(1) != Some(&b':') || !b[0].is_ascii_alphabetic() {
        return None;
    }
    const DRIVE_REMOTE: u32 = 4;
    let root = format!("{}:\\", b[0] as char);
    (unsafe { GetDriveTypeW(w(&root).as_ptr()) } != DRIVE_REMOTE).then(|| std::path::Path::new(path).is_dir())
}

fn browse(owner: HWND) -> Option<String> {
    let title = w(t!("Папка для списка", "Folder to add", tw: "要加入的資料夾", uk: "Папка для списку", es: "Carpeta que añadir", pt: "Pasta a adicionar", de: "Hinzuzufügender Ordner", fr: "Dossier à ajouter"));
    let mut name = [0u16; 32768];
    let mut info: BROWSEINFOW = unsafe { std::mem::zeroed() };
    (info.hwndOwner, info.lpszTitle, info.ulFlags) = (owner, title.as_ptr(), BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE);
    unsafe {
        let chosen = SHBrowseForFolderW(&info);
        if chosen.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(chosen, name.as_mut_ptr());
        windows_sys::Win32::System::Com::CoTaskMemFree(chosen.cast());
        (ok != 0).then(|| from_w(&name))
    }
}

fn mark_text(m: Mark) -> &'static str {
    match m {
        Mark::Fine => "",
        Mark::Missing => t!("нет такой папки", "folder not found", tw: "找不到資料夾", uk: "немає такої папки", es: "carpeta no encontrada", pt: "pasta não encontrada", de: "Ordner fehlt", fr: "dossier introuvable"),
        Mark::Duplicate => t!("повтор", "duplicate", tw: "重複", uk: "повтор", es: "repetida", pt: "repetida", de: "doppelt", fr: "en double"),
        Mark::Empty => t!("пусто", "empty", tw: "空白", uk: "порожньо", es: "vacía", pt: "vazia", de: "leer", fr: "vide"),
    }
}

fn fill(h: HWND, parts: &[String], at: usize) {
    let list = item(h, LIST);
    send(list, WM_SETREDRAW, 0, 0);
    clear(list);
    for (p, m) in parts.iter().zip(vars::marks(parts, expand, exists)) {
        row(list, &[p, mark_text(m)]);
    }
    if !parts.is_empty() {
        let at = at.min(parts.len() - 1);
        let mut s: LVITEMW = unsafe { std::mem::zeroed() };
        (s.state, s.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
        send(list, LVM_SETITEMSTATE, at, &s as *const _ as isize);
        send(list, LVM_ENSUREVISIBLE, at, 0);
    }
    send(list, WM_SETREDRAW, 1, 0);
}

fn build(h: HWND, parts: &[String]) -> HWND {
    let folder = t!("Папка", "Folder", tw: "資料夾", uk: "Папка", es: "Carpeta", pt: "Pasta", de: "Ordner", fr: "Dossier");
    let note = t!("Замечание", "Note", tw: "備註", uk: "Примітка", es: "Nota", pt: "Nota", de: "Hinweis", fr: "Remarque");
    let l = list(h, LIST, &[(folder, 440), (note, 130)]);
    place(l, px(12), px(12), px(600), px(400));
    let buttons = [
        (ADD_FOLDER, t!("Добавить папку…", "Add folder…", tw: "加入資料夾…", uk: "Додати папку…", es: "Añadir carpeta…", pt: "Adicionar pasta…", de: "Ordner hinzufügen…", fr: "Ajouter un dossier…")),
        (ADD, t!("Добавить текст…", "Add text…", tw: "加入文字…", uk: "Додати текст…", es: "Añadir texto…", pt: "Adicionar texto…", de: "Text hinzufügen…", fr: "Ajouter du texte…")),
        (EDIT, t!("Изменить…", "Edit…", tw: "編輯…", uk: "Змінити…", es: "Editar…", pt: "Editar…", de: "Bearbeiten…", fr: "Modifier…")),
        (REMOVE, t!("Убрать", "Remove", tw: "移除", uk: "Прибрати", es: "Quitar", pt: "Remover", de: "Entfernen", fr: "Retirer")),
        (UP, t!("Выше", "Move up", tw: "上移", uk: "Вище", es: "Subir", pt: "Subir", de: "Nach oben", fr: "Monter")),
        (DOWN, t!("Ниже", "Move down", tw: "下移", uk: "Нижче", es: "Bajar", pt: "Descer", de: "Nach unten", fr: "Descendre")),
    ];
    for (i, (id, words)) in buttons.iter().enumerate() {
        modal::button(h, *id, words, 624, 12 + 34 * i as i32, 160);
    }
    modal::ok_cancel(h);
    fill(h, parts, 0);
    l
}

/// The new value; None = cancelled. An untouched list gives the value back as it was.
pub fn edit(owner: HWND, name: &str, value: &str) -> Option<String> {
    let mut parts = vars::split(value);
    // "a;b;" keeps its closing ';'
    let closed = parts.len() > 1 && parts.last().is_some_and(String::is_empty);
    if closed || value.is_empty() {
        parts.pop();
    }
    let ask = |h: HWND, start: &str| prompt(h, name, start).filter(|p| !p.contains(['\r', '\n', '\0']));
    let first = parts.clone();
    let ok = modal::run(owner, name, 810, 500, |h| build(h, &first), |h, id, code| {
        let list = item(h, LIST);
        let at = selected(list);
        let id = match (id, code) {
            (LIST, NM_DBLCLK) => EDIT,
            (LIST, LVN_KEYDOWN) => REMOVE,
            // Enter on the list edits the entry
            (i, _) if i == IDOK as usize && unsafe { GetFocus() } == list => EDIT,
            (i, _) => i,
        };
        match (id, at) {
            (i, _) if i == IDOK as usize => return Some(true),
            (ADD_FOLDER | ADD, _) => {
                let new = if id == ADD { ask(h, "") } else { browse(h) };
                if let Some(p) = new.filter(|p| !p.is_empty()) {
                    let p = if p.contains(';') { format!("\"{p}\"") } else { p };
                    parts.push(p);
                    fill(h, &parts, parts.len() - 1);
                }
            }
            (EDIT, Some(i)) if i < parts.len() => {
                if let Some(p) = ask(h, &parts[i]) {
                    parts[i] = p;
                    fill(h, &parts, i);
                }
            }
            (REMOVE, Some(i)) if i < parts.len() => {
                parts.remove(i);
                fill(h, &parts, i);
            }
            (UP, Some(i)) if i > 0 && i < parts.len() => {
                parts.swap(i, i - 1);
                fill(h, &parts, i - 1);
            }
            (DOWN, Some(i)) if i + 1 < parts.len() => {
                parts.swap(i, i + 1);
                fill(h, &parts, i + 1);
            }
            _ => {}
        }
        None
    });
    ok.then(|| {
        if closed {
            parts.push(String::new());
        }
        vars::join(&parts)
    })
}

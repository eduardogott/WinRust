//! What can be done with the highlighted file or folder: by click, key and context menu.
use crate::{dups, layout::{APP, App, OTHER, View}, mouse::client, toolbar, trash, ui::up, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{ClientToScreen, InvalidateRect, ScreenToClient},
    System::{DataExchange::*, LibraryLoader::{GetProcAddress, LoadLibraryW}, Memory::*},
    UI::WindowsAndMessaging::*,
};
use winrust_common::{launch, mft::{ROOT, path_of}, shortcuts::{Action, get}, t};

fn target_path() -> Option<String> {
    APP.with_borrow(|a| Some(path_of(&a.tree.as_ref()?.recs, a.target()?, a.drive).0))
}

/// A click or Enter: goes into a folder (of the growth list: on the map) or a file type, shows a file in its folder. With Ctrl a folder is shown in its folder too.
pub(crate) fn activate(hwnd: HWND, ctrl: bool) {
    if APP.with_borrow(|a| a.view == View::Dups) {
        if let Some(p) = dups::activate(hwnd) { winrust_common::reveal(&p); }
        unsafe { InvalidateRect(hwnd, null(), 0) };
        return;
    }
    let act = APP.with_borrow_mut(|a| {
        if a.view == View::Types {
            a.show(View::Files);
            return None;
        }
        if a.view == View::Grew {
            let id = a.grew.rows.get(a.row)?.id?; // what is gone is nowhere to go to
            if ctrl && id != ROOT { return Some(path_of(&a.tree.as_ref()?.recs, id, a.drive).0); }
            a.show(View::Map);
            a.history.push((a.cur, a.offset));
            a.navigate(id, 0);
            return None;
        }
        if let (View::Files, Some(id)) = (a.view, a.target()) { return Some(path_of(&a.tree.as_ref()?.recs, id, a.drive).0); }
        let id = a.cells.get(a.hot?)?.1;
        if id != OTHER {
            let t = a.tree.as_ref()?;
            if ctrl || !t.recs[&id].dir { return Some(path_of(&t.recs, id, a.drive).0); }
        }
        a.enter(id);
        None
    });
    if let Some(p) = act { winrust_common::reveal(&p); }
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

/// Opens the file with its own program, a folder in the file manager: through Explorer, so with the desktop user's normal
/// rights and not with the administrator's ones this program has.
fn open(path: &str) {
    match winrust_common::file_manager().filter(|_| std::path::Path::new(path).is_dir()) {
        Some(rx) => launch::executable_args(&rx, &[path]),
        None => launch::executable_args(std::path::Path::new(&launch::system_program("explorer.exe")), &[path]),
    };
}

pub(crate) fn copy_path(hwnd: HWND) {
    let Some(text) = target_path().map(|p| wide(&p)) else { return };
    unsafe {
        if OpenClipboard(hwnd) == 0 { return; }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let p = if g.is_null() { null_mut() } else { GlobalLock(g) };
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), p.cast(), text.len());
            GlobalUnlock(g);
            if SetClipboardData(13, g).is_null() { GlobalFree(g); } // CF_UNICODETEXT; the clipboard owns the memory from here
        }
        CloseClipboard();
    }
}

/// Dark or light context menus, as the style is (uxtheme's unnamed exports 135 and 136). Missing = stays light.
pub(crate) fn theme() {
    unsafe {
        let m = LoadLibraryW(wide("uxtheme.dll").as_ptr());
        if m.is_null() { return; }
        if let Some(f) = GetProcAddress(m, 135usize as *const u8) { std::mem::transmute::<_, extern "system" fn(i32) -> i32>(f)(if winrust_common::style::style().light() { 3 } else { 2 }); }
        if let Some(f) = GetProcAddress(m, 136usize as *const u8) { std::mem::transmute::<_, extern "system" fn()>(f)(); }
    }
}

/// The highlighted cell when the menu key asked for the menu (`lp` is -1), else the point clicked. In screen pixels.
fn place(a: &App, hwnd: HWND, lp: LPARAM) -> POINT {
    let mut p = POINT { x: (lp & 0xFFFF) as i16 as i32, y: (lp >> 16) as i16 as i32 };
    if lp == -1 {
        let (first, row, _) = a.grid(client(hwnd).bottom);
        p = match a.hot.and_then(|n| a.cells.get(n)) {
            Some((r, _)) => POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 },
            None => POINT { x: row * 2, y: first + row * a.row.saturating_sub(a.top) as i32 + row / 2 },
        };
        unsafe { ClientToScreen(hwnd, &mut p) };
    }
    p
}

/// WM_CONTEXTMENU: the menu of the file or folder there and of the view. Anywhere else a right click goes up, as it always did.
pub(crate) fn context(hwnd: HWND, lp: LPARAM) {
    let (at, on, was, more) = APP.with_borrow_mut(|a| {
        let at = place(a, hwnd, lp);
        if lp != -1 {
            let mut p = at;
            unsafe { ScreenToClient(hwnd, &mut p) };
            if a.view == View::Map { a.hot = a.hit((p.y as LPARAM) << 16 | (p.x as LPARAM & 0xFFFF)); }
            else if let Some(n) = a.row_at(p.y, client(hwnd).bottom) { a.row = n; }
            else { return (at, None, a.target(), toolbar::menu(a)); }
        }
        (at, a.target(), a.target(), toolbar::menu(a))
    });
    let view = APP.with_borrow(|a| a.view);
    if on.is_none() && more.is_empty() {
        if lp != -1 { up(hwnd); }
        return;
    }
    unsafe {
        InvalidateRect(hwnd, null(), 0);
        let m = CreatePopupMenu();
        let add = |id: usize, text: &str, key: &str| {
            let s = if key.is_empty() { text.to_string() } else { format!("{text}\t{key}") };
            AppendMenuW(m, MF_STRING, id, wide(&s).as_ptr());
        };
        let key = |a: Action| { let s = get(a); if s.is_none() { String::new() } else { s.display() } };
        if on.is_some() {
            add(1, t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", uk: "Відкрити"), "");
            add(2, t!("Показать в папке", "Show in folder", ja: "フォルダーに表示", pt: "Mostrar na pasta", zh: "在文件夹中显示", es: "Mostrar en la carpeta", de: "Im Ordner anzeigen", fr: "Afficher dans le dossier", tr: "Klasörde göster", tw: "在資料夾中顯示", uk: "Показати в папці"), "Ctrl+Enter");
            add(3, t!("Копировать путь", "Copy path", ja: "パスをコピー", pt: "Copiar caminho", zh: "复制路径", es: "Copiar ruta", de: "Pfad kopieren", fr: "Copier le chemin", tr: "Yolu kopyala", tw: "複製路徑", uk: "Копіювати шлях"), "Ctrl+C");
            if view != View::Dups { // there the ticked ones go, and one copy always stays
                AppendMenuW(m, MF_SEPARATOR, 0, null());
                add(4, t!("Удалить в корзину…", "Delete to the Recycle Bin…", ja: "ごみ箱に移動…", pt: "Excluir para a Lixeira…", zh: "删除到回收站…", es: "Enviar a la Papelera de reciclaje…", de: "In den Papierkorb verschieben…", fr: "Envoyer à la Corbeille…", tr: "Geri Dönüşüm Kutusu'na gönder…", tw: "移至資源回收筒…", uk: "Видалити до кошика…"), &key(Action::DiskDelete));
            }
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        }
        if !more.is_empty() {
            toolbar::append(m, toolbar::FIRST, &more);
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        }
        add(5, t!("На уровень вверх", "Up one level", ja: "上の階層へ", pt: "Subir um nível", zh: "返回上级", es: "Subir un nivel", de: "Eine Ebene nach oben", fr: "Remonter d’un niveau", tr: "Bir düzey yukarı", tw: "移至上一層", uk: "На рівень угору"), &key(Action::DiskUp));
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, null());
        DestroyMenu(m);
        // a rescan can finish while the menu is open: the choice was about what stood there before
        if picked != 5 && picked != 0 && APP.with_borrow(|a| (a.target(), a.view)) != (was, view) { return; }
        if let Some(i) = (picked as usize).checked_sub(toolbar::FIRST).and_then(|n| more.get(n)) { return toolbar::run(hwnd, i.cmd); }
        match picked {
            1 => if let Some(p) = target_path() { open(&p) },
            2 => activate(hwnd, true),
            3 => copy_path(hwnd),
            4 => trash::delete(hwnd),
            5 => up(hwnd),
            _ => {}
        }
    }
}

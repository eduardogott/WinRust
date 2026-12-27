//! The window's controls: two tabs, a virtual list on each (a hosts file may have a hundred thousand lines), buttons.
use super::{App, Tab, with};
use crate::gui::*;
use winrust_common::{t, tf};

pub const TAB_VARS: usize = 100;
pub const TAB_HOSTS: usize = 101;
pub const LIST_VARS: usize = 102;
pub const LIST_HOSTS: usize = 103;
pub const FILTER: usize = 104;
pub const STATUS: usize = 105;
pub const ADD: usize = 200;
pub const ADD_SYSTEM: usize = 201;
pub const EDIT: usize = 202;
pub const DELETE: usize = 203;
pub const TOGGLE: usize = 204;
pub const RESTORE: usize = 205;
pub const RELOAD: usize = 206;
pub const SAVE: usize = 207;
const BUTTONS: [usize; 8] = [ADD, ADD_SYSTEM, EDIT, DELETE, TOGGLE, RESTORE, RELOAD, SAVE];

pub fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

fn virtual_list(h: HWND, id: usize, style: u32, cols: &[(&str, i32)]) {
    let l = ctl(h, "SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS | style, WS_EX_CLIENTEDGE, id);
    send(l, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
    for (i, (name, width)) in cols.iter().enumerate() {
        let mut t = w(name);
        let mut c: LVCOLUMNW = unsafe { std::mem::zeroed() };
        (c.mask, c.cx, c.pszText) = (LVCF_TEXT | LVCF_WIDTH, px(*width), t.as_mut_ptr());
        send(l, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
    }
}

pub fn create(h: HWND) {
    let tab = |id, words: &str| set_kind(ctl(h, "BUTTON", words, WS_TABSTOP, 0, id), KIND_TAB);
    tab(TAB_VARS, t!("Переменные", "Variables", tw: "環境變數", uk: "Змінні", es: "Variables", pt: "Variáveis", de: "Variablen", fr: "Variables"));
    tab(TAB_HOSTS, "hosts");
    let filter = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, FILTER);
    send(filter, EM_SETCUEBANNER, 1, w(t!("Поиск (Ctrl+F)", "Filter (Ctrl+F)", tw: "篩選 (Ctrl+F)", uk: "Пошук (Ctrl+F)", es: "Filtrar (Ctrl+F)", pt: "Filtrar (Ctrl+F)", de: "Filtern (Strg+F)", fr: "Filtrer (Ctrl+F)")).as_ptr() as isize);
    let name = t!("Имя", "Name", tw: "名稱", uk: "Назва", es: "Nombre", pt: "Nome", de: "Name", fr: "Nom");
    let value = t!("Значение", "Value", tw: "值", uk: "Значення", es: "Valor", pt: "Valor", de: "Wert", fr: "Valeur");
    let scope = t!("Для кого", "Scope", tw: "範圍", uk: "Для кого", es: "Ámbito", pt: "Escopo", de: "Bereich", fr: "Portée");
    virtual_list(h, LIST_VARS, LVS_SINGLESEL, &[(scope, 110), (name, 200), (value, 500)]);
    let on = t!("Вкл.", "On", tw: "啟用", uk: "Увімк.", es: "Activa", pt: "Ativa", de: "An", fr: "Active");
    let address = t!("Адрес", "Address", tw: "位址", uk: "Адреса", es: "Dirección", pt: "Endereço", de: "Adresse", fr: "Adresse");
    let names = t!("Имена", "Names", tw: "名稱", uk: "Імена", es: "Nombres", pt: "Nomes", de: "Namen", fr: "Noms");
    let comment = t!("Комментарий", "Comment", tw: "註解", uk: "Коментар", es: "Comentario", pt: "Comentário", de: "Kommentar", fr: "Commentaire");
    virtual_list(h, LIST_HOSTS, 0, &[(on, 60), (address, 170), (names, 320), (comment, 240)]);
    ctl(h, "STATIC", "", 0x80 | 0x4000, 0, STATUS); // SS_NOPREFIX | SS_ENDELLIPSIS
    for id in BUTTONS {
        let words = match id {
            ADD => "",
            ADD_SYSTEM => t!("Новая системная…", "New system…", tw: "新增系統…", uk: "Нова системна…", es: "Nueva del sistema…", pt: "Nova do sistema…", de: "Neue System…", fr: "Nouvelle système…"),
            EDIT => t!("Изменить…", "Edit…", tw: "編輯…", uk: "Змінити…", es: "Editar…", pt: "Editar…", de: "Bearbeiten…", fr: "Modifier…"),
            DELETE => t!("Удалить", "Delete", tw: "刪除", uk: "Видалити", es: "Eliminar", pt: "Excluir", de: "Löschen", fr: "Supprimer"),
            TOGGLE => t!("Вкл./выкл.", "On / off", tw: "開 / 關", uk: "Увімк./вимк.", es: "Activar / no", pt: "Ligar / desligar", de: "Ein / Aus", fr: "Activer / non"),
            RESTORE => t!("Восстановить…", "Restore…", tw: "還原…", uk: "Відновити…", es: "Restaurar…", pt: "Restaurar…", de: "Wiederherstellen…", fr: "Restaurer…"),
            RELOAD => t!("Перечитать", "Reload", tw: "重新載入", uk: "Перечитати", es: "Recargar", pt: "Recarregar", de: "Neu laden", fr: "Recharger"),
            _ => t!("Сохранить", "Save", tw: "儲存", uk: "Зберегти", es: "Guardar", pt: "Salvar", de: "Speichern", fr: "Enregistrer"),
        };
        let b = ctl(h, "BUTTON", words, WS_TABSTOP, 0, id);
        if id == SAVE {
            set_kind(b, KIND_ACCENT);
        }
    }
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let tab = with(|a| a.tab).unwrap_or(Tab::Vars);
    place(item(h, TAB_VARS), px(8), px(6), px(150), px(30));
    place(item(h, TAB_HOSTS), px(158), px(6), px(110), px(30));
    place(item(h, FILTER), (cx - px(268)).max(px(276)), px(9), px(260), px(24));
    let low = cy - px(40);
    for id in [LIST_VARS, LIST_HOSTS] {
        place(item(h, id), px(8), px(42), cx - px(16), cy - px(42 + 68));
        let shown = (id == LIST_VARS) == (tab == Tab::Vars);
        unsafe { ShowWindow(item(h, id), if shown { SW_SHOW } else { SW_HIDE }) };
    }
    place(item(h, STATUS), px(10), cy - px(62), cx - px(20), px(18));
    set_text(item(h, ADD), if tab == Tab::Vars {
        t!("Новая своя…", "New user…", tw: "新增使用者…", uk: "Нова своя…", es: "Nueva de usuario…", pt: "Nova de usuário…", de: "Neue Benutzer…", fr: "Nouvelle utilisateur…")
    } else {
        t!("Добавить…", "Add…", tw: "新增…", uk: "Додати…", es: "Añadir…", pt: "Adicionar…", de: "Hinzufügen…", fr: "Ajouter…")
    });
    let mut x = px(8);
    let mut put = |id: usize, width: i32, shown: bool| {
        unsafe { ShowWindow(item(h, id), if shown { SW_SHOW } else { SW_HIDE }) };
        if shown {
            place(item(h, id), x, low, px(width), px(30));
            x += px(width + 6);
        }
    };
    put(ADD, 132, true);
    put(ADD_SYSTEM, 146, tab == Tab::Vars);
    put(EDIT, 100, true);
    put(DELETE, 90, true);
    put(TOGGLE, 120, tab == Tab::Hosts);
    let mut right = cx - px(8);
    for (id, width) in [(SAVE, 104), (RELOAD, 104), (RESTORE, 130)] {
        right -= px(width);
        place(item(h, id), right, low, px(width), px(30));
        right -= px(6);
    }
    for (id, active) in [(TAB_VARS, tab == Tab::Vars), (TAB_HOSTS, tab == Tab::Hosts)] {
        let b = item(h, id);
        unsafe {
            if active { SetPropW(b, w("wr-active").as_ptr(), 1 as HANDLE); } else { RemovePropW(b, w("wr-active").as_ptr()); }
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(b, std::ptr::null(), 1);
        }
    }
}

impl App {
    /// The rows of both lists as the filter leaves them.
    pub(super) fn find_rows(&mut self) {
        let needle = self.filter.to_lowercase();
        let hit = |parts: &[&str]| needle.is_empty() || parts.iter().any(|p| p.to_lowercase().contains(&needle));
        self.rows.clear();
        for system in [false, true] {
            let set = if system { &self.system.now } else { &self.user.now };
            self.rows.extend(set.iter().enumerate().filter(|(_, v)| hit(&[&v.name, &v.shown()])).map(|(i, _)| (system, i)));
        }
        self.lines = (0..self.hosts.lines.len()).filter(|&i| self.hosts.entry_at(i).is_some_and(|e| hit(&[&e.address, &e.names.join(" "), &e.comment]))).collect();
    }

    fn cell(&self, list: usize, row: usize, col: i32) -> String {
        if list == LIST_VARS {
            let Some(&(system, i)) = self.rows.get(row) else { return String::new() };
            let Some(v) = (if system { &self.system.now } else { &self.user.now }).get(i) else { return String::new() };
            return match col {
                0 if system => t!("Система", "System", tw: "系統", uk: "Система", es: "Sistema", pt: "Sistema", de: "System", fr: "Système").into(),
                0 => t!("Свои", "User", tw: "使用者", uk: "Свої", es: "Usuario", pt: "Usuário", de: "Benutzer", fr: "Utilisateur").into(),
                1 => v.name.clone(),
                _ => v.shown(),
            };
        }
        let Some(&line) = self.lines.get(row) else { return String::new() };
        let Some(e) = self.hosts.entry_at(line) else { return String::new() };
        match col {
            0 => if e.on { t!("Да", "Yes", tw: "是", uk: "Так", es: "Sí", pt: "Sim", de: "Ja", fr: "Oui").into() } else { "—".into() },
            1 => e.address,
            2 => e.names.join(" "),
            _ if self.hosts.lines[line].locked => tf!("[блок «Отключить лишнее», только чтение] {}", "[block of 'Turn off the junk', read only] {}", tw: "[「關閉多餘功能」的區塊，唯讀] {}", uk: "[блок «Вимкнути зайве», лише читання] {}", es: "[bloque de «Quitar lo que sobra», solo lectura] {}", pt: "[bloco de 'Desativar o lixo', somente leitura] {}", de: "[Block von „Unnötiges abschalten“, nur lesen] {}", fr: "[bloc de « Désactiver le superflu », lecture seule] {}", e.comment),
            _ => e.comment,
        }
    }
}

/// LVN_GETDISPINFOW: the list asks for what it shows.
pub fn give(list: usize, lp: LPARAM) {
    let d = unsafe { &mut *(lp as *mut NMLVDISPINFOW) };
    if d.item.mask & LVIF_TEXT == 0 || d.item.pszText.is_null() || d.item.cchTextMax < 1 {
        return;
    }
    let words = with(|a| a.cell(list, d.item.iItem.max(0) as usize, d.item.iSubItem)).unwrap_or_default();
    let room = unsafe { std::slice::from_raw_parts_mut(d.item.pszText, d.item.cchTextMax as usize) };
    let n = room.len() - 1;
    room.iter_mut().zip(words.encode_utf16().take(n).chain([0])).for_each(|(to, c)| *to = c);
    room[n] = 0;
}

/// Picked rows of a list, first to last.
pub fn picked(list: HWND) -> Vec<usize> {
    let mut rows = vec![];
    let mut at = -1isize;
    loop {
        at = send(list, LVM_GETNEXTITEM, at as usize, LVNI_SELECTED as isize);
        if at < 0 {
            return rows;
        }
        rows.push(at as usize);
    }
}

pub fn unselect(list: HWND) {
    let mut s: LVITEMW = unsafe { std::mem::zeroed() };
    s.stateMask = LVIS_SELECTED;
    send(list, LVM_SETITEMSTATE, usize::MAX, &s as *const _ as isize);
}

pub fn select(list: HWND, row: usize) {
    unselect(list);
    let mut s: LVITEMW = unsafe { std::mem::zeroed() };
    s.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
    s.state = LVIS_SELECTED | LVIS_FOCUSED;
    send(list, LVM_SETITEMSTATE, row, &s as *const _ as isize);
    send(list, LVM_ENSUREVISIBLE, row, 0);
}

/// The lists, the status line and the window's title after anything changed.
pub fn refresh(h: HWND) {
    let Some((vars, hosts, status, dirty)) = with(|a| {
        a.find_rows();
        (a.rows.len(), a.lines.len(), a.status(), a.dirty())
    }) else { return };
    for (id, n) in [(LIST_VARS, vars), (LIST_HOSTS, hosts)] {
        let l = item(h, id);
        send(l, LVM_SETITEMCOUNT, n, LVSICF_NOSCROLL as isize);
        unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(l, std::ptr::null(), 0) };
    }
    set_text(item(h, STATUS), &status);
    set_text(h, &format!("{}{}", if dirty { "* " } else { "" }, super::title()));
}

//! The "Action" menu, and the right-click menus made of its commands.
use super::{CONNS, PROGRAMS, STATE, USAGE, ctl_h};
use std::ptr::null;
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use winrust_common::t;
use winrust_gui::gui::*;

pub const REFRESH: usize = 20;
pub const BLOCK: usize = 21;
pub const UNBLOCK: usize = 22;
pub const BLOCK_FILE: usize = 23;
pub const UNBLOCK_ALL: usize = 24;
pub const COPY: usize = 25;
pub const COPY_PATH: usize = 26;
pub const FOLDER: usize = 27;
pub const LOOK_UP: usize = 28;
pub const FIND: usize = 29;
pub const ELEVATE: usize = 30;
pub const SPEED: usize = 31;

pub fn block() -> &'static str {
    t!("Заблокировать…", "Block…", pt: "Bloquear…", es: "Bloquear…", de: "Blockieren…", fr: "Bloquer…", tw: "封鎖…", uk: "Заблокувати…")
}

pub fn unblock() -> &'static str {
    t!("Разблокировать", "Unblock", pt: "Desbloquear", es: "Desbloquear", de: "Freigeben", fr: "Débloquer", tw: "解除封鎖", uk: "Розблокувати")
}

pub fn make(h: HWND) {
    let mut items = vec![
        (REFRESH, t!("Обновить\tF5", "Refresh\tF5", pt: "Atualizar\tF5", es: "Actualizar\tF5", de: "Aktualisieren\tF5", fr: "Actualiser\tF5", tw: "重新整理\tF5", uk: "Оновити\tF5")),
        (FIND, t!("Найти\tCtrl+F", "Find\tCtrl+F", pt: "Localizar\tCtrl+F", es: "Buscar\tCtrl+F", de: "Suchen\tStrg+F", fr: "Rechercher\tCtrl+F", tw: "尋找\tCtrl+F", uk: "Знайти\tCtrl+F")),
        (SPEED, t!("Проверка скорости…\tCtrl+T", "Speed test…\tCtrl+T", pt: "Teste de velocidade…\tCtrl+T", es: "Prueba de velocidad…\tCtrl+T", de: "Geschwindigkeitstest…\tStrg+T", fr: "Test de débit…\tCtrl+T", tw: "網路速度測試…\tCtrl+T", uk: "Перевірка швидкості…\tCtrl+T")),
        (0, ""),
        (BLOCK, block()),
        (UNBLOCK, unblock()),
        (BLOCK_FILE, t!("Заблокировать другую программу…", "Block another program…", pt: "Bloquear outro programa…", es: "Bloquear otro programa…", de: "Anderes Programm blockieren…", fr: "Bloquer un autre programme…", tw: "封鎖其他程式…", uk: "Заблокувати іншу програму…")),
        (UNBLOCK_ALL, t!("Разблокировать все…", "Unblock all…", pt: "Desbloquear todos…", es: "Desbloquear todos…", de: "Alle freigeben…", fr: "Tout débloquer…", tw: "全部解除封鎖…", uk: "Розблокувати всі…")),
        (0, ""),
        (COPY, t!("Копировать адрес", "Copy address", pt: "Copiar endereço", es: "Copiar dirección", de: "Adresse kopieren", fr: "Copier l’adresse", tw: "複製位址", uk: "Копіювати адресу")),
        (LOOK_UP, t!("Узнать имя адреса (запрос в сеть)", "Look up name (asks the network)", pt: "Procurar o nome (consulta a rede)", es: "Buscar el nombre (consulta la red)", de: "Namen nachschlagen (fragt das Netzwerk)", fr: "Chercher le nom (interroge le réseau)", tw: "查詢名稱（會使用網路）", uk: "Дізнатися ім’я адреси (запит у мережу)")),
        (FOLDER, t!("Показать файл в папке", "Show file in folder", pt: "Mostrar arquivo na pasta", es: "Mostrar archivo en la carpeta", de: "Datei im Ordner anzeigen", fr: "Afficher le fichier dans son dossier", tw: "在資料夾中顯示檔案", uk: "Показати файл у папці")),
        (COPY_PATH, t!("Копировать путь", "Copy path", pt: "Copiar caminho", es: "Copiar ruta", de: "Pfad kopieren", fr: "Copier le chemin", tw: "複製路徑", uk: "Копіювати шлях")),
    ];
    if !winrust_common::proc::elevated() {
        items.push((0, ""));
        items.push((ELEVATE, t!("Перезапустить от администратора (видна скорость)", "Restart as administrator (shows the speed)", pt: "Reiniciar como administrador (mostra a velocidade)", es: "Reiniciar como administrador (muestra la velocidad)", de: "Als Administrator neu starten (zeigt die Geschwindigkeit)", fr: "Redémarrer en administrateur (affiche le débit)", tw: "以系統管理員身分重新啟動（顯示速度）", uk: "Перезапустити від адміністратора (видно швидкість)")));
    }
    menu(h, &[(t!("Действие", "Action", pt: "Ação", es: "Acción", de: "Aktion", fr: "Action", tw: "動作", uk: "Дія"), &items)]);
}

/// The commands for the chosen row of a list; None: nothing is chosen.
fn commands(id: usize) -> Option<Vec<usize>> {
    STATE.with_borrow(|s| {
        let file = |p: &crate::data::model::Program| match (&p.path, s.blocked(p)) {
            (None, _) => vec![],
            (_, true) => vec![UNBLOCK],
            _ => vec![BLOCK],
        };
        let with = |mut a: Vec<usize>, b: &[usize]| {
            if !a.is_empty() && !b.is_empty() {
                a.push(0);
            }
            a.extend(b);
            a
        };
        Some(match id {
            PROGRAMS => s.chosen().map(|p| with(file(p), if p.path.is_some() { &[FOLDER, COPY_PATH] } else { &[] }))?,
            CONNS => {
                let own: &[usize] = if s.chosen_conn()?.remote.is_some() { &[COPY, LOOK_UP] } else { &[COPY] };
                with(own.to_vec(), &file(s.chosen()?))
            }
            USAGE => s.usage.chosen_path().map(|path| {
                let blocked = s.firewall.blocks.iter().any(|b| b.whole() && crate::firewall::rules::same_path(&b.path, &path));
                vec![if blocked { UNBLOCK } else { BLOCK }, 0, FOLDER, COPY_PATH]
            })?,
            _ => s.chosen_block().map(|b| if b.gone { vec![UNBLOCK, 0, COPY_PATH] } else { vec![UNBLOCK, 0, FOLDER, COPY_PATH] })?,
        })
    })
}

/// WM_CONTEXTMENU of a list. `lp`: the screen point, or -1 from the keyboard (the chosen row then).
pub fn open(h: HWND, id: usize, lp: LPARAM) {
    let list = ctl_h(id);
    let Some(ids) = commands(id).filter(|c| !c.is_empty()) else { return };
    let Some(row) = selected(list) else { return };
    let (x, y) = winrust_gui::draw::point(lp);
    let mut pt = POINT { x, y };
    if lp as i32 == -1 {
        send(list, LVM_ENSUREVISIBLE, row, 0);
        let mut r: RECT = unsafe { std::mem::zeroed() };
        r.left = LVIR_LABEL as i32;
        send(list, LVM_GETITEMRECT, row, &mut r as *mut _ as isize);
        pt = POINT { x: r.left, y: r.bottom };
        unsafe { ClientToScreen(list, &mut pt) };
    }
    unsafe {
        let m = CreatePopupMenu();
        for id in ids {
            if id == 0 {
                AppendMenuW(m, MF_OWNERDRAW | MF_SEPARATOR, 0, usize::MAX as *const u16); // no such label: theme draws a line
                continue;
            }
            // the label the Action menu already has for this command
            let mut it: MENUITEMINFOW = std::mem::zeroed();
            it.cbSize = size_of::<MENUITEMINFOW>() as u32;
            it.fMask = MIIM_DATA;
            GetMenuItemInfoW(GetMenu(h), id as u32, 0, &mut it);
            AppendMenuW(m, MF_OWNERDRAW, id, it.dwItemData as *const u16);
        }
        winrust_gui::theme::menu_bg(m);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(m);
        if cmd != 0 {
            send(h, WM_COMMAND, cmd as usize, 0);
        }
    }
}

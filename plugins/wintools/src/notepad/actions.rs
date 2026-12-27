use super::find;
use super::multi;
use super::print::print;
use super::session::{enabled as session_enabled, on_session_sync, persist_session, schedule_save, toggle_restore_session};
use super::state::*;
use super::one_window::{WM_SHOW_ME, open_request};
use super::tabs::{close_all, close_tab, new_tab, open, save, switch};
use crate::{gui::*, richedit::*};
use std::path::PathBuf;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Controls::Dialogs::*,
        Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
    },
};
use winrust_common::{t, tf};

fn go_to_line() {
    let e = edit();
    let big = super::big::is(e);
    let lines = if big { super::big::lines(e) } else { super::look::count(e) as u64 };
    let title = tf!("Перейти к строке (1–{lines})", "Go to line (1–{lines})", tw: "跳至行 (1–{lines})", uk: "Перейти до рядка (1–{lines})", es: "Ir a la línea (1–{lines})", ja: "行へ移動 (1–{lines})", pt: "Ir para a linha (1–{lines})", zh: "转到行 (1–{lines})", de: "Gehe zu Zeile (1–{lines})", fr: "Atteindre la ligne (1–{lines})", tr: "Satıra git (1–{lines})", ko: "줄 이동 (1–{lines})");
    // a file that is still being read may have more lines than are known
    let most = if big { u64::MAX } else { lines };
    let Some(line) = prompt(main_h(), &title, "").and_then(|s| super::lines::wanted(&s, most)) else { return };
    if big {
        super::big::go_to(e, line - 1);
    } else {
        super::look::go_to(e, line as usize - 1);
    }
    unsafe { SetFocus(e) };
}

pub(super) fn choose_font() {
    let mut lf: LOGFONTW = FACE.with_borrow(|f| *f).unwrap_or_else(|| {
        let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
        unsafe { GetObjectW(crate::gui::font("Consolas", 11), size_of::<LOGFONTW>() as i32, (&mut lf as *mut LOGFONTW).cast()) };
        lf
    });
    let mut c: CHOOSEFONTW = unsafe { std::mem::zeroed() };
    c.lStructSize = size_of::<CHOOSEFONTW>() as u32;
    c.hwndOwner = main_h();
    c.lpLogFont = &mut lf;
    c.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT;
    if unsafe { ChooseFontW(&mut c) } != 0 {
        FACE.set(Some(lf));
        for d in DOCS.with_borrow(Clone::clone) {
            apply_font(d.edit as HWND);
        }
    }
}

pub(super) fn zoom(step: i32) {
    ZOOM.set(if step == 0 { 100 } else { (ZOOM.get() as i32 + step).clamp(20, 500) as u32 });
    for d in DOCS.with_borrow(Clone::clone) {
        if d.big {
            super::big::restyle(d.edit as HWND);
        } else {
            send(d.edit as HWND, EM_SETZOOM, ZOOM.get() as usize, 100);
        }
    }
    layout();
}

fn sync_restore_menu() {
    super::view::sync_menu();
    let flag = if session_enabled() { MF_CHECKED } else { MF_UNCHECKED };
    unsafe { CheckMenuItem(BAR.get() as HMENU, 19, MF_BYCOMMAND | flag) };
}

pub(super) fn command(id: usize) {
    let big = doc().big;
    match id {
        3 | 4 | 9 | 13 if big => read_only(),
        8 if find::owns_focus() => find::select_all_in_field(),
        8 if big => super::big::select_all(edit()),
        11 | 12 | 25..=28 if big => {}
        1 => new_tab(),
        2 => {
            if let Some(p) = open_file(main_h(), "*.txt|*.txt|*.*|*.*|") {
                open(p);
            }
        }
        3 => {
            save(false);
        }
        4 => {
            save(true);
        }
        5 => close_all(),
        6 => find::open(false),
        7 => find::next(unsafe { GetKeyState(VK_SHIFT.into()) } < 0),
        8 => {
            send(edit(), EM_SETSEL, 0, -1);
        }
        9 => print(),
        10 => close_tab(),
        11 => {
            send(edit(), EM_UNDO, 0, 0);
        }
        12 => {
            send(edit(), EM_REDO, 0, 0);
        }
        13 => find::open(true),
        14 => choose_font(),
        15 => zoom(10),
        16 => zoom(-10),
        17 => zoom(0),
        18 => {
            let n = DOCS.with_borrow(Vec::len);
            switch((CUR.get() + 1) % n);
        }
        19 => {
            toggle_restore_session();
            sync_restore_menu();
        }
        20..=22 => super::view::toggle(id),
        23 => go_to_line(),
        24 => find::next(true),
        25 => multi::add_next(edit()),
        26 => multi::select_all_matches(edit()),
        27 | 28 => multi::add_vertical(edit(), id == 27),
        _ => {}
    }
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            set_kind(ctl(h, "BUTTON", "+", BS_PUSHBUTTON as u32, 0, 90), KIND_FLAT_STRIP);
            unsafe { SetPropW(h, w("wr-strip").as_ptr(), 1 as HANDLE) };
            menu(h, &[
                (t!("Файл", "File", tw: "檔案", uk: "Файл", es: "Archivo"), &[(1, t!("Новая вкладка\tCtrl+N", "New tab\tCtrl+N", tw: "新增索引標籤\tCtrl+N", uk: "Нова вкладка\tCtrl+N", es: "Nueva pestaña\tCtrl+N")), (2, t!("Открыть…\tCtrl+O", "Open…\tCtrl+O", tw: "開啟…\tCtrl+O", uk: "Відкрити…\tCtrl+O", es: "Abrir…\tCtrl+O")), (3, t!("Сохранить\tCtrl+S", "Save\tCtrl+S", tw: "儲存\tCtrl+S", uk: "Зберегти\tCtrl+S", es: "Guardar\tCtrl+S")), (4, t!("Сохранить как…", "Save as…", tw: "另存新檔…", uk: "Зберегти як…", es: "Guardar como…")), (9, t!("Печать…\tCtrl+P", "Print…\tCtrl+P", tw: "列印…\tCtrl+P", uk: "Друк…\tCtrl+P", es: "Imprimir…\tCtrl+P")), (0, ""), (10, t!("Закрыть вкладку\tCtrl+W", "Close tab\tCtrl+W", tw: "關閉索引標籤\tCtrl+W", uk: "Закрити вкладку\tCtrl+W", es: "Cerrar pestaña\tCtrl+W")), (5, t!("Выход", "Exit", tw: "結束", uk: "Вихід", es: "Salir"))]),
                (t!("Правка", "Edit", tw: "編輯", uk: "Редагування", es: "Editar"), &[(11, t!("Отменить\tCtrl+Z", "Undo\tCtrl+Z", tw: "復原\tCtrl+Z", uk: "Скасувати\tCtrl+Z", es: "Deshacer\tCtrl+Z")), (12, t!("Повторить\tCtrl+Y", "Redo\tCtrl+Y", tw: "重做\tCtrl+Y", uk: "Повторити\tCtrl+Y", es: "Rehacer\tCtrl+Y")), (0, ""), (6, t!("Найти…\tCtrl+F", "Find…\tCtrl+F", tw: "尋找…\tCtrl+F", uk: "Знайти…\tCtrl+F", es: "Buscar…\tCtrl+F")), (7, t!("Найти далее\tF3", "Find next\tF3", tw: "找下一個\tF3", uk: "Знайти далі\tF3", es: "Buscar siguiente\tF3")), (24, t!("Найти ранее\tShift+F3", "Find previous\tShift+F3", tw: "找上一個\tShift+F3", uk: "Знайти попереднє\tShift+F3", es: "Buscar anterior\tShift+F3", ja: "前を検索\tShift+F3", pt: "Localizar anterior\tShift+F3", zh: "查找上一个\tShift+F3", de: "Vorheriges suchen\tUmschalt+F3", fr: "Occurrence précédente\tMaj+F3", tr: "Öncekini bul\tShift+F3", ko: "이전 찾기\tShift+F3")), (13, t!("Заменить…\tCtrl+H", "Replace…\tCtrl+H", tw: "取代…\tCtrl+H", uk: "Замінити…\tCtrl+H", es: "Reemplazar…\tCtrl+H")), (8, t!("Выделить всё\tCtrl+A", "Select all\tCtrl+A", tw: "全選\tCtrl+A", uk: "Виділити все\tCtrl+A", es: "Seleccionar todo\tCtrl+A")), (23, t!("Перейти к строке…\tCtrl+G", "Go to line…\tCtrl+G", tw: "跳至行…\tCtrl+G", uk: "Перейти до рядка…\tCtrl+G", es: "Ir a la línea…\tCtrl+G", ja: "行へ移動…\tCtrl+G", pt: "Ir para a linha…\tCtrl+G", zh: "转到行…\tCtrl+G", de: "Gehe zu Zeile…\tCtrl+G", fr: "Atteindre la ligne…\tCtrl+G", tr: "Satıra git…\tCtrl+G", ko: "줄 이동…\tCtrl+G")), (0, ""), (25, t!("Добавить следующее вхождение\tCtrl+D", "Add next occurrence\tCtrl+D", tw: "加入下一個相符項目\tCtrl+D", uk: "Додати наступне входження\tCtrl+D", es: "Añadir siguiente coincidencia\tCtrl+D", ja: "次の一致を追加\tCtrl+D", pt: "Adicionar próxima ocorrência\tCtrl+D", zh: "添加下一个匹配项\tCtrl+D", de: "Nächstes Vorkommen hinzufügen\tStrg+D", fr: "Ajouter l'occurrence suivante\tCtrl+D", tr: "Sonraki eşleşmeyi ekle\tCtrl+D", ko: "다음 일치 항목 추가\tCtrl+D")), (26, t!("Выделить все вхождения\tCtrl+Shift+L", "Select all occurrences\tCtrl+Shift+L", tw: "選取所有相符項目\tCtrl+Shift+L", uk: "Виділити всі входження\tCtrl+Shift+L", es: "Seleccionar todas las coincidencias\tCtrl+Shift+L", ja: "すべての一致を選択\tCtrl+Shift+L", pt: "Selecionar todas as ocorrências\tCtrl+Shift+L", zh: "选择所有匹配项\tCtrl+Shift+L", de: "Alle Vorkommen markieren\tStrg+Umschalt+L", fr: "Sélectionner toutes les occurrences\tCtrl+Maj+L", tr: "Tüm eşleşmeleri seç\tCtrl+Shift+L", ko: "모든 일치 항목 선택\tCtrl+Shift+L")), (27, t!("Курсор выше\tCtrl+Alt+↑", "Add cursor above\tCtrl+Alt+↑", tw: "在上方加入游標\tCtrl+Alt+↑", uk: "Курсор вище\tCtrl+Alt+↑", es: "Añadir cursor arriba\tCtrl+Alt+↑", ja: "上にカーソルを追加\tCtrl+Alt+↑", pt: "Adicionar cursor acima\tCtrl+Alt+↑", zh: "在上方添加光标\tCtrl+Alt+↑", de: "Cursor darüber einfügen\tStrg+Alt+↑", fr: "Ajouter un curseur au-dessus\tCtrl+Alt+↑", tr: "Üste imleç ekle\tCtrl+Alt+↑", ko: "위에 커서 추가\tCtrl+Alt+↑")), (28, t!("Курсор ниже\tCtrl+Alt+↓", "Add cursor below\tCtrl+Alt+↓", tw: "在下方加入游標\tCtrl+Alt+↓", uk: "Курсор нижче\tCtrl+Alt+↓", es: "Añadir cursor abajo\tCtrl+Alt+↓", ja: "下にカーソルを追加\tCtrl+Alt+↓", pt: "Adicionar cursor abaixo\tCtrl+Alt+↓", zh: "在下方添加光标\tCtrl+Alt+↓", de: "Cursor darunter einfügen\tStrg+Alt+↓", fr: "Ajouter un curseur en dessous\tCtrl+Alt+↓", tr: "Alta imleç ekle\tCtrl+Alt+↓", ko: "아래에 커서 추가\tCtrl+Alt+↓"))]),
                (t!("Вид", "View", tw: "檢視", uk: "Вигляд", es: "Ver"), &[(14, t!("Шрифт…", "Font…", tw: "字型…", uk: "Шрифт…", es: "Fuente…")), (15, t!("Крупнее\tCtrl++", "Zoom in\tCtrl++", tw: "放大\tCtrl++", uk: "Збільшити\tCtrl++", es: "Acercar\tCtrl++")), (16, t!("Мельче\tCtrl+-", "Zoom out\tCtrl+-", tw: "縮小\tCtrl+-", uk: "Зменшити\tCtrl+-", es: "Alejar\tCtrl+-")), (17, t!("Обычный размер\tCtrl+0", "Reset zoom\tCtrl+0", tw: "重設縮放\tCtrl+0", uk: "Звичайний розмір\tCtrl+0", es: "Restablecer zoom\tCtrl+0")), (0, ""), (20, t!("Перенос по словам\tAlt+Z", "Word wrap\tAlt+Z", tw: "自動換行\tAlt+Z", uk: "Перенесення слів\tAlt+Z", es: "Ajuste de línea\tAlt+Z", ja: "右端で折り返す\tAlt+Z", pt: "Quebra automática de linha\tAlt+Z", zh: "自动换行\tAlt+Z", de: "Zeilenumbruch\tAlt+Z", fr: "Retour automatique à la ligne\tAlt+Z", tr: "Sözcük kaydır\tAlt+Z", ko: "자동 줄 바꿈\tAlt+Z")), (21, t!("Номера строк", "Line numbers", tw: "行號", uk: "Номери рядків", es: "Números de línea", ja: "行番号", pt: "Números de linha", zh: "行号", de: "Zeilennummern", fr: "Numéros de ligne", tr: "Satır numaraları", ko: "줄 번호")), (22, t!("Подсветка синтаксиса", "Syntax colours", tw: "語法醒目提示", uk: "Підсвічування синтаксису", es: "Resaltado de sintaxis", ja: "構文の強調表示", pt: "Realce de sintaxe", zh: "语法高亮", de: "Syntaxhervorhebung", fr: "Coloration syntaxique", tr: "Söz dizimi vurgulama", ko: "구문 강조")), (0, ""), (19, t!("Восстанавливать предыдущую сессию", "Restore previous session", tw: "還原上一次的工作階段", uk: "Відновлювати попередню сесію", es: "Restaurar sesión anterior"))]),
            ]);
            // the menus open from buttons under the tabs, not from a bar above them
            unsafe {
                BAR.set(GetMenu(h) as isize);
                crate::theme::mark_checkable_menu(GetSubMenu(BAR.get() as HMENU, 2));
                SetMenu(h, std::ptr::null_mut());
            }
            sync_restore_menu();
            for (i, name) in [t!("Файл", "File", tw: "檔案", uk: "Файл", es: "Archivo"), t!("Правка", "Edit", tw: "編輯", uk: "Редагування", es: "Editar"), t!("Вид", "View", tw: "檢視", uk: "Вигляд", es: "Ver")].into_iter().enumerate() {
                set_kind(ctl(h, "BUTTON", name, BS_PUSHBUTTON as u32, 0, MENUS + i), KIND_FLAT);
            }
            super::gutter::make(h);
            unsafe { DragAcceptFiles(h, 1) };
        }
        WM_SIZE => layout(),
        WM_PAINT => paint(h),
        WM_NOTIFY if unsafe { (*(lp as *const NMHDR)).code } == RE_SELCHANGE => {
            status_redraw();
            find::moved();
        }
        WM_SETFOCUS if DOCS.with_borrow(|d| !d.is_empty()) => {
            unsafe { SetFocus(edit()) };
        }
        WM_COMMAND if lp != 0 => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            if code == EN_CHANGE && id == 1 {
                DOCS.with_borrow_mut(|all| if let Some(d) = all.iter_mut().find(|d| d.edit == lp) { d.text_id = 0; });
                super::look::changed(lp as HWND);
                find::forget();
                super::multi::changed(lp as HWND);
                titles();
                schedule_save();
            } else if find::notify(id, code) {
            } else if code == BN_CLICKED && id == 90 {
                new_tab();
            } else if code == BN_CLICKED && (MENUS..MENUS + 3).contains(&id) {
                if id == MENUS + 2 {
                    sync_restore_menu();
                }
                drop_menu(id - MENUS);
            } else if code == BN_CLICKED {
                if let Some(i) = DOCS.with_borrow(|d| d.iter().position(|d| d.tab == lp)) {
                    // the cross at the tab's right end closes it
                    let mut at = POINT { x: 0, y: 0 };
                    unsafe {
                        GetCursorPos(&mut at);
                        ScreenToClient(lp as HWND, &mut at);
                    }
                    switch(i);
                    if at.x > client(lp as HWND).0 - px(30) {
                        close_tab();
                    }
                }
            }
        }
        WM_COMMAND => command(wp & 0xffff),
        WM_COPYDATA => return open_request(h, lp),
        super::look::WM_LOOK => super::look::look(lp as HWND),
        WM_TIMER if wp == super::look::LOOK_TIMER => {
            unsafe { KillTimer(h, wp) };
            super::look::look(edit());
        }
        WM_TIMER if wp == find::TIMER => find::count_again(true),
        find::WM_SCANNED => find::finished(lp),
        WM_SHOW_ME => winrust_common::fg::force_restore(h),
        WM_SESSION_SYNC => on_session_sync(wp != 0),
        WM_DROPFILES => {
            let mut b = vec![0u16; 32768];
            let drop = wp as HDROP;
            let count = unsafe { DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) };
            let files: Vec<PathBuf> = (0..count)
                .filter_map(|i| (unsafe { DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32) } > 0).then(|| from_w(&b).into()))
                .collect();
            unsafe { DragFinish(drop) };
            files.into_iter().for_each(open);
        }
        WM_TIMER if wp == SAVE_TIMER => {
            unsafe { KillTimer(h, SAVE_TIMER) };
            persist_session();
        }
        WM_CLOSE => close_all(),
        WM_QUERYENDSESSION => {
            if OWNS_SESSION.get() && session_enabled() {
                unsafe { KillTimer(h, SAVE_TIMER) };
                if persist_session() {
                    return 1;
                }
            }
            return DOCS.with_borrow(|d| d.clone()).iter().all(|d| !modified(d.edit as HWND)) as LRESULT;
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

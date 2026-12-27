//! The list of programs: filter box, columns, menu, and the buttons below.
use super::{Msg, WM_WORK, flow, open_backups, open_folder, programs::*, table, taken, updates};
use std::ptr::null;
use windows_sys::Win32::{Graphics::Gdi::ClientToScreen, System::Threading::CreateMutexW, UI::Controls::*};
use winrust_common::{install::component_label, programs::sizes, t};
use winrust_gui::{gui::*, theme};

const CLASS: &str = "winrust-apps";
pub const FILTER: usize = 100;
pub const LIST: usize = 101;
pub const STATUS: usize = 102;

const UNINSTALL: usize = 201;
const TYPED: usize = 202;
const FOLDER: usize = 203;
const BACKUPS: usize = 204;
const REFRESH: usize = 205;
const SYSTEM: usize = 206;
const EXIT: usize = 207;
const FIND: usize = 208;
const TAB: usize = 209;
const ESC: usize = 210;
const ENTER: usize = 211;
const FINISHED: usize = 212;
const UPDATES: usize = 213;

/// Widths of the columns after the name, which takes the rest.
const WIDTHS: [i32; 4] = [190, 110, 90, 100];

pub fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

pub fn run() {
    // one window per user: a second start shows the first
    let existed = unsafe {
        let m = CreateMutexW(null(), 0, w("Local\\winrust-apps").as_ptr());
        !m.is_null() && GetLastError() == ERROR_ALREADY_EXISTS
    };
    if existed {
        unsafe {
            let first = FindWindowW(w(CLASS).as_ptr(), null());
            if !first.is_null() {
                if IsIconic(first) != 0 {
                    ShowWindow(first, SW_RESTORE);
                }
                SetForegroundWindow(first);
                return;
            }
        }
    }
    let main = window(CLASS, component_label("rust-apps"), 960, 620, proc, MAIN, 0);
    winrust_gui::gui::run(main, &[(true, b'F' as u16, FIND), (false, VK_F5, REFRESH), (false, VK_TAB, TAB), (false, VK_ESCAPE, ESC), (false, VK_RETURN, ENTER)]);
}

fn create(h: HWND) {
    let filter = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, FILTER);
    let cue = w(t!("Поиск по названию и издателю (Ctrl+F)", "Filter by name or publisher (Ctrl+F)", ja: "名前または発行元で絞り込み (Ctrl+F)", pt: "Filtrar por nome ou fornecedor (Ctrl+F)", zh: "按名称或发布者筛选 (Ctrl+F)", es: "Filtrar por nombre o editor (Ctrl+F)", de: "Nach Name oder Herausgeber filtern (Strg+F)", fr: "Filtrer par nom ou éditeur (Ctrl+F)", tr: "Ada veya yayımcıya göre filtrele (Ctrl+F)", tw: "依名稱或發行者篩選 (Ctrl+F)", ko: "이름 또는 게시자로 필터링 (Ctrl+F)", uk: "Пошук за назвою та видавцем (Ctrl+F)"));
    send(filter, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
    let cols = [
        t!("Название", "Name", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Назва"),
        t!("Издатель", "Publisher", ja: "発行元", pt: "Fornecedor", zh: "发布者", es: "Editor", de: "Herausgeber", fr: "Éditeur", tr: "Yayımcı", tw: "發行者", ko: "게시자", uk: "Видавець"),
        t!("Версия", "Version", ja: "バージョン", pt: "Versão", zh: "版本", es: "Versión", de: "Version", fr: "Version", tr: "Sürüm", tw: "版本", ko: "버전", uk: "Версія"),
        t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір"),
        t!("Установлено", "Installed", ja: "インストール日", pt: "Instalado em", zh: "安装日期", es: "Instalado", de: "Installiert", fr: "Installé le", tr: "Yüklenme tarihi", tw: "安裝日期", ko: "설치 날짜", uk: "Встановлено"),
    ];
    let mut columns = [(cols[0], 340); 5];
    for i in 0..4 {
        columns[i + 1] = (cols[i + 1], WIDTHS[i]);
    }
    let list = list(h, LIST, &columns);
    send(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, image_list());
    ctl(h, "STATIC", "", 0x80 | 0x4000, 0, STATUS); // SS_NOPREFIX | SS_ENDELLIPSIS
    let finished = ctl(h, "BUTTON", t!("Удаление закончено", "It has finished", ja: "終了しました", pt: "Já terminou", zh: "已完成", es: "Ya terminó", de: "Ist fertig", fr: "C’est terminé", tr: "Bitti", tw: "已完成", ko: "완료됨", uk: "Видалення завершено"), WS_TABSTOP, 0, FINISHED);
    unsafe { ShowWindow(finished, SW_HIDE) };
    let uninstall = ctl(h, "BUTTON", t!("Удалить…", "Uninstall…", ja: "アンインストール…", pt: "Desinstalar…", zh: "卸载…", es: "Desinstalar…", de: "Deinstallieren…", fr: "Désinstaller…", tr: "Kaldır…", tw: "解除安裝…", ko: "제거…", uk: "Видалити…"), WS_TABSTOP, 0, UNINSTALL);
    set_kind(uninstall, KIND_ACCENT);
    ctl(h, "BUTTON", updates::label(), WS_TABSTOP, 0, UPDATES);
    menu(h, &[
        (t!("Программа", "Program", ja: "プログラム", pt: "Programa", zh: "程序", es: "Programa", de: "Programm", fr: "Programme", tr: "Program", tw: "程式", ko: "프로그램", uk: "Програма"), &[
            (UNINSTALL, t!("Удалить…\tEnter", "Uninstall…\tEnter", ja: "アンインストール…\tEnter", pt: "Desinstalar…\tEnter", zh: "卸载…\tEnter", es: "Desinstalar…\tIntro", de: "Deinstallieren…\tEingabe", fr: "Désinstaller…\tEntrée", tr: "Kaldır…\tEnter", tw: "解除安裝…\tEnter", ko: "제거…\tEnter", uk: "Видалити…\tEnter")),
            (FOLDER, t!("Открыть папку программы", "Open the program's folder", ja: "プログラムのフォルダーを開く", pt: "Abrir a pasta do programa", zh: "打开程序文件夹", es: "Abrir la carpeta del programa", de: "Programmordner öffnen", fr: "Ouvrir le dossier du programme", tr: "Programın klasörünü aç", tw: "開啟程式資料夾", ko: "프로그램 폴더 열기", uk: "Відкрити папку програми")),
            (0, ""),
            (TYPED, t!("Остатки ранее удалённой программы…", "Leftovers of a program removed earlier…", ja: "以前削除したプログラムの残り…", pt: "Restos de um programa já removido…", zh: "以前删除的程序的残留项…", es: "Restos de un programa ya quitado…", de: "Reste eines früher entfernten Programms…", fr: "Restes d’un programme déjà supprimé…", tr: "Daha önce kaldırılan bir programın kalıntıları…", tw: "先前已移除程式的殘留項目…", ko: "이전에 제거한 프로그램의 남은 항목…", uk: "Залишки раніше видаленої програми…")),
            (UPDATES, updates::label()),
            (BACKUPS, t!("Открыть папку копий", "Open backup folder", ja: "バックアップ フォルダーを開く", pt: "Abrir pasta de backup", zh: "打开备份文件夹", es: "Abrir carpeta de copias", de: "Sicherungsordner öffnen", fr: "Ouvrir les sauvegardes", tr: "Yedek klasörünü aç", tw: "開啟備份資料夾", ko: "백업 폴더 열기", uk: "Відкрити папку копій")),
            (0, ""),
            (EXIT, t!("Выход", "Exit", ja: "終了", pt: "Sair", zh: "退出", es: "Salir", de: "Beenden", fr: "Quitter", tr: "Çıkış", tw: "結束", ko: "끝내기", uk: "Вихід")),
        ]),
        (t!("Вид", "View", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", ko: "보기", uk: "Вигляд"), &[
            (SYSTEM, t!("Компоненты Windows и обновления", "System components and updates", ja: "システム コンポーネントと更新プログラム", pt: "Componentes do sistema e atualizações", zh: "系统组件和更新", es: "Componentes del sistema y actualizaciones", de: "Systemkomponenten und Updates", fr: "Composants système et mises à jour", tr: "Sistem bileşenleri ve güncelleştirmeler", tw: "系統元件與更新", ko: "시스템 구성 요소 및 업데이트", uk: "Компоненти Windows та оновлення")),
            (REFRESH, t!("Обновить\tF5", "Refresh\tF5", ja: "最新の情報に更新\\tF5", pt: "Atualizar\tF5", zh: "刷新\\tF5", es: "Actualizar\tF5", de: "Aktualisieren\tF5", fr: "Actualiser\tF5", tr: "Yenile\\tF5", tw: "重新整理\tF5", ko: "새로 고침\\tF5", uk: "Оновити\tF5")),
        ]),
    ]);
    unsafe { theme::mark_checkable_menu(GetSubMenu(GetMenu(h), 1)) };
    reload(h);
}

fn layout(h: HWND) {
    let (cx, cy) = client(h);
    place(item(h, FILTER), px(10), px(10), cx - px(20), px(26));
    let list = item(h, LIST);
    place(list, px(10), px(44), cx - px(20), cy - px(94));
    let others: i32 = WIDTHS.iter().map(|&v| px(v)).sum();
    table::width(list, 0, (cx - px(20) - others - px(24)).max(px(220)));
    let y = cy - px(40);
    place(item(h, UNINSTALL), cx - px(150), y, px(140), px(30));
    place(item(h, UPDATES), cx - px(300), y, px(140), px(30));
    place(item(h, FINISHED), cx - px(500), y, px(190), px(30));
    let waiting = unsafe { IsWindowVisible(item(h, FINISHED)) } != 0;
    place(item(h, STATUS), px(10), y, cx - px(if waiting { 520 } else { 320 }), px(34));
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, null(), 1) };
}

/// What a removal or search is doing; empty when there is none.
pub fn working(h: HWND, text: &str, waiting: bool) {
    unsafe {
        ShowWindow(item(h, FINISHED), if waiting { SW_SHOW } else { SW_HIDE });
        windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(item(h, UNINSTALL), text.is_empty() as i32);
        windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(item(h, UPDATES), text.is_empty() as i32);
    }
    layout(h);
    if text.is_empty() {
        status(h);
    } else {
        set_text(item(h, STATUS), text);
    }
}

/// The right-click menu of a program, with the labels the menu bar has. `lp`: the screen point, -1 from the keyboard.
fn context(h: HWND, lp: LPARAM) {
    let list = item(h, LIST);
    let Some(at) = selected(list) else { return };
    let (x, y) = winrust_gui::draw::point(lp);
    let mut pt = POINT { x, y };
    if lp as i32 == -1 {
        send(list, LVM_ENSUREVISIBLE, at, 0);
        let mut r: RECT = unsafe { std::mem::zeroed() };
        send(list, LVM_GETITEMRECT, at, &mut r as *mut _ as isize);
        pt = POINT { x: r.left + px(20), y: r.bottom };
        unsafe { ClientToScreen(list, &mut pt) };
    }
    unsafe {
        let m = CreatePopupMenu();
        for id in [UNINSTALL, FOLDER] {
            let mut it: MENUITEMINFOW = std::mem::zeroed();
            it.cbSize = size_of::<MENUITEMINFOW>() as u32;
            it.fMask = MIIM_DATA;
            GetMenuItemInfoW(GetMenu(h), id as u32, 0, &mut it);
            AppendMenuW(m, MF_OWNERDRAW, id, it.dwItemData as *const u16);
        }
        theme::menu_bg(m);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(m);
        if cmd != 0 {
            send(h, WM_COMMAND, cmd as usize, 0);
        }
    }
}

fn next_control(h: HWND) {
    unsafe {
        let back = GetKeyState(VK_SHIFT as i32) < 0;
        let next = GetNextDlgTabItem(h, GetFocus(), back as i32);
        if !next.is_null() {
            SetFocus(next);
        }
    }
}

fn command(h: HWND, id: usize, code: u32) {
    let list = item(h, LIST);
    match id {
        FILTER if code == EN_CHANGE => fill(h),
        UNINSTALL => {
            if let Some(r) = current(h) {
                flow::uninstall(h, r);
            }
        }
        TYPED => flow::typed(h),
        FOLDER => {
            if let Some(r) = current(h) {
                // only a local folder: the text comes from the registry
                if let Some((_, f)) = sizes::folder(&r.location) {
                    open_folder(std::path::Path::new(&f));
                }
            }
        }
        BACKUPS => open_backups(h),
        UPDATES if !flow::busy() => {
            updates::open(h);
            reload(h);
        }
        REFRESH => reload(h),
        SYSTEM => {
            let on = !SHOW_SYSTEM.get();
            SHOW_SYSTEM.set(on);
            unsafe { CheckMenuItem(GetMenu(h), SYSTEM as u32, if on { MF_CHECKED } else { MF_UNCHECKED }) };
            fill(h);
        }
        EXIT => {
            unsafe { DestroyWindow(h) };
        }
        FINISHED => flow::finished(),
        FIND => unsafe {
            SetFocus(item(h, FILTER));
            send(item(h, FILTER), EM_SETSEL, 0, -1);
        },
        TAB => next_control(h),
        ESC => {
            set_text(item(h, FILTER), "");
            unsafe { SetFocus(list) };
        }
        ENTER => {
            let focus = unsafe { GetFocus() };
            if focus == list {
                command(h, UNINSTALL, 0);
            } else if focus == item(h, FILTER) {
                unsafe { SetFocus(list) };
            } else if !focus.is_null() {
                send(focus, BM_CLICK, 0, 0);
            }
        }
        _ => {}
    }
}

fn notify(h: HWND, lp: LPARAM) {
    let (from, code) = notification(lp);
    if from != LIST {
        return;
    }
    match code {
        LVN_COLUMNCLICK => {
            let col = unsafe { (*(lp as *const NMLISTVIEW)).iSubItem } as usize;
            SORT.set(SORT.get().click(col));
            fill(h);
        }
        NM_DBLCLK => command(h, UNINSTALL, 0),
        LVN_KEYDOWN if unsafe { (*(lp as *const NMLVKEYDOWN)).wVKey } == VK_DELETE => command(h, UNINSTALL, 0),
        _ => {}
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE => layout(h),
        WM_SETFOCUS => unsafe {
            SetFocus(item(h, LIST));
        },
        WM_GETMINMAXINFO => {
            let m = unsafe { &mut *(lp as *mut MINMAXINFO) };
            (m.ptMinTrackSize.x, m.ptMinTrackSize.y) = (px(640), px(360));
        }
        WM_COMMAND => command(h, wp & 0xffff, (wp >> 16) as u32),
        WM_NOTIFY => {
            notify(h, lp);
            return unsafe { DefWindowProcW(h, msg, wp, lp) };
        }
        WM_CONTEXTMENU if wp as HWND == item(h, LIST) => context(h, lp),
        WM_WORK => match unsafe { taken(lp) } {
            Msg::Rows(rows) => loaded(h, rows),
            Msg::Icon(g, row, i) => icon(h, g, row, i as HICON),
            Msg::Sizes => measured(h),
            m => flow::handle(h, m),
        },
        WM_DESTROY => unsafe {
            PostQuitMessage(0);
        },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_ids_are_not_the_controls_ids() {
        let ids = [UNINSTALL, TYPED, FOLDER, BACKUPS, REFRESH, SYSTEM, EXIT, FIND, TAB, ESC, ENTER, FINISHED, UPDATES];
        assert!(ids.iter().all(|&i| ![FILTER, LIST, STATUS, IDOK as usize, IDCANCEL as usize].contains(&i)));
    }
}

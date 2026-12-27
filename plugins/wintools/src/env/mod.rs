//! `wintools env`: environment variables and the hosts file. Changes are staged in the window and written by Save; only
//! the system's variables and hosts go through a small elevated step (apply.rs).
mod actions;
mod apply;
mod backup;
mod editors;
mod hosts;
mod job;
mod modal;
mod paths;
mod save;
mod store;
mod vars;
mod view;
#[cfg(all(test, windows))]
mod window_tests;

use actions::*;
use crate::gui::*;
use hosts::Hosts;
use std::cell::RefCell;
use std::path::PathBuf;
use store::Sources;
use vars::Var;
use view::*;
use winrust_common::{t, tf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Vars,
    Hosts,
}

/// As loaded, and as edited.
struct Set {
    was: Vec<Var>,
    now: Vec<Var>,
}

impl Set {
    fn of(v: Vec<Var>) -> Set {
        Set { was: v.clone(), now: v }
    }
}

struct App {
    sources: Sources,
    tab: Tab,
    user: Set,
    system: Set,
    hosts_was: Vec<u8>,
    hosts: Hosts,
    hosts_dirty: bool,
    hosts_error: Option<String>,
    filter: String,
    /// (of the system, index) for each row of the variables
    rows: Vec<(bool, usize)>,
    /// the line of the file for each row of hosts
    lines: Vec<usize>,
    backup_root: Option<PathBuf>,
    backed_up: bool,
    /// What the elevated step was given.
    sent: Option<job::Job>,
}

impl App {
    fn new(sources: Sources, backup_root: Option<PathBuf>) -> App {
        App { sources, tab: Tab::Vars, user: Set::of(vec![]), system: Set::of(vec![]), hosts_was: vec![], hosts: Hosts::parse(b""), hosts_dirty: false, hosts_error: None, filter: String::new(), rows: vec![], lines: vec![], backup_root, backed_up: false, sent: None }
    }

    fn set_hosts(&mut self, bytes: Vec<u8>) {
        self.hosts = Hosts::parse(&bytes);
        (self.hosts_was, self.hosts_dirty) = (bytes, false);
    }

    fn changes(&self) -> usize {
        vars::diff(&self.user.was, &self.user.now).len() + vars::diff(&self.system.was, &self.system.now).len() + self.hosts_dirty as usize
    }

    fn dirty(&self) -> bool {
        self.changes() > 0
    }

    fn status(&self) -> String {
        if let (Tab::Hosts, Some(e)) = (self.tab, &self.hosts_error) {
            return e.clone();
        }
        match self.changes() {
            0 => t!("Системные переменные и hosts сохраняются с правами администратора.", "Saving system variables or hosts asks for administrator rights.", tw: "儲存系統變數或 hosts 時需要系統管理員權限。", uk: "Системні змінні та hosts зберігаються з правами адміністратора.", es: "Guardar variables del sistema o hosts pide permisos de administrador.", pt: "Salvar variáveis do sistema ou o hosts pede permissão de administrador.", de: "Systemvariablen und hosts zu speichern braucht Administratorrechte.", fr: "Enregistrer les variables système ou hosts demande des droits administrateur.").to_string(),
            n => tf!("Не сохранено изменений: {} (Ctrl+S).", "Unsaved changes: {} (Ctrl+S).", tw: "未儲存的變更：{}（Ctrl+S）。", uk: "Незбережених змін: {} (Ctrl+S).", es: "Cambios sin guardar: {} (Ctrl+S).", pt: "Alterações não salvas: {} (Ctrl+S).", de: "Ungespeicherte Änderungen: {} (Strg+S).", fr: "Changements non enregistrés : {} (Ctrl+S).", n),
        }
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Never held across anything that pumps messages.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with_borrow_mut(|a| a.as_mut().map(f))
}

fn title() -> &'static str {
    t!("Переменные и hosts", "Environment and hosts", tw: "環境變數與 hosts", uk: "Змінні та hosts", es: "Variables y hosts", pt: "Variáveis e hosts", de: "Umgebung und hosts", fr: "Variables et hosts")
}

fn switch(h: HWND, tab: Tab) {
    with(|a| a.tab = tab);
    layout(h);
    refresh(h);
}

fn current_list(h: HWND) -> HWND {
    item(h, if with(|a| a.tab) == Some(Tab::Hosts) { LIST_HOSTS } else { LIST_VARS })
}

fn command(h: HWND, id: usize, code: u32) {
    // nothing else is done while the elevated step is awaited
    if with(|a| a.sent.is_some()) == Some(true) {
        return;
    }
    let hosts = with(|a| a.tab) == Some(Tab::Hosts);
    match id {
        TAB_VARS => switch(h, Tab::Vars),
        TAB_HOSTS => switch(h, Tab::Hosts),
        FILTER if code == EN_CHANGE => {
            let words = text(item(h, FILTER));
            // nothing stays picked: a row would now stand for something else
            unselect(item(h, LIST_VARS));
            unselect(item(h, LIST_HOSTS));
            with(|a| a.filter = words);
            refresh(h);
        }
        ADD if hosts => add_or_edit_host(h, true),
        ADD => add_var(h, false),
        ADD_SYSTEM => add_var(h, true),
        EDIT if hosts => add_or_edit_host(h, false),
        EDIT => edit_var(h),
        DELETE if hosts => delete_or_toggle_hosts(h, true),
        DELETE => delete_var(h),
        TOGGLE if hosts => delete_or_toggle_hosts(h, false),
        RESTORE => save::restore(h),
        RELOAD => save::ask_reload(h),
        SAVE => save::save(h),
        // Enter: a list edits its row, a button is pressed
        1 => {
            let focus = unsafe { GetDlgCtrlID(GetFocus()) } as usize;
            if focus == LIST_VARS || focus == LIST_HOSTS {
                command(h, EDIT, 0);
            } else if (TAB_VARS..=TAB_HOSTS).contains(&focus) || (ADD..=SAVE).contains(&focus) {
                command(h, focus, 0);
            }
        }
        2 if !text(item(h, FILTER)).is_empty() => set_text(item(h, FILTER), ""),
        _ => {}
    }
}

fn context_menu(h: HWND, lp: LPARAM) {
    let list = current_list(h);
    let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
    unsafe {
        if lp == -1 {
            // the menu key: at the list's top
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(list, &mut r);
            p = POINT { x: r.left + px(40), y: r.top + px(40) };
        }
        let m = CreatePopupMenu();
        let hosts = with(|a| a.tab) == Some(Tab::Hosts);
        for id in [ADD, ADD_SYSTEM, EDIT, DELETE, TOGGLE] {
            if id == ADD_SYSTEM && !hosts || id == TOGGLE && hosts || ![ADD_SYSTEM, TOGGLE].contains(&id) {
                AppendMenuW(m, MF_STRING, id, w(&text(item(h, id))).as_ptr());
            }
        }
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, std::ptr::null()) as usize;
        DestroyMenu(m);
        if picked != 0 {
            command(h, picked, 0);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => view::create(h),
        WM_SIZE => view::layout(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(820), y: px(360) } },
        WM_COMMAND => command(h, wp & 0xffff, (wp >> 16) as u32),
        WM_CONTEXTMENU if wp as HWND == current_list(h) => context_menu(h, lp),
        WM_NOTIFY => {
            let (id, code) = notification(lp);
            if id == LIST_VARS || id == LIST_HOSTS {
                match code {
                    LVN_GETDISPINFOW => view::give(id, lp),
                    NM_DBLCLK => command(h, EDIT, 0),
                    LVN_KEYDOWN => match unsafe { (*(lp as *const NMLVKEYDOWN)).wVKey } {
                        VK_DELETE => command(h, DELETE, 0),
                        VK_SPACE if id == LIST_HOSTS => command(h, TOGGLE, 0),
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        save::DONE => save::done(h),
        WM_CLOSE => {
            let lose = t!("Закрыть и потерять несохранённые изменения?", "Close and lose the changes that are not saved?", tw: "要關閉並捨棄未儲存的變更嗎？", uk: "Закрити й втратити незбережені зміни?", es: "¿Cerrar y perder los cambios sin guardar?", pt: "Fechar e perder as alterações não salvas?", de: "Schließen und nicht gespeicherte Änderungen verlieren?", fr: "Fermer et perdre les changements non enregistrés ?");
            // while the elevated step runs, its answer is awaited
            let busy = with(|a| a.sent.is_some()) == Some(true);
            if !busy && (with(|a| a.dirty()) != Some(true) || confirm(h, lose)) {
                unsafe { DestroyWindow(h) };
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn make(app: App) -> HWND {
    APP.set(Some(app));
    let h = window("wintools-env", title(), 1000, 620, proc, MAIN, 0);
    prepare(h);
    save::reload(h, true, true);
    layout(h);
    h
}

pub fn run(args: &[String]) {
    if let [verb, rest @ ..] = args {
        if verb == apply::VERB {
            std::process::exit(apply::serve(rest) as i32);
        }
    }
    // the folder dialog wants COM on this thread
    unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    let h = make(App::new(Sources::real(), backup::folder()));
    crate::anim::open(h);
    unsafe {
        ShowWindow(h, SW_SHOW);
        SetFocus(item(h, LIST_VARS));
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            if m.message == WM_KEYDOWN && GetAncestor(m.hwnd, GA_ROOT) == h {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_MENU as i32) >= 0;
                let key = m.wParam as u16;
                if ctrl && key == b'F' as u16 {
                    SetFocus(item(h, FILTER));
                    continue;
                }
                let id = match key {
                    k if ctrl && k == b'S' as u16 => Some(SAVE),
                    VK_F5 => Some(RELOAD),
                    VK_INSERT if !ctrl && GetKeyState(VK_SHIFT as i32) >= 0 => Some(ADD),
                    _ => None,
                };
                if let Some(id) = id {
                    send(h, WM_COMMAND, id, 0);
                    continue;
                }
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    store::announced();
}

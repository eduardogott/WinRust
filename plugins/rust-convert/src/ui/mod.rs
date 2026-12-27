//! The window: files above, then the ready choice and the pages of options, the command and the buttons below.
mod commands;
mod dialogs;
mod files;
mod form;
mod layout;
mod need;
mod presets;
mod progress;
#[cfg(all(test, windows))]
mod window_tests;

use crate::{keep::{self, Kept}, texts::say, tools::Tools, work::Stop};
use convert_core::{caps::Caps, opts::{Opts, PAGES, Page}, probe::Info};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, HDROP};
use winrust_gui::gui::*;

pub const CLASS: &str = "winrust-convert";
const SS_NOPREFIX: u32 = 0x80;

pub const START: usize = 1; // IDOK
pub const LIST: usize = 10;
pub const ADD: usize = 11;
pub const FOLDER: usize = 12;
pub const REMOVE: usize = 13;
pub const JOIN: usize = 14;
pub const PRESET_LABEL: usize = 15;
pub const PRESET: usize = 16;
pub const PRESET_SAVE: usize = 17;
pub const PRESET_DELETE: usize = 18;
pub const FOR: usize = 19;
pub const HINT: usize = 20;
pub const WHERE_LABEL: usize = 21;
pub const WHERE: usize = 22;
pub const WHERE_CHOOSE: usize = 23;
pub const WHERE_RESET: usize = 24;
pub const COMMAND_LABEL: usize = 25;
pub const COMMAND: usize = 26;
pub const COPY: usize = 27;
pub const STATUS: usize = 28;
pub const NEED_INSTALL: usize = 29;
pub const NEED_CHOOSE: usize = 30;
pub const PAGE: usize = 40; // + the place in PAGES
pub const KEY_ALL: usize = 60;
pub const KEY_TAB: usize = 61;
pub const KEY_ESCAPE: usize = 62;
pub const LABEL: usize = 200; // + the place in FIELDS
pub const CONTROL: usize = 300;
pub const BROWSE: usize = 400;

/// Messages from other threads; the lParam is a Box.
pub const PROBED: u32 = WM_APP + 1;
pub const NEWS: u32 = WM_APP + 2;
pub const TOOLS: u32 = WM_APP + 3;
pub const CAPS: u32 = WM_APP + 4;
pub const INSTALLED: u32 = WM_APP + 5;

#[derive(Clone, PartialEq, Debug)]
pub enum Stage {
    Reading,
    Ready,
    Unknown,
    Waiting,
    Running(f64, Option<f64>),
    Done(PathBuf, u64),
    Failed(String),
    Stopped,
}

pub struct Item {
    pub id: u32,
    pub path: PathBuf,
    pub info: Option<Info>,
    pub opts: Opts,
    pub stage: Stage,
}

impl Item {
    /// What is chosen for all files leaves out those that cannot become it: a song when all become MP4.
    pub fn fits(&self, out: &str) -> bool {
        self.info.as_ref().and_then(|i| i.media()).is_none_or(|m| convert_core::args::fits(m, out))
    }
}

pub struct State {
    pub items: Vec<Item>,
    /// What the form shows, and what new files get.
    pub opts: Opts,
    pub page: Page,
    pub kept: Kept,
    pub presets: Vec<(String, Opts)>,
    pub tools: Option<Tools>,
    pub caps: Caps,
    /// The graphics card was asked what it can do.
    pub sure: bool,
    /// FFmpeg was looked for.
    pub looked: bool,
    pub run: Option<Stop>,
    pub next: u32,
}

thread_local! {
    pub static STATE: RefCell<State> = RefCell::new(State {
        items: vec![], opts: Opts::default(), page: Page::Format, kept: Kept::default(), presets: vec![], tools: None, caps: Caps::default(), sure: false, looked: false,
        run: None, next: 1,
    });
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    /// Controls are being filled: what they report is no choice of the user.
    static FILLING: Cell<bool> = const { Cell::new(false) };
    static FOCUS: Cell<isize> = const { Cell::new(0) };
}

pub fn main_window() -> HWND {
    WINDOW.get() as HWND
}

pub fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(main_window(), id as i32) }
}

pub fn filling<R>(f: impl FnOnce() -> R) -> R {
    let before = FILLING.replace(true);
    let r = f();
    FILLING.set(before);
    r
}

pub fn enable(id: usize, on: bool) {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(item(id), on as i32) };
}

pub fn visible(id: usize, on: bool) {
    unsafe { ShowWindow(item(id), if on { SW_SHOWNA } else { SW_HIDE }) };
}

fn create(h: HWND) {
    WINDOW.set(h as isize);
    let button = |id, key: &str| ctl(h, "BUTTON", say(key), WS_TABSTOP, 0, id);
    let label = |id, key: &str| ctl(h, "STATIC", say(key), SS_NOPREFIX, 0, id);
    button(ADD, "add");
    button(FOLDER, "folder");
    button(REMOVE, "remove");
    button(JOIN, "join");
    files::make(h);
    label(PRESET_LABEL, "preset");
    ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, PRESET);
    button(PRESET_SAVE, "preset.save");
    button(PRESET_DELETE, "preset.delete");
    label(FOR, "for.none");
    for (i, (_, key)) in PAGES.iter().enumerate() {
        set_kind(button(PAGE + i, &format!("page.{key}")), KIND_FLAT);
    }
    label(HINT, "");
    label(WHERE_LABEL, "where");
    ctl(h, "EDIT", "", WS_TABSTOP | (ES_AUTOHSCROLL | ES_READONLY) as u32, WS_EX_CLIENTEDGE, WHERE);
    button(WHERE_CHOOSE, "where.choose");
    button(WHERE_RESET, "where.reset");
    label(COMMAND_LABEL, "command");
    ctl(h, "EDIT", "", WS_TABSTOP | (ES_AUTOHSCROLL | ES_READONLY) as u32, WS_EX_CLIENTEDGE, COMMAND);
    button(COPY, "command.copy");
    label(STATUS, "");
    button(NEED_INSTALL, "need.install");
    button(NEED_CHOOSE, "need.choose");
    set_kind(ctl(h, "BUTTON", say("go"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, START), KIND_ACCENT);
    unsafe { DragAcceptFiles(h, 1) };
    let kept = keep::load();
    STATE.with_borrow_mut(|s| {
        s.opts = kept.opts.clone();
        s.kept = kept;
        s.presets = keep::presets();
    });
    presets::fill();
    commands::show_where();
    form::open_page(Page::Format);
}

fn key(h: HWND, id: usize) {
    let focus = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() };
    match id {
        KEY_TAB => unsafe {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_SHIFT};
            SetFocus(GetNextDlgTabItem(h, focus, (GetKeyState(VK_SHIFT as i32) < 0) as i32));
        },
        KEY_ALL if focus == item(LIST) => files::select_all(),
        KEY_ALL => _ = send(focus, EM_SETSEL, 0, -1),
        KEY_ESCAPE => files::select_none(),
        _ => {}
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE => layout::layout(h),
        WM_GETMINMAXINFO if !main_window().is_null() => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(940), y: px(700) } },
        WM_NOTIFY => files::notified(h, lp),
        WM_COMMAND if FILLING.get() => {}
        WM_COMMAND => match wp & 0xffff {
            id @ KEY_ALL..=KEY_ESCAPE => key(h, id),
            id => commands::command(h, id, (wp >> 16) as u32),
        },
        WM_DROPFILES => files::add(dialogs::dropped(wp as HDROP)),
        PROBED => files::probed(wp as u32, *unsafe { Box::from_raw(lp as *mut Option<Info>) }),
        NEWS => progress::news(*unsafe { Box::from_raw(lp as *mut crate::work::News) }),
        TOOLS => need::found(*unsafe { Box::from_raw(lp as *mut Option<(Tools, Caps)>) }),
        CAPS => need::sure(*unsafe { Box::from_raw(lp as *mut Caps) }),
        INSTALLED => need::installed(h, *unsafe { Box::from_raw(lp as *mut Result<(), String>) }),
        WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize => FOCUS.set(unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() } as isize),
        WM_SETFOCUS => unsafe {
            let last = FOCUS.get() as HWND;
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(if IsChild(h, last) != 0 { last } else { item(ADD) });
        },
        WM_CLOSE => {
            if STATE.with_borrow(|s| s.run.is_none()) || confirm(h, say("close")) {
                unsafe { DestroyWindow(h) };
            }
        }
        WM_DESTROY => {
            commands::remember();
            let run = STATE.with_borrow_mut(|s| s.run.take());
            if let Some(r) = run {
                r.now();
                std::thread::sleep(std::time::Duration::from_millis(700)); // the other thread takes the unfinished file away
            }
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn make() -> HWND {
    let h = window(CLASS, say("app"), 1120, 760, proc, MAIN, 0);
    layout::layout(h);
    commands::refresh();
    h
}

pub fn run(files: Vec<PathBuf>) {
    let h = make();
    need::look();
    files::add(files);
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_TAB};
    winrust_gui::gui::run(h, &[(false, VK_TAB, KEY_TAB), (true, b'A' as u16, KEY_ALL), (false, VK_ESCAPE, KEY_ESCAPE), (true, b'O' as u16, ADD)]);
}

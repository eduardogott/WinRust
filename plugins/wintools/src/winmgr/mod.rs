//! `wintools windows [--background]`: keeps a window on top, makes it see-through, and saves where the windows are.
//! It stays in the tray, one instance per session; closing the window only hides it. What it changed is undone when it ends.
mod actions;
mod change;
mod fit;
mod format;
mod frame;
mod keys;
mod layouts;
mod matching;
mod opacity;
mod rules;
mod start;
mod sys;
mod tray;
mod ui;
mod view;
#[cfg(all(test, windows))]
mod window_tests;

use crate::gui::*;
use std::cell::Cell;
use winrust_common::t;
use windows_sys::Win32::UI::{
    Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
    HiDpi::{DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
};

/// A window we watch moved, hid or came back.
const MOVED: u32 = WM_APP + 3;
const TICK: usize = 1;
const LATE: usize = 2;

thread_local! {
    static MAIN_WINDOW: Cell<isize> = const { Cell::new(0) };
    /// The window "the active window" means when the tray or our own window has the focus.
    static LAST: Cell<isize> = const { Cell::new(0) };
    static POSTED: Cell<bool> = const { Cell::new(false) };
    static FOLLOWING: Cell<isize> = const { Cell::new(0) };
    /// The process whose windows are left alone: this one.
    static OWN: Cell<u32> = const { Cell::new(0) };
}

fn own() -> u32 {
    OWN.get()
}

/// Real pixels for as long as it lives: the tool is otherwise drawn for one scale, and places on other monitors would be
/// reported scaled.
struct DpiAware(DPI_AWARENESS_CONTEXT);

impl DpiAware {
    fn new() -> DpiAware {
        DpiAware(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for DpiAware {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

fn options_file() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\windows.txt"))
}

fn options() -> format::Options {
    use std::io::Read;
    let mut s = String::new();
    if let Some(f) = options_file().and_then(|p| std::fs::File::open(p).ok()) {
        let _ = f.take(4096).read_to_string(&mut s);
    }
    format::Options::from_text(&s)
}

fn save_options(o: format::Options) {
    if let Some(p) = options_file() {
        let _ = winrust_common::style::write_atomic_bytes(&p, o.to_text().as_bytes()); // two check boxes
    }
}

fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) != 0 }
}

/// The frames, the lists and the timer after anything changed.
fn refresh(h: HWND) {
    let pinned = change::pinned();
    frame::sync(if options().frames { &pinned } else { &[] });
    hook_moves(frame::any());
    if visible(h) {
        view::windows(h);
    }
    let every = if frame::any() { 500 } else if visible(h) { 1000 } else { 5000 };
    unsafe { SetTimer(h, TICK, every, None) };
}

fn post_moved() {
    if !POSTED.replace(true) {
        unsafe { PostMessageW(MAIN_WINDOW.get() as HWND, MOVED, 0, 0) };
    }
}

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW && child == 0 && frame::watched(h as isize) {
        post_moved();
    }
}

unsafe extern "system" fn focused(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW && sys::ordinary(h, own()).is_some() {
        LAST.set(h as isize);
    }
    if frame::any() {
        post_moved(); // the order of the windows has changed
    }
}

fn hook(from: u32, to: u32, f: unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32)) -> HWINEVENTHOOK {
    unsafe { SetWinEventHook(from, to, std::ptr::null_mut(), Some(f), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }
}

/// Moving windows are only listened for while there is a frame to move.
fn hook_moves(on: bool) {
    let now = FOLLOWING.get();
    if on && now == 0 {
        FOLLOWING.set(hook(EVENT_OBJECT_DESTROY, 0x8018 /* EVENT_OBJECT_UNCLOAKED */, moved) as isize);
    } else if !on && now != 0 {
        unsafe { UnhookWinEvent(now as HWINEVENTHOOK) };
        FOLLOWING.set(0);
    }
}

/// The shortcuts another program holds are said in the status line.
fn register_keys(h: HWND) {
    let taken = keys::register(h);
    if !taken.is_empty() {
        let names = taken.iter().map(|s| s.display()).collect::<Vec<_>>().join(", ");
        view::tell(h, &format!("{}: {names}", t!("Эти сочетания клавиш заняты другой программой", "Another program holds these shortcuts", pt: "Outro programa usa estes atalhos", es: "Otro programa usa estos atajos", de: "Diese Tastenkürzel belegt ein anderes Programm", fr: "Un autre programme utilise ces raccourcis", tw: "其他程式佔用了這些快速鍵", uk: "Ці сполучення клавіш зайняті іншою програмою")));
    }
}

fn open(h: HWND) {
    unsafe {
        ShowWindow(h, SW_RESTORE);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
    }
    view::layouts(h);
    view::keys(h);
    refresh(h);
    ui::focus(h);
}

fn hide(h: HWND) {
    // without a tray icon the window would be gone for good
    unsafe { ShowWindow(h, if tray::shown() { SW_HIDE } else { SW_MINIMIZE }) };
    refresh(h);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    const DM_GETDEFID: u32 = WM_USER;
    thread_local!(static TASKBAR: u32 = unsafe { RegisterWindowMessageW(w("TaskbarCreated").as_ptr()) });
    match msg {
        WM_CREATE => ui::create(h),
        WM_SIZE => ui::layout(h),
        WM_GETMINMAXINFO => {
            let info = unsafe { &mut *(lp as *mut MINMAXINFO) };
            (info.ptMinTrackSize.x, info.ptMinTrackSize.y) = (px(640), px(600));
        }
        DM_GETDEFID => return (0x534B_0000 | ui::default_button()) as LRESULT, // DC_HASDEFID
        WM_COMMAND => actions::command(h, wp & 0xffff),
        WM_NOTIFY => actions::notify(h, lp),
        WM_HSCROLL if lp != 0 => actions::slid(h),
        WM_HOTKEY => {
            if let Some(a) = keys::action(wp) {
                actions::hotkey(h, a);
            }
        }
        WM_TIMER if wp == LATE => actions::late(h),
        WM_TIMER => {
            register_keys(h);
            refresh(h);
        }
        MOVED => {
            POSTED.set(false);
            let pinned = change::pinned();
            frame::sync(if options().frames { &pinned } else { &[] });
            hook_moves(frame::any());
        }
        start::SHOW => open(h),
        WM_CLOSE => hide(h),
        tray::MESSAGE => match tray::click(lp) {
            tray::Click::Open => open(h),
            tray::Click::Menu => {
                let names = layouts::load().map(|(f, _)| f.layouts.into_iter().map(|l| l.name).collect::<Vec<_>>()).unwrap_or_default();
                match tray::menu(h, &names) {
                    tray::PIN => actions::pin(h, LAST.get() as HWND),
                    tray::OPEN => open(h),
                    tray::QUIT => unsafe { _ = DestroyWindow(h) },
                    n => {
                        if let Some(name) = n.checked_sub(tray::LAYOUT).and_then(|i| names.get(i)) {
                            actions::restore(h, name);
                        }
                    }
                }
            }
            tray::Click::Other => {}
        },
        WM_ENDSESSION if wp != 0 => change::restore_all(),
        WM_DESTROY => {
            keys::release(h);
            tray::hide(h);
            frame::sync(&[]);
            hook_moves(false);
            change::restore_all();
            unsafe { PostQuitMessage(0) };
        }
        m if m == winrust_common::shortcuts::msg() => {
            winrust_common::shortcuts::reload();
            register_keys(h);
            view::keys(h);
        }
        m if m == TASKBAR.with(|t| *t) => {
            tray::lost();
            tray::show(h);
            if !tray::shown() && !visible(h) {
                hide(h);
            }
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn make() -> HWND {
    let h = window(start::CLASS, t!("Управление окнами", "Window tools", pt: "Ferramentas de janela", es: "Herramientas de ventana", de: "Fensterwerkzeuge", fr: "Outils de fenêtres", tw: "視窗工具", uk: "Керування вікнами"), 720, 660, proc, MAIN, 0);
    MAIN_WINDOW.set(h as isize);
    prepare(h);
    winrust_common::shortcuts::allow_broadcast(h as _);
    change::adopt();
    tray::show(h);
    view::layouts(h);
    view::keys(h);
    register_keys(h);
    refresh(h);
    h
}

pub fn run(args: &[String]) {
    let background = args.iter().any(|a| a == start::BACKGROUND);
    OWN.set(std::process::id());
    if !start::claim(!background) {
        return;
    }
    LAST.set(sys::ordinary(unsafe { GetForegroundWindow() }, own()).map_or(0, |w| w.h));
    let h = make();
    let focus = hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, focused);
    if !background {
        open(h);
        crate::anim::open(h);
    } else if !tray::shown() {
        unsafe { ShowWindow(h, SW_SHOWMINNOACTIVE) };
    }
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            if m.message == WM_KEYDOWN && m.wParam == VK_F5 as usize && GetAncestor(m.hwnd, GA_ROOT) == h {
                view::layouts(h);
                view::windows(h);
            } else if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        UnhookWinEvent(focus);
    }
}

//! `wintools awake [minutes|off]`: keeps the PC from sleeping for a while. Closing the window while it does leaves an
//! icon in the tray; one instance per session.
mod hold;
mod plan;
mod single;
mod tray;
mod ui;
#[cfg(all(test, windows))]
mod window_tests;

use crate::gui::*;
use hold::{Hold, Reason};
use plan::{Choices, Command};
use std::cell::RefCell;
use std::path::PathBuf;
use winrust_common::t;

pub const START: usize = 1; // IDOK: Enter
const CLOSE: usize = 2; // IDCANCEL: Esc
pub const MORE: usize = 3;

#[derive(Default)]
struct State {
    hold: Option<Hold>,
    /// Why the last hold ended, or why none was begun.
    note: Option<Reason>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn settings() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\awake.txt"))
}

fn load() -> Choices {
    use std::io::Read;
    let mut s = String::new();
    if let Some(f) = settings().and_then(|p| std::fs::File::open(p).ok()) {
        let _ = f.take(4096).read_to_string(&mut s);
    }
    Choices::from_text(&s)
}

fn save(c: &Choices) {
    let Some(p) = settings() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, c.to_text()); // only choices: losing them costs a click
}

fn reason_text(r: Reason) -> &'static str {
    match r {
        Reason::Time => t!("Время вышло: компьютер снова может спать.", "The time is up: the PC may sleep again.", tw: "時間到：電腦可以再次睡眠。", uk: "Час вийшов: комп'ютер знову може спати.", es: "Se acabó el tiempo: el equipo ya puede suspenderse.", pt: "O tempo acabou: o PC já pode dormir.", de: "Die Zeit ist um: Der PC darf wieder schlafen.", fr: "Temps écoulé : le PC peut se mettre en veille."),
        Reason::Program => t!("Программа не запущена, компьютер может спать.", "The program is not running; the PC may sleep.", tw: "程式未在執行，電腦可以睡眠。", uk: "Програма не працює, комп'ютер може спати.", es: "El programa no está en ejecución; el equipo puede suspenderse.", pt: "O programa não está em execução; o PC pode dormir.", de: "Das Programm läuft nicht; der PC darf schlafen.", fr: "Le programme ne fonctionne pas ; le PC peut se mettre en veille."),
        Reason::Download => t!("Загрузка закончилась: компьютер может спать.", "The download is over: the PC may sleep.", tw: "下載已結束：電腦可以睡眠。", uk: "Завантаження завершилося: комп'ютер може спати.", es: "La descarga ha terminado: el equipo puede suspenderse.", pt: "O download terminou: o PC pode dormir.", de: "Der Download ist fertig: Der PC darf schlafen.", fr: "Le téléchargement est terminé : le PC peut se mettre en veille."),
        Reason::Battery => t!("Заряд ниже 20 %: компьютер может спать.", "Battery below 20 %: the PC may sleep.", tw: "電池低於 20 %：電腦可以睡眠。", uk: "Заряд нижче 20 %: комп'ютер може спати.", es: "Batería por debajo del 20 %: el equipo puede suspenderse.", pt: "Bateria abaixo de 20 %: o PC pode dormir.", de: "Akku unter 20 %: Der PC darf schlafen.", fr: "Batterie sous 20 % : le PC peut se mettre en veille."),
    }
}

fn status() -> (String, bool, bool) {
    STATE.with_borrow(|s| match &s.hold {
        Some(h) => (h.text(), true, h.secs_left().is_some()),
        None => (s.note.map(reason_text).unwrap_or_default().to_string(), false, false),
    })
}

fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) != 0 }
}

/// The window's words and buttons, the tray's tip, and how often the conditions are looked at.
fn refresh(h: HWND) {
    let (words, on, timed) = status();
    ui::show(h, &words, on, timed);
    if tray::shown() {
        tray::show(h, &words);
    }
    unsafe { SetTimer(h, 1, if visible(h) { 1000 } else { 5000 }, None) };
}

fn set_hold(h: HWND, hold: Result<Hold, Reason>) {
    STATE.with_borrow_mut(|s| match hold {
        Ok(hold) => (s.hold, s.note) = (Some(hold), None),
        Err(r) => (s.hold, s.note) = (None, Some(r)),
    });
    refresh(h);
}

fn stop(h: HWND) {
    STATE.with_borrow_mut(|s| (s.hold, s.note) = (None, None));
    refresh(h);
}

fn start(h: HWND) {
    let Some((choices, program)) = ui::read(h) else { return };
    save(&choices);
    set_hold(h, Hold::chosen(&choices, program));
}

fn to_tray(h: HWND) {
    let (words, ..) = status();
    tray::show(h, &words);
    // without a tray the window would be gone for good
    unsafe { ShowWindow(h, if tray::shown() { SW_HIDE } else { SW_MINIMIZE }) };
    refresh(h);
}

fn open(h: HWND) {
    tray::hide(h);
    unsafe {
        ShowWindow(h, SW_RESTORE);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
    }
    refresh(h);
    ui::focus(h);
}

fn close(h: HWND) {
    if STATE.with_borrow(|s| s.hold.is_some()) {
        to_tray(h);
    } else {
        unsafe { DestroyWindow(h) };
    }
}

/// A command of a later start, or of this one's command line.
fn obey(h: HWND, c: Command) {
    match c {
        Command::Show => open(h),
        Command::Start(m) => {
            set_hold(h, Hold::minutes(m, &load()));
            if STATE.with_borrow(|s| s.hold.is_none()) && !visible(h) {
                open(h); // it says why not
            }
        }
        Command::Off if visible(h) => stop(h),
        Command::Off => unsafe { _ = DestroyWindow(h) },
    }
}

fn tick(h: HWND) {
    let over = STATE.with_borrow_mut(|s| {
        let why = s.hold.as_mut()?.over()?;
        (s.hold, s.note) = (None, Some(why));
        Some(why)
    });
    match over {
        // an empty battery is worth a word; else nothing is left to do in the tray
        Some(Reason::Battery) if tray::shown() => open(h),
        Some(_) if tray::shown() => unsafe { _ = DestroyWindow(h) },
        _ => refresh(h),
    }
}

fn command(h: HWND, id: usize, code: u32) {
    match id {
        START if STATE.with_borrow(|s| s.hold.is_some()) => stop(h),
        START => start(h),
        CLOSE => close(h),
        MORE => {
            STATE.with_borrow_mut(|s| s.hold.iter_mut().for_each(|x| x.extend(30)));
            refresh(h);
        }
        _ => ui::command(h, id, code),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    const DM_GETDEFID: u32 = WM_USER;
    thread_local!(static TASKBAR: u32 = unsafe { RegisterWindowMessageW(w("TaskbarCreated").as_ptr()) });
    match msg {
        WM_CREATE => ui::create(h, &load()),
        WM_SIZE => ui::layout(h),
        // Enter presses the button that has the focus
        DM_GETDEFID => {
            let at = unsafe { GetDlgCtrlID(GetFocus()) } as usize;
            let id = if at == MORE { MORE } else { START };
            return (0x534B_0000 | id) as LRESULT; // DC_HASDEFID
        }
        WM_COMMAND => command(h, wp & 0xffff, (wp >> 16) as u32),
        WM_TIMER => tick(h),
        WM_CLOSE => close(h),
        WM_COPYDATA => {
            // answered first: the sender waits, and a command may destroy this window
            if let Some(c) = single::received(lp) {
                let (kind, m) = single::encode(c);
                unsafe { PostMessageW(h, WM_APP + 2, kind, m as isize) };
                return 1;
            }
            return 0;
        }
        m if m == WM_APP + 2 => obey(h, match wp {
            1 => Command::Off,
            2 => Command::Start(lp as u32),
            _ => Command::Show,
        }),
        tray::MESSAGE => match tray::click(lp) {
            tray::Click::Open => open(h),
            tray::Click::Menu => {
                let timed = status().2;
                match tray::menu(h, timed) {
                    tray::STOP => unsafe { _ = DestroyWindow(h) },
                    tray::MORE => command(h, MORE, 0),
                    tray::OPEN => open(h),
                    tray::EXIT => unsafe { _ = DestroyWindow(h) },
                    _ => {}
                }
            }
            tray::Click::Other => {}
        },
        WM_DESTROY => {
            tray::hide(h);
            STATE.with_borrow_mut(|s| s.hold = None);
            unsafe { PostQuitMessage(0) };
        }
        m if m == TASKBAR.with(|t| *t) => {
            if tray::lost() {
                to_tray(h);
            }
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn make() -> HWND {
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let h = window(single::CLASS, t!("Не засыпать", "Keep awake", tw: "保持喚醒", uk: "Не засинати", es: "Mantener activo", pt: "Manter acordado", de: "Wach bleiben", fr: "Rester éveillé"), 500, 420, proc, style, 0);
    prepare(h);
    refresh(h);
    h
}

pub fn run(args: &[String]) {
    let Some(asked) = plan::command(args) else {
        return info(std::ptr::null_mut(), "wintools awake [minutes | off]");
    };
    if !single::claim(asked) || asked == Command::Off {
        return;
    }
    let h = make();
    if asked == Command::Show {
        open(h);
        crate::anim::open(h);
    } else {
        obey(h, asked);
        if STATE.with_borrow(|s| s.hold.is_some()) {
            to_tray(h);
        }
    }
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

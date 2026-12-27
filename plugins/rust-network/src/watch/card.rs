//! The note in the corner: the program, "Show", "Block…" and "Close". It never takes the focus and goes by itself.
use crate::{data::usage, firewall::{self, ask::{self, Outcome}, rules::{self, Action}}};
use std::cell::RefCell;
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const SHOW: usize = 1;
const BLOCK: usize = 2;
const CLOSE: usize = 3;
const WIDTH: i32 = 420;
const HEIGHT: i32 = 150;
const LIFE_MS: u32 = 30_000;
const SS_NOPREFIX: u32 = 0x80;
const SS_ENDELLIPSIS: u32 = 0x4000;
const SS_PATHELLIPSIS: u32 = 0x8000;

thread_local!(static PATH: RefCell<String> = const { RefCell::new(String::new()) });

fn show_in_window(path: &str) {
    unsafe { AllowSetForegroundWindow(ASFW_ANY) }; // the click is ours, the window belongs to another process
    if let Ok(exe) = std::env::current_exe() {
        winrust_common::launch::executable_args(&exe, &[crate::SHOW, path]);
    }
}

fn block(h: HWND) {
    let path = PATH.with_borrow(String::clone);
    if !rules::valid_path(&path) {
        return info(h, &ask::reason(rules::BAD_ARGUMENT));
    }
    // a part of Windows is blocked only after the warning of the window
    if rules::part_of_windows(&path, &firewall::windows_dir()) {
        return show_in_window(&path);
    }
    if let Outcome::Failed(why) = ask::run(h, &Action::Block { path, windows: false }) {
        info(h, &why);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            unsafe { KillTimer(h, 1) };
            match wp & 0xffff {
                SHOW => show_in_window(&PATH.with_borrow(String::clone)),
                BLOCK => block(h),
                _ => {}
            }
            unsafe { DestroyWindow(h) };
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_TIMER => unsafe {
            DestroyWindow(h);
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

/// Shows the card for the exe at `path` and waits until it is gone.
pub fn show(path: &str) {
    if path == usage::TOTAL {
        return;
    }
    PATH.set(path.to_string());
    let name = rules::file_name(path);
    let h = window("winrust-network-note", "WinRust Network", WIDTH, HEIGHT, proc, WS_POPUP | WS_BORDER, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
    let title = tf!("«{name}» впервые вышла в сеть", "\"{name}\" went online for the first time", ja: "「{name}」が初めてネットワークに接続しました", pt: "\"{name}\" acessou a internet pela primeira vez", zh: "“{name}”首次联网", es: "«{name}» se conectó a internet por primera vez", de: "„{name}“ ging zum ersten Mal online", fr: "« {name} » s’est connecté à Internet pour la première fois", tw: "「{name}」第一次連上網路", uk: "«{name}» уперше вийшла в мережу");
    let line = |text: &str, style: u32, y: i32| place(ctl(h, "STATIC", text, SS_NOPREFIX | style, 0, 0), px(14), px(y), px(WIDTH - 28), px(22));
    line(&title, SS_ENDELLIPSIS, 14);
    line(path, SS_PATHELLIPSIS, 42);
    let button = |label: &str, id: usize, i: i32| place(ctl(h, "BUTTON", label, 0, 0, id), px(14 + i * 132), px(HEIGHT - 48), px(124), px(32));
    button(t!("Показать", "Show", ja: "表示", pt: "Mostrar", zh: "显示", es: "Mostrar", de: "Anzeigen", fr: "Afficher", tw: "顯示", uk: "Показати"), SHOW, 0);
    button(t!("Заблокировать", "Block", ja: "ブロック", pt: "Bloquear", zh: "阻止", es: "Bloquear", de: "Blockieren", fr: "Bloquer", tw: "封鎖", uk: "Заблокувати"), BLOCK, 1);
    button(t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tw: "關閉", uk: "Закрити"), CLOSE, 2);
    let mut area: RECT = unsafe { std::mem::zeroed() };
    winrust_gui::theme::attach(h);
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        // above the cards of this kind that are there already
        let others = std::iter::successors(Some(FindWindowExW(std::ptr::null_mut(), std::ptr::null_mut(), w("winrust-network-note").as_ptr(), std::ptr::null())), |&o| Some(FindWindowExW(std::ptr::null_mut(), o, w("winrust-network-note").as_ptr(), std::ptr::null())))
            .take_while(|o| !o.is_null()).filter(|&o| o != h && IsWindowVisible(o) != 0).count() as i32;
        SetWindowPos(h, HWND_TOPMOST, area.right - px(WIDTH + 12), area.bottom - (px(HEIGHT) + px(12)) * (others + 1), px(WIDTH), px(HEIGHT), SWP_NOACTIVATE);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(h, 1, LIFE_MS, None);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            DispatchMessageW(&m);
        }
    }
}

//! The note in the corner: who starts with Windows now, "Turn off" and "Show". It has a thread of its own and never takes the focus.
use super::card_paint::{Geo, Hot, Look, WIDTH, describe, geometry, hit, paint};
use crate::{change::{self, Action, Failure}, entry::{Entry, com::Apartment}};
use std::{cell::RefCell, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::Graphics::{Dwm::DwmSetWindowAttribute, Gdi::InvalidateRect};
use winrust_common::{style::pal, t};
use winrust_gui::{anim, draw, gui::*};

const LIFE_MS: f32 = 14_000.0;
const DONE_MS: f32 = 4_000.0;
const DONE: u32 = WM_APP + 1; // lp: Box<Result<(), Failure>>
const TICK: usize = 1;

struct Card {
    entries: Vec<Entry>,
    look: Look,
    geo: Geo,
    hot: Hot,
    hover: bool,
    busy: bool,
    life: f32,
    shown: f32, // ms on screen without the pointer over it
    last: Instant,
    rounded: bool, // Windows 11 rounds and borders it; elsewhere a border is drawn
}

thread_local!(static CARD: RefCell<Option<Card>> = const { RefCell::new(None) });

fn with<T>(f: impl FnOnce(&mut Card) -> T) -> Option<T> {
    CARD.with_borrow_mut(|c| c.as_mut().map(f))
}

pub fn show(entries: Vec<Entry>) {
    let _com = Apartment::new();
    let look = describe(&entries);
    let geo = geometry(&look);
    let h = window("winrust-startup-note", &look.title, WIDTH, 100, proc, WS_POPUP, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
    let rounded = unsafe {
        let (round, border) = (2u32, pal().line);
        DwmSetWindowAttribute(h, 34, (&border as *const u32).cast(), 4);
        DwmSetWindowAttribute(h, 33, (&round as *const u32).cast(), 4) == 0
    };
    place_note(h, geo.height);
    CARD.set(Some(Card { entries, look, geo, hot: Hot::None, hover: false, busy: false, life: LIFE_MS, shown: 0.0, last: Instant::now(), rounded }));
    unsafe {
        anim::open(h);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(h, TICK, 50, None);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            DispatchMessageW(&m);
        }
    }
    CARD.set(None);
}

/// In the corner, above the notes that are there already (also the ones of wintools).
fn place_note(h: HWND, height: i32) {
    let mut top: Option<i32> = None;
    for class in ["wintools-toast", "winrust-startup-note"] {
        let (class, mut other) = (w(class), null_mut());
        loop {
            other = unsafe { FindWindowExW(null_mut(), other, class.as_ptr(), null()) };
            if other.is_null() {
                break;
            }
            let mut r = RECT::default();
            if other != h && unsafe { IsWindowVisible(other) != 0 && GetWindowRect(other, &mut r) != 0 } {
                top = Some(top.map_or(r.top, |t| t.min(r.top)));
            }
        }
    }
    let (mut area, gap) = (RECT::default(), px(12));
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) };
    let mut y = top.unwrap_or(area.bottom) - gap - height;
    if y < area.top {
        y = area.bottom - gap - height;
    }
    unsafe { SetWindowPos(h, HWND_TOPMOST, area.right - gap - px(WIDTH), y, px(WIDTH), height, SWP_NOACTIVATE) };
}

fn redraw(h: HWND) {
    unsafe { InvalidateRect(h, null(), 0) };
}

/// Switches everything the note names off, on another thread: Windows may ask for an administrator meanwhile.
fn turn_off(h: HWND) {
    let Some(Some(entries)) = with(|c| (!c.busy).then(|| {
        c.busy = true;
        c.entries.clone()
    })) else { return };
    redraw(h);
    let window = h as isize;
    std::thread::spawn(move || {
        let _com = Apartment::new();
        let mut result = Ok(());
        for e in entries.iter().filter(|e| e.item.source.switchable() && !e.locked) {
            let one = change::run(window as HWND, e.item.source, &e.id(), Action::Off);
            let stop = one == Err(Failure::Cancelled);
            result = result.and(one);
            if stop {
                break;
            }
        }
        crate::post(window, DONE, 0, result);
    });
}

fn finished(h: HWND, result: Result<(), Failure>) {
    let height = with(|c| {
        c.busy = false;
        if result == Err(Failure::Cancelled) {
            return None; // as before: the buttons are still there
        }
        c.look.off = false;
        c.look.title = match &result {
            Ok(()) => t!("Отключено: с Windows больше не запустится", "Turned off: it will not start with Windows", ja: "無効にしました: Windows の起動時に実行されません", pt: "Desativado: não iniciará com o Windows", zh: "已禁用：不会随 Windows 启动", es: "Desactivado: no se iniciará con Windows", de: "Ausgeschaltet: startet nicht mehr mit Windows", fr: "Désactivé : ne démarrera pas avec Windows", tr: "Devre dışı bırakıldı: Windows ile başlamayacak", tw: "已關閉：不會隨 Windows 啟動", ko: "사용 안 함으로 설정됨: Windows와 함께 시작되지 않습니다", uk: "Вимкнено: з Windows більше не запуститься").into(),
            Err(_) => t!("Не удалось отключить", "Could not turn it off", ja: "無効にできませんでした", pt: "Não foi possível desativar", zh: "无法禁用", es: "No se pudo desactivar", de: "Ausschalten nicht möglich", fr: "Impossible de désactiver", tr: "Devre dışı bırakılamadı", tw: "無法關閉", ko: "사용 안 함으로 설정할 수 없습니다", uk: "Не вдалося вимкнути").into(),
        };
        c.look.body = result.as_ref().err().map(Failure::text).unwrap_or_default();
        (c.look.show, c.shown, c.last) = (result.is_err(), 0.0, Instant::now());
        c.life = if result.is_ok() { DONE_MS } else { LIFE_MS };
        c.geo = geometry(&c.look);
        Some(c.geo.height)
    });
    if let Some(Some(height)) = height {
        place_note(h, height);
    }
    redraw(h);
}

fn show_in_window() {
    let Some(id) = with(|c| c.entries[0].id()) else { return };
    unsafe { AllowSetForegroundWindow(ASFW_ANY) }; // the click is ours, the window belongs to another process
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).args(["--show", &id]).spawn();
    }
}

fn tick(h: HWND) {
    let over = with(|c| {
        if !c.hover && !c.busy {
            c.shown += c.last.elapsed().as_secs_f32() * 1000.0;
        }
        c.last = Instant::now();
        c.shown >= c.life
    });
    let (cx, cy) = client(h);
    unsafe { InvalidateRect(h, &RECT { left: 0, top: cy - px(3), right: cx, bottom: cy }, 0) };
    if over == Some(true) {
        unsafe { DestroyWindow(h) };
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => draw::paint(h, |dc, r| {
            CARD.with_borrow(|c| if let Some(c) = c { paint(dc, r, &c.look, &c.geo, c.hot, (1.0 - c.shown / c.life).clamp(0.0, 1.0), c.busy, c.rounded) });
        }),
        WM_TIMER if wp == TICK => tick(h),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let hot = with(|c| {
                let hot = hit(&c.geo, draw::point(lp));
                let changed = !c.hover || c.hot != hot;
                (c.hover, c.hot) = (true, hot);
                (changed, hot)
            });
            if let Some((changed, hot)) = hot {
                if hot != Hot::Card {
                    draw::hand();
                }
                if changed {
                    draw::track_leave(h);
                    redraw(h);
                }
            }
        }
        WM_MOUSELEAVE => {
            with(|c| (c.hover, c.hot, c.last) = (false, Hot::None, Instant::now()));
            redraw(h);
        }
        WM_LBUTTONUP => {
            let Some((hot, busy)) = with(|c| (hit(&c.geo, draw::point(lp)), c.busy)) else { return 0 };
            match hot {
                Hot::Off => turn_off(h),
                _ if busy => {} // the result is still to be shown
                Hot::Show => {
                    show_in_window();
                    unsafe { DestroyWindow(h) };
                }
                Hot::Close => unsafe {
                    DestroyWindow(h);
                },
                _ => {}
            }
        }
        DONE => finished(h, unsafe { *Box::from_raw(lp as *mut Result<(), Failure>) }),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

//! The speed test's window, on top of the main one until it is closed. Nothing goes out before "Start".
use super::engine::{self, Config, Live, Shared, Stage};
use super::{graph, history, net, words};
use std::cell::{Cell, RefCell};
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_gui::gui::*;

const START: usize = IDOK as usize;
const CLOSE: usize = 3;
const CLEAR: usize = 4;
const NOTICE: usize = 10;
const GRAPH: usize = 11;
const STATUS: usize = 12;
const LIST: usize = 13;
const METERED_LINE: usize = 14;
const SS_NOPREFIX: u32 = 0x80;

/// One test under way.
struct Job {
    shared: Arc<Shared>,
    /// Set after the result was written.
    finished: Arc<AtomicBool>,
    written: Arc<AtomicBool>,
}

thread_local! {
    static JOB: RefCell<Option<Job>> = const { RefCell::new(None) };
    static METERED: Cell<bool> = const { Cell::new(false) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

/// Puts what is known on the screen.
fn show(h: HWND) {
    let status = graph::SHOWN.with_borrow(words::status);
    if text(item(h, STATUS)) != status {
        set_text(item(h, STATUS), &status);
    }
    unsafe { InvalidateRect(item(h, GRAPH), std::ptr::null(), 0) };
    let label = if JOB.with_borrow(Option::is_some) { words::cancel() } else { words::start() };
    if text(item(h, START)) != label {
        set_text(item(h, START), label);
    }
}

fn date(unix: u64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    let ticks = unix.saturating_mul(10_000_000).saturating_add(116_444_736_000_000_000);
    let time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
    if unsafe { FileTimeToSystemTime(&time, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 } {
        return String::new();
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute)
}

/// The past results, the newest first.
fn fill(h: HWND) {
    let list = item(h, LIST);
    clear(list);
    let all = history::load();
    for e in all.iter().rev() {
        let [ping, jitter, down, up] = [e.ping, e.jitter, e.down, e.up].map(words::number);
        row(list, &[&date(e.time), &e.adapter, &ping, &jitter, &down, &up]);
    }
    unsafe { EnableWindow(item(h, CLEAR), (!all.is_empty()) as i32) };
}

fn start(h: HWND) {
    if METERED.get() && !confirm(h, words::metered_ask()) {
        return;
    }
    let job = Job { shared: Arc::default(), finished: Arc::default(), written: Arc::default() };
    engine::begin(&job.shared);
    let (shared, finished, written) = (job.shared.clone(), job.finished.clone(), job.written.clone());
    std::thread::spawn(move || {
        let config = Config::default();
        let adapter = net::adapter();
        let mut ok = true;
        if engine::run(&config, &shared) == Stage::Done && !shared.cancel.load(Relaxed) {
            let l = shared.live().clone();
            let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            ok = history::add(history::Entry { time, ping: l.ping.unwrap_or(0.0), jitter: l.jitter.unwrap_or(0.0), down: l.down_result.unwrap_or(0.0), up: l.up_result.unwrap_or(0.0), adapter });
        }
        written.store(ok, Relaxed);
        finished.store(true, Relaxed);
    });
    graph::SHOWN.set(job.shared.live().clone());
    JOB.set(Some(job));
    unsafe { SetTimer(h, 1, 200, None) };
    show(h);
}

/// Ends the test now, as the window sees it; its threads follow with their next piece.
fn stop(h: HWND) {
    let Some(job) = JOB.take() else { return };
    job.shared.cancel.store(true, Relaxed);
    graph::SHOWN.with_borrow_mut(|l| l.stage = Stage::Cancelled);
    unsafe { KillTimer(h, 1) };
    show(h);
}

fn tick(h: HWND) {
    let Some((live, finished, written)) = JOB.with_borrow(|j| j.as_ref().map(|j| {
        let finished = j.finished.load(Relaxed); // before the numbers: they are then the last ones
        (j.shared.live().clone(), finished, j.written.load(Relaxed))
    })) else { return };
    graph::SHOWN.set(live);
    if finished {
        JOB.set(None);
        unsafe { KillTimer(h, 1) };
        fill(h);
    }
    show(h);
    if finished && !written {
        info(h, words::not_written());
    }
}

fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let gap = px(10);
    let width = cx - gap * 2;
    // the text control wraps a little sooner than the measure: ask for a narrower line
    let height = |s: &str| crate::ui::measure(h, s, width - px(16)).1 + px(4);
    let notice_h = height(words::notice());
    place(item(h, NOTICE), gap, gap, width, notice_h);
    let mut y = gap + notice_h;
    if METERED.get() {
        let line = height(words::metered());
        place(item(h, METERED_LINE), gap, y, width, line);
        y += line;
    }
    y += gap;
    let low = cy - gap - px(30);
    let graph_h = ((low - y) * 58 / 100).max(px(150));
    place(item(h, GRAPH), gap, y, width, graph_h);
    y += graph_h + px(4);
    let status_h = px(36);
    place(item(h, STATUS), gap, y, width, status_h);
    y += status_h;
    place(item(h, LIST), gap, y, width, low - y - gap);
    // the network's name takes what the numbers leave
    send(item(h, LIST), LVM_SETCOLUMNWIDTH, 1, (width - px(520)).max(px(90)) as isize);
    let button = |label: &str| (crate::ui::measure(h, label, 0).0 + px(32)).max(px(100));
    let start = button(words::start()).max(button(words::cancel()));
    place(item(h, START), gap, low, start, px(30));
    place(item(h, CLEAR), gap * 2 + start, low, button(words::clear()), px(30));
    place(item(h, CLOSE), cx - gap - button(words::close()), low, button(words::close()), px(30));
}

fn create(h: HWND) {
    graph::register();
    ctl(h, "STATIC", words::notice(), SS_NOPREFIX, 0, NOTICE);
    if METERED.get() {
        ctl(h, "STATIC", words::metered(), SS_NOPREFIX, 0, METERED_LINE);
    }
    ctl(h, graph::CLASS, "", 0, 0, GRAPH);
    ctl(h, "STATIC", "", SS_NOPREFIX, 0, STATUS);
    ctl(h, "BUTTON", words::start(), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, START);
    let [ping, jitter, down, up] = words::names();
    let [when, network] = words::when_and_where();
    list(h, LIST, &[(when, 130), (network, 140), (ping, 80), (jitter, 80), (down, 90), (up, 90)]);
    ctl(h, "BUTTON", words::clear(), WS_TABSTOP, 0, CLEAR);
    ctl(h, "BUTTON", words::close(), WS_TABSTOP, 0, CLOSE);
    fill(h);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE if !item(h, CLOSE).is_null() => layout(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(640), y: px(500) } },
        WM_TIMER => tick(h),
        WM_COMMAND => match wp & 0xffff {
            START if JOB.with_borrow(Option::is_some) => stop(h),
            START => start(h),
            // Esc: the running test first, the window after that
            id if id == IDCANCEL as usize && JOB.with_borrow(Option::is_some) => stop(h),
            id if id == CLOSE || id == IDCANCEL as usize => OPEN.set(false),
            CLEAR => {
                if confirm(h, words::clear_ask()) {
                    if !history::clear() {
                        info(h, words::not_written());
                    }
                    fill(h);
                }
            }
            _ => {}
        },
        WM_CLOSE => OPEN.set(false),
        WM_DESTROY => stop(h),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

/// The window with its controls, not yet shown.
fn make(metered: bool) -> HWND {
    METERED.set(metered);
    graph::SHOWN.set(Live::default());
    let h = window("winrust-network-speed", words::title(), 720, 640, proc, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0);
    winrust_gui::theme::attach(h);
    layout(h);
    h
}

pub fn open(owner: HWND) {
    if OPEN.replace(true) {
        return;
    }
    let h = make(net::metered());
    unsafe {
        EnableWindow(owner, 0);
        SetWindowLongPtrW(h, GWLP_HWNDPARENT, owner as isize);
        winrust_gui::anim::open(h);
        ShowWindow(h, SW_SHOW);
        SetFocus(item(h, START));
        let mut m: MSG = std::mem::zeroed();
        let mut quit = false;
        while OPEN.get() {
            if !winrust_common::msg::next(&mut m) {
                quit = true;
                break;
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        OPEN.set(false);
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
        if quit {
            PostQuitMessage(m.wParam as i32);
        }
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;

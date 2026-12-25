//! A capture after 3, 5 or 10 seconds, for menus and tooltips: opening the overlay closes them. The overlay goes away, a
//! small countdown that never takes the focus stands at the top of the screen, and the screen is copied when it is over.
use super::*;
use windows_sys::Win32::{Graphics::Dwm::DwmSetWindowAttribute, UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}};

const SECONDS: [u32; 3] = [3, 5, 10];
const TICK: usize = 1;
const ESC: i32 = 1;

struct Count {
    until: Instant,
    shown: u32,
    dpi: i32,
    hotkey: bool, // Esc is ours; else the keyboard is asked on every tick
    done: bool,   // it ran to its end, nobody cancelled
}

thread_local! {
    static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static COUNT: RefCell<Option<Count>> = const { RefCell::new(None) };
}

/// What the next overlay takes over from the one that asked for the delay.
pub(super) struct Again {
    pub(super) secs: u32,
    pub(super) video: bool,
    mode: Mode,
    sel: Option<Rect>,
    marks: (Vec<Stroke>, Vec<Stroke>),
    screen: (i32, i32, i32, i32),
}

impl Again {
    pub(super) fn asked(s: &mut St) -> Option<Self> {
        let secs = ASKED.take();
        (secs > 0).then(|| Self {
            secs,
            video: s.video,
            mode: s.mode,
            sel: s.sel,
            marks: (std::mem::take(&mut s.strokes), std::mem::take(&mut s.undone)),
            screen: (s.vx, s.vy, s.w, s.h),
        })
    }

    /// The same area with its marks over the new picture. After a change of the displays it could be anywhere: only the mode stays then.
    pub(super) fn restore(self, s: &mut St) {
        s.mode = self.mode;
        s.sel = None;
        if self.screen == (s.vx, s.vy, s.w, s.h) {
            s.sel = self.sel;
            (s.strokes, s.undone) = self.marks;
        } else if s.mode == Mode::Full {
            s.sel = Some(actions::full_rect(s));
        }
        s.sel_bar_at = s.sel.map(|_| Instant::now());
    }
}

/// The button of the top bar, or D: how long to wait. The overlay closes on a choice and `run_with_key` goes on from there.
pub(super) unsafe fn menu(hw: HWND) {
    let Some((x, y)) = ST.with_borrow(|slot| {
        let s = slot.as_ref().filter(|s| s.drag.is_none() && s.active_stroke.is_none())?;
        let r = ui::top_rect(&s.top_bar, TopAction::Delay)?;
        Some((r.left + s.vx, r.bottom + s.vy + (4.0 * s.scale).round() as i32))
    }) else { return };
    let m = CreatePopupMenu();
    for n in SECONDS {
        let label = tf!("&{n} секунд", "&{n} seconds", ja: "&{n} 秒", pt: "&{n} segundos", zh: "&{n} 秒", cs: "&{n} sekund", es: "&{n} segundos", de: "&{n} Sekunden", fr: "&{n} secondes", tr: "&{n} saniye", tw: "&{n} 秒", ko: "&{n}초", uk: "&{n} секунд");
        let label = if n == 3 { t!("&3 секунды", "&3 seconds", ja: "&3 秒", pt: "&3 segundos", zh: "&3 秒", cs: "&3 sekundy", es: "&3 segundos", de: "&3 Sekunden", fr: "&3 secondes", tr: "&3 saniye", tw: "&3 秒", ko: "&3초", uk: "&3 секунди").to_string() } else { label };
        AppendMenuW(m, MF_STRING, n as usize, crate::wide(&label).as_ptr());
    }
    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, hw, null());
    DestroyMenu(m);
    if id > 0 && IsWindow(hw) != 0 {
        ASKED.set(id as u32);
        DestroyWindow(hw);
    }
}

/// Seconds to show: it says 1 until the very end.
fn left(until: Instant, now: Instant) -> u32 {
    until.saturating_duration_since(now).as_millis().div_ceil(1000) as u32
}

/// False when it was cancelled (Esc, or a click on it). Its window is gone from the screen on return.
pub(super) unsafe fn count_down(secs: u32) -> bool {
    let hi = GetModuleHandleW(null());
    let cls = crate::wide("WinRustClipWait");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: cls.as_ptr(), ..zeroed() });
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(mon, &mut mi);
    let (mut dpi, mut dy) = (96, 96);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
    let dpi = dpi.max(96) as i32;
    let (w, h) = (210 * dpi / 96, 44 * dpi / 96);
    let (x, y) = ((mi.rcMonitor.left + mi.rcMonitor.right - w) / 2, mi.rcMonitor.top + 14 * dpi / 96);
    let hw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.as_ptr(), null(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), hi, null());
    if hw.is_null() {
        return false;
    }
    let until = Instant::now() + std::time::Duration::from_secs(secs as u64);
    // a registered Esc does not reach the program in front: its menu stays open
    let hotkey = RegisterHotKey(hw, ESC, MOD_NOREPEAT, VK_ESCAPE as u32) != 0;
    COUNT.set(Some(Count { until, shown: secs, dpi, hotkey, done: false }));
    GetAsyncKeyState(VK_ESCAPE as i32); // forget an Esc from before
    let round: i32 = if crate::style().square() { 1 } else { 2 };
    DwmSetWindowAttribute(hw, 33, (&round as *const i32).cast(), 4); // DWMWA_WINDOW_CORNER_PREFERENCE (Windows 11)
    SetWindowDisplayAffinity(hw, WDA_EXCLUDEFROMCAPTURE); // a screenshot by another key does not show it either
    ShowWindow(hw, SW_SHOWNOACTIVATE);
    SetTimer(hw, TICK, 50, None);
    let mut m: MSG = zeroed();
    while winrust_common::msg::next(&mut m) {
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    // two frames: the first may have been composed before the window went
    DwmFlush();
    DwmFlush();
    COUNT.take().is_some_and(|c| c.done)
}

unsafe fn tick(hw: HWND) {
    let mut over = false;
    COUNT.with_borrow_mut(|slot| {
        let Some(c) = slot else { return };
        let n = left(c.until, Instant::now());
        if !c.hotkey && GetAsyncKeyState(VK_ESCAPE as i32) != 0 {
            over = true;
        } else if n == 0 {
            c.done = true;
            over = true;
        } else if n != c.shown {
            c.shown = n;
            InvalidateRect(hw, null(), 0);
        }
    });
    if over {
        DestroyWindow(hw);
    }
}

unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hw, &mut ps);
    let mut r: RECT = zeroed();
    GetClientRect(hw, &mut r);
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, r.right, r.bottom));
    let old = SelectObject(dc, bmp);
    let (n, dpi) = COUNT.with_borrow(|c| c.as_ref().map_or((0, 96), |c| (c.shown, c.dpi)));
    let p = pal();
    let bg = CreateSolidBrush(p.bg);
    FillRect(dc, &r, bg);
    DeleteObject(bg);
    SetBkMode(dc, TRANSPARENT as i32);
    let hint = t!("Esc — отмена", "Esc to cancel", ja: "Esc でキャンセル", pt: "Esc para cancelar", zh: "按 Esc 取消", cs: "Esc – zrušit", es: "Esc para cancelar", de: "Esc zum Abbrechen", fr: "Échap pour annuler", tr: "İptal: Esc", tw: "按 Esc 取消", ko: "Esc: 취소", uk: "Esc — скасувати");
    let split = 58 * dpi / 96;
    for (text, size, weight, color, area, flags) in [
        (n.to_string(), 24, 600, p.accent, RECT { right: split, ..r }, DT_CENTER),
        (hint.to_string(), 13, 400, p.text, RECT { left: split, ..r }, DT_LEFT | DT_END_ELLIPSIS),
    ] {
        let font = CreateFontW(-size * dpi / 96, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, crate::wide(ui_face()).as_ptr());
        let prev = SelectObject(dc, font);
        SetTextColor(dc, color);
        let mut area = area;
        DrawTextW(dc, crate::wide(&text).as_ptr(), -1, &mut area, flags | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, prev);
        DeleteObject(font);
    }
    BitBlt(wdc, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hw, &ps);
}

unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => { paint(hw); 0 }
        WM_TIMER => { tick(hw); 0 }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_HOTKEY | WM_LBUTTONUP | WM_RBUTTONUP => { DestroyWindow(hw); 0 }
        WM_DESTROY => {
            KillTimer(hw, TICK);
            UnregisterHotKey(hw, ESC);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_countdown_says_one_until_the_end() {
        let now = Instant::now();
        assert_eq!(left(now + Duration::from_secs(3), now), 3);
        assert_eq!(left(now + Duration::from_millis(2001), now), 3);
        assert_eq!(left(now + Duration::from_millis(1), now), 1);
        assert_eq!((left(now, now), left(now, now + Duration::from_secs(9))), (0, 0));
    }

    /// It ends by itself and never becomes the active window, or the menu it is for would close. Shows a window: not part of the check.
    #[test]
    #[ignore]
    fn the_countdown_runs_out_without_taking_the_focus() {
        unsafe {
            let begin = Instant::now();
            let active = GetForegroundWindow();
            assert!(count_down(1));
            assert!(begin.elapsed() >= Duration::from_secs(1));
            assert_eq!(GetForegroundWindow(), active);
        }
    }
}

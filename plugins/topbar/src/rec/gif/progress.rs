//! The small window at the bottom of the screen while a GIF is made: how far it is, and Cancel.
use super::*;

pub(super) const OVER: u32 = WM_APP + 1; // the worker is done

#[derive(Clone, Copy)]
struct Look {
    dpi: i32,
    cancel: RECT,
    hot: bool,
}

thread_local! {
    static LOOK: Cell<Look> = const { Cell::new(Look { dpi: 96, cancel: RECT { left: 0, top: 0, right: 0, bottom: 0 }, hot: false }) };
}

fn cancel_text() -> &'static str {
    t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소", uk: "Скасувати")
}

fn state_text(part: i64, stopping: bool) -> String {
    if stopping {
        return t!("Отмена…", "Cancelling…", ja: "キャンセル中…", pt: "Cancelando…", zh: "正在取消…", cs: "Rušení…", es: "Cancelando…", de: "Wird abgebrochen…", fr: "Annulation…", tr: "İptal ediliyor…", tw: "正在取消…", ko: "취소 중…", uk: "Скасування…").to_string();
    }
    let making = t!("Создание GIF", "Making the GIF", ja: "GIF を作成中", pt: "Criando o GIF", zh: "正在生成 GIF", cs: "Vytváření GIFu", es: "Creando el GIF", de: "GIF wird erstellt", fr: "Création du GIF", tr: "GIF oluşturuluyor", tw: "正在建立 GIF", ko: "GIF 만드는 중", uk: "Створення GIF");
    if part < 0 { format!("{making}…") } else { format!("{making} · {part}%") }
}

unsafe fn font(dpi: i32) -> HFONT {
    CreateFontW(-13 * dpi / 96, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr())
}

/// At the bottom of the monitor with the pointer, above where the bar's notices come up. It takes no focus.
pub(super) unsafe fn open() -> HWND {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(mon, &mut mi);
    let (mut dpi, mut dy) = (96u32, 96u32);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
    let dpi = dpi.max(96) as i32;
    let px = |v: i32| v * dpi / 96;

    let scr = GetDC(null_mut());
    let f = font(dpi);
    let old = SelectObject(scr, f);
    let width = |s: &str| {
        let (text, mut size) = (wide(s), SIZE { cx: 0, cy: 0 });
        GetTextExtentPoint32W(scr, text.as_ptr(), text.len() as i32 - 1, &mut size);
        size.cx
    };
    let (state, button) = (width(&state_text(100, false)).max(width(&state_text(0, true))), width(cancel_text()) + px(24));
    SelectObject(scr, old);
    DeleteObject(f);
    ReleaseDC(null_mut(), scr);
    let (w, h) = (px(14) + state + px(14) + button + px(6), px(40));
    LOOK.set(Look { dpi, cancel: RECT { left: w - px(6) - button, top: px(6), right: w - px(6), bottom: h - px(6) }, hot: false });

    let (cls, hi) = (wide("WinRustGif"), GetModuleHandleW(null()));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: cls.as_ptr(), ..zeroed() });
    let (x, y) = ((mi.rcWork.left + mi.rcWork.right - w) / 2, mi.rcWork.bottom - h - px(84));
    let hw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.as_ptr(), null(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), hi, null());
    if !hw.is_null() {
        let round: i32 = if style().square() { 1 } else { 2 };
        DwmSetWindowAttribute(hw, 33, &round as *const _ as *const _, 4); // DWMWA_WINDOW_CORNER_PREFERENCE (Windows 11)
        SetWindowDisplayAffinity(hw, WDA_EXCLUDEFROMCAPTURE);
        ShowWindow(hw, SW_SHOWNOACTIVATE);
        SetTimer(hw, 1, 200, None);
    }
    hw
}

unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hw, &mut ps);
    let mut c: RECT = zeroed();
    GetClientRect(hw, &mut c);
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, c.right, c.bottom));
    let old = SelectObject(dc, bmp);
    let (look, part, stopping, p) = (LOOK.get(), PART.load(Relaxed), CANCEL.load(Relaxed), pal());
    let px = |v: i32| v * look.dpi / 96;
    let bar = |r: RECT, color: u32| {
        let br = CreateSolidBrush(color);
        FillRect(dc, &r, br);
        DeleteObject(br);
    };
    bar(c, p.bg);
    bar(RECT { left: 0, top: c.bottom - px(3), right: (c.right as i64 * part.max(0) / 100) as i32, bottom: c.bottom }, p.accent);
    let f = font(look.dpi);
    let of = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, p.text);
    let one = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    let mut tr = RECT { left: px(14), ..c };
    DrawTextW(dc, wide(&state_text(part, stopping)).as_ptr(), -1, &mut tr, one);
    if !stopping {
        let mut b = look.cancel;
        let rad = if style().square() { 0 } else { px(6) };
        mac::fill_round(dc, b.left as f32, b.top as f32, (b.right - b.left) as f32, (b.bottom - b.top) as f32, rad as f32, if look.hot { p.active } else { p.hover }, 1.0);
        DrawTextW(dc, wide(cancel_text()).as_ptr(), -1, &mut b, one | DT_CENTER);
    }
    SelectObject(dc, of);
    DeleteObject(f);
    BitBlt(wdc, 0, 0, c.right, c.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hw, &ps);
}

fn on_cancel(lp: LPARAM) -> bool {
    let (x, y, r) = ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32, LOOK.get().cancel);
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

unsafe fn set_hot(hw: HWND, hot: bool) {
    let look = LOOK.get();
    if look.hot != hot {
        LOOK.set(Look { hot, ..look });
        InvalidateRect(hw, null(), 0);
    }
}

unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(hw),
        WM_TIMER => {
            InvalidateRect(hw, null(), 0);
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            set_hot(hw, on_cancel(lp));
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        WM_MOUSELEAVE => set_hot(hw, false),
        WM_LBUTTONUP if on_cancel(lp) => {
            CANCEL.store(true, Relaxed);
            InvalidateRect(hw, null(), 0);
        }
        OVER => {
            DestroyWindow(hw);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hw, msg, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows the window for a moment, so it needs a desktop.
    #[test]
    #[ignore]
    fn the_window_says_how_far_it_is_and_cancels() {
        unsafe {
            assert!(state_text(42, false).ends_with("· 42%") && !state_text(-1, false).contains('%'));
            let front = GetForegroundWindow();
            CANCEL.store(false, Relaxed);
            PART.store(42, Relaxed);
            let hw = open();
            assert!(!hw.is_null());
            assert_eq!(GetForegroundWindow(), front);
            UpdateWindow(hw);
            thread::sleep(Duration::from_millis(1500));
            let r = LOOK.get().cancel;
            let at = |x: i32, y: i32| (x | y << 16) as LPARAM;
            SendMessageW(hw, WM_LBUTTONUP, 0, at(r.left - 5, r.top + 5));
            assert!(!CANCEL.load(Relaxed), "beside the button");
            SendMessageW(hw, WM_LBUTTONUP, 0, at(r.left + 5, r.top + 5));
            assert!(CANCEL.load(Relaxed));
            UpdateWindow(hw);
            thread::sleep(Duration::from_millis(700));
            SendMessageW(hw, OVER, 0, 0);
            assert_eq!(IsWindow(hw), 0);
            CANCEL.store(false, Relaxed);
        }
    }
}

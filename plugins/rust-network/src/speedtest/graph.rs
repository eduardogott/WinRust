//! The four numbers and the two curves, painted by hand.
use super::engine::{Live, Stage};
use super::words;
use std::cell::RefCell;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::pal;
use winrust_gui::{anim::mix, draw, gui::*, theme};

pub const CLASS: &str = "winrust-speed-graph";
/// 0x00BBGGRR, readable on dark and light.
const DOWN: u32 = 0x00E0_8A2F;
const UP: u32 = 0x0030_A040;

thread_local!(pub static SHOWN: RefCell<Live> = RefCell::new(Live::default()));

/// The top of the scale: 1, 2 or 5 times a power of ten, not below the highest sample.
pub fn top(highest: f64) -> f64 {
    let highest = highest.clamp(1.0, 1e9);
    let unit = 10f64.powf(highest.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|f| f * unit).find(|&v| v >= highest).unwrap_or(10.0 * unit)
}

fn curve(dc: HDC, area: &RECT, samples: &[(f64, f64)], seconds: f64, high: f64, colour: u32) {
    let (cx, cy) = ((area.right - area.left) as f64, (area.bottom - area.top) as f64);
    let points: Vec<POINT> = samples.iter().map(|&(t, v)| POINT {
        x: area.left + ((t / seconds).clamp(0.0, 1.0) * cx) as i32,
        y: area.bottom - ((v / high).clamp(0.0, 1.0) * cy) as i32,
    }).collect();
    unsafe {
        let pen = CreatePen(PS_SOLID, px(2), colour);
        let old = SelectObject(dc, pen);
        Polyline(dc, points.as_ptr(), points.len() as i32);
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}

fn paint(dc: HDC, r: RECT, live: &Live) {
    let p = pal();
    draw::fill(dc, &r, p.bg);
    let soft = mix(p.bg, p.text, 0.6);
    let (small, big) = (draw::Font::new(theme::ui_face(), 9, 400), draw::Font::new(theme::ui_face(), 20, 600));
    let latest = |s: &[(f64, f64)], stage: Stage| (live.stage == stage).then(|| s.last().map(|x| x.1)).flatten();
    let values = [live.ping, live.jitter, live.down_result.or_else(|| latest(&live.down, Stage::Down)), live.up_result.or_else(|| latest(&live.up, Stage::Up))];
    let units = [words::ms(), words::ms(), words::mbit(), words::mbit()];
    let width = (r.right - r.left) / 4;
    for (i, name) in words::names().into_iter().enumerate() {
        let x = r.left + width * i as i32;
        let line = |top: i32, bottom: i32| RECT { left: x + px(4), top: r.top + px(top), right: x + width - px(4), bottom: r.top + px(bottom) };
        let colour = [p.text, p.text, DOWN, UP][i];
        draw::text(dc, name, line(2, 20), colour, &small, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        draw::text(dc, &values[i].map_or_else(|| "—".into(), words::number), line(20, 54), p.text, &big, DT_LEFT | DT_SINGLELINE);
        draw::text(dc, units[i], line(54, 72), soft, &small, DT_LEFT | DT_SINGLELINE);
    }
    let area = RECT { left: r.left + px(48), top: r.top + px(84), right: r.right - px(6), bottom: r.bottom - px(8) };
    if area.bottom - area.top < px(30) {
        return;
    }
    let high = top(live.down.iter().chain(&live.up).map(|s| s.1).fold(0.0, f64::max));
    for i in 0..=4 {
        let y = area.bottom - (area.bottom - area.top) * i / 4;
        draw::fill(dc, &RECT { left: area.left, top: y, right: area.right, bottom: y + 1 }, mix(p.bg, p.text, 0.12));
        if i % 2 == 0 {
            draw::text(dc, &words::number(high * i as f64 / 4.0), RECT { left: r.left, top: y - px(8), right: area.left - px(6), bottom: y + px(9) }, soft, &small, DT_RIGHT | DT_SINGLELINE);
        }
    }
    let seconds = super::engine::Config::default().seconds;
    curve(dc, &area, &live.down, seconds, high, DOWN);
    curve(dc, &area, &live.up, seconds, high, UP);
}

unsafe extern "system" fn canvas(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => draw::paint(h, |dc, r| SHOWN.with_borrow(|live| paint(dc, r, live))),
        WM_ERASEBKGND => return 1,
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn register() {
    let class = w(CLASS);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(canvas), hInstance: windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_scale_is_round() {
        use super::top;
        assert_eq!([0.0, 1.0, 3.0, 99.0, 100.0, 101.0, 940.0].map(top), [1.0, 1.0, 5.0, 100.0, 100.0, 200.0, 1000.0]);
        assert!(top(f64::INFINITY).is_finite());
    }
}

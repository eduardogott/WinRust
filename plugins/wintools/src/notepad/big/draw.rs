//! Painting of the rows, their numbers and the scroll bars.
use super::super::lines::digits;
use super::super::state::text_font;
use super::*;
use crate::draw::fill;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW};
use winrust_common::{backbuf::BackBuffer, style::{pal, style}};

thread_local!(static BACK: BackBuffer = const { BackBuffer::new() });

pub(super) fn register(class: &str, proc: Proc) {
    let class = w(class);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_IBEAM), style: CS_DBLCLKS, ..std::mem::zeroed() };
        RegisterClassW(&wc); // fails the second time, which is fine
    }
}

/// The measures of the font in use.
pub(super) struct Face {
    pub(super) high: i32,
    pub(super) digit: i32,
}

/// Runs `f` with a device context that has the font.
fn with_font<T>(h: HWND, f: impl FnOnce(HDC, Face) -> T) -> T {
    unsafe {
        let (dc, font) = (GetDC(h), text_font());
        let old = SelectObject(dc, font.0);
        let mut m: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut m);
        let r = f(dc, Face { high: (m.tmHeight + m.tmExternalLeading).max(1), digit: measure(dc, &[b'0' as u16]).last().copied().unwrap_or(1) });
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        r
    }
}

/// Where each character of a painted row ends, in pixels.
fn measure(dc: HDC, s: &[u16]) -> Vec<i32> {
    let mut ends = vec![0i32; s.len()];
    let mut size = SIZE { cx: 0, cy: 0 };
    unsafe { GetTextExtentExPointW(dc, s.as_ptr(), s.len() as i32, 0, null_mut(), ends.as_mut_ptr(), &mut size) };
    ends
}

impl View {
    fn gutter(&self, digit: i32) -> i32 {
        digits(self.index().lines) * digit + px(28)
    }

    /// How many whole rows fit.
    pub(super) fn page(&self) -> usize {
        with_font(self.h(), |_, f| (client(self.h()).1 / f.high).max(1) as usize)
    }

    /// The place under a point of the window.
    pub(super) fn hit(&self, x: i32, y: i32) -> Place {
        with_font(self.h(), |dc, f| {
            let row = (self.top.get() as i64 + i64::from(y.div_euclid(f.high))).clamp(0, self.rows().saturating_sub(1) as i64) as u64;
            let Some(r) = self.read(row, 1).into_iter().next() else { return (row, 0) };
            let (s, at) = text::shown(&text::units(&r.bytes, self.enc));
            let ends = measure(dc, &s);
            let x = x - self.gutter(f.digit) + self.left.get();
            let edge = |i: u32| if i == 0 { 0 } else { ends[i as usize - 1] };
            // the nearer side of the character
            let col = at.windows(2).position(|p| x < (edge(p[0]) + edge(p[1])) / 2).unwrap_or(at.len() - 1);
            (row, col)
        })
    }

    /// Scrolls sideways until the end of the selection is seen, and its beginning when both fit.
    pub(super) fn show_column(&self, from: Place, to: Place) {
        with_font(self.h(), |dc, f| {
            let wide = client(self.h()).0 - self.gutter(f.digit) - px(12);
            let x = |p: Place| {
                let Some(r) = self.read(p.0, 1).into_iter().next() else { return 0 };
                let (s, at) = text::shown(&text::units(&r.bytes, self.enc));
                let i = at[p.1.min(at.len() - 1)] as usize;
                if i == 0 { 0 } else { measure(dc, &s[..i]).last().copied().unwrap_or(0) }
            };
            let (a, b, left) = (x(from), x(to), self.left.get());
            if b < left || b > left + wide || a < left && b - a < wide {
                self.left.set(if b <= wide { 0 } else { (b - wide / 2).min(a.max(b - wide)).max(0) });
            }
        });
    }

    pub(super) fn scroll_bars(&self) {
        let (cx, page) = (client(self.h()).0, self.page());
        let (rows, wide) = (self.rows(), with_font(self.h(), |_, f| cx - self.gutter(f.digit)));
        let bar = |bar, max: i32, page: i32, pos: i32, always: u32| {
            let i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS | always, nMin: 0, nMax: max, nPage: page.max(0) as u32, nPos: pos, nTrackPos: 0 };
            unsafe { SetScrollInfo(self.h(), bar, &i, 1) };
        };
        // the bar counts in 32 bits
        let part = scale(rows);
        bar(SB_VERT, (rows.saturating_sub(1) / part) as i32, page as i32, (self.top.get() / part) as i32, SIF_DISABLENOSCROLL);
        let most = self.wide.get() + px(24);
        bar(SB_HORZ, if most > wide || self.left.get() > 0 { most } else { 0 }, wide, self.left.get(), 0);
    }

    pub(super) fn paint(&self) {
        let (h, p) = (self.h(), pal());
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let dc = unsafe { BeginPaint(h, &mut ps) };
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(h, &mut r) };
        let wide = with_font(h, |_, f| {
            let to = BACK.with(|b| unsafe { b.get(dc, r.right, r.bottom) });
            if to.is_null() {
                return 0;
            }
            let font = text_font();
            let old = unsafe { SelectObject(to, font.0) };
            fill(to, &r, p.bg);
            unsafe { SetBkMode(to, TRANSPARENT as i32) };
            let n = (r.bottom / f.high + 2) as usize;
            let rows = self.read(self.top.get(), n);
            let gutter = self.gutter(f.digit);
            let mut wide = 0;
            for (i, row) in rows.iter().enumerate() {
                wide = wide.max(self.row(to, row, self.top.get() + i as u64, RECT { left: gutter, top: i as i32 * f.high, right: r.right, bottom: (i as i32 + 1) * f.high }));
            }
            // the numbers cover what was scrolled under them
            fill(to, &RECT { right: gutter - px(8), ..r }, p.bg);
            unsafe { SetTextAlign(to, TA_RIGHT) };
            for (i, row) in rows.iter().enumerate().filter(|(_, row)| row.first) {
                out(to, gutter - px(16), i as i32 * f.high, &w(&(row.line + 1).to_string()), p.dim);
            }
            unsafe { SetTextAlign(to, TA_LEFT) };
            fill(to, &RECT { left: gutter - px(9), right: gutter - px(8), ..r }, p.line);
            unsafe {
                SelectObject(to, old);
                BitBlt(dc, 0, 0, r.right, r.bottom, to, 0, 0, SRCCOPY);
            }
            self.seen.replace((self.top.get(), rows));
            wide
        });
        unsafe { EndPaint(h, &ps) };
        if wide > self.wide.get() {
            self.wide.set(wide);
            self.scroll_bars();
        }
    }

    /// One row; returns its width.
    fn row(&self, dc: HDC, row: &Row, n: u64, r: RECT) -> i32 {
        let (s, at) = text::shown(&text::units(&row.bytes, self.enc));
        let ends = measure(dc, &s);
        let x = r.left - self.left.get();
        let edge = |i: u32| if i == 0 { 0 } else { ends[i as usize - 1] };
        out(dc, x, r.top, &s, pal().text);
        if let Some((a, b)) = self.sel.get().map(|(a, b)| (a.min(b), a.max(b))).filter(|(a, b)| a != b && (a.0..=b.0).contains(&n)) {
            let last = at.len() - 1;
            let from = if a.0 == n { edge(at[a.1.min(last)]) } else { 0 };
            // a line end that is selected too shows as a small tail
            let to = if b.0 == n { edge(at[b.1.min(last)]) } else { edge(at[last]) + px(6) };
            let s_r = RECT { left: (x + from).max(r.left), right: (x + to).min(r.right), ..r };
            if s_r.right > s_r.left {
                fill(dc, &s_r, crate::anim::mix(pal().bg, 0x00D7_7800, if style().light() { 0.35 } else { 0.55 }));
                unsafe {
                    let saved = SaveDC(dc);
                    IntersectClipRect(dc, s_r.left, s_r.top, s_r.right, s_r.bottom);
                    out(dc, x, r.top, &s, pal().text);
                    RestoreDC(dc, saved);
                }
            }
        }
        ends.last().copied().unwrap_or(0)
    }
}

/// How many rows one step of the scroll bar is.
pub(super) fn scale(rows: u64) -> u64 {
    rows / (1 << 30) + 1
}

fn out(dc: HDC, x: i32, y: i32, s: &[u16], colour: u32) {
    let s = s.strip_suffix(&[0]).unwrap_or(s);
    unsafe {
        SetTextColor(dc, colour);
        ExtTextOutW(dc, x, y, 0, null(), s.as_ptr(), s.len() as u32, null());
    }
}

//! The other selections and carets, painted over the control after it has painted itself.
use super::*;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::DefSubclassProc;
use winrust_common::style::pal;

/// WM_PAINT: only what the control painted anew gets the marks, or they would grow darker each time.
pub(super) fn over(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        let any = GetUpdateRgn(h, region, 0) > NULLREGION;
        let r = DefSubclassProc(h, WM_PAINT, wp, lp);
        if any {
            let dc = GetDC(h);
            SelectClipRgn(dc, region);
            marks(h, dc);
            SelectClipRgn(dc, null_mut());
            ReleaseDC(h, dc);
        }
        DeleteObject(region);
        r
    }
}

fn place_of(e: HWND, at: u32) -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    send(e, EM_POSFROMCHAR, &mut p as *mut _ as usize, at as isize);
    p
}

/// A colour laid over the text, which stays readable through it.
unsafe fn tint(dc: HDC, r: RECT, colour: u32) {
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, 1, 1);
        let old = SelectObject(mem, bmp);
        SetPixel(mem, 0, 0, colour);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 90, AlphaFormat: 0 };
        AlphaBlend(dc, r.left, r.top, (r.right - r.left).max(0), r.bottom - r.top, mem, 0, 0, 1, 1, blend);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

unsafe fn marks(e: HWND, dc: HDC) {
    let Some(set) = current(e) else { return };
    let high = unsafe {
        let font = text_font();
        let old = SelectObject(dc, font.0);
        let mut m: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut m);
        SelectObject(dc, old);
        m.tmHeight
    };
    let line_start = |l: isize| send(e, EM_LINEINDEX, l as usize, 0);
    let line_of = |at: u32| send(e, EM_EXLINEFROMCHAR, 0, at as isize);
    // only what is on the screen
    let first = line_start(send(e, EM_GETFIRSTVISIBLELINE, 0, 0)).max(0) as u32;
    let (cx, cy) = client(e);
    let corner = POINT { x: cx, y: cy };
    let last = send(e, EM_CHARFROMPOS, 0, &corner as *const _ as isize).max(0) as u32;
    let accent = pal().accent;
    let from = set.list.partition_point(|c| c.range().1 < first);
    for (i, c) in set.list.iter().enumerate().skip(from) {
        let (a, b) = c.range();
        if a > last {
            break;
        }
        // the control shows the main selection itself
        if i == set.main && c.caret >= c.anchor {
            continue;
        }
        if a != b && i != set.main {
            for line in line_of(a.max(first))..=line_of(b.min(last)) {
                let (begin, next) = (line_start(line).max(0) as u32, line_start(line + 1));
                let x = place_of(e, a.max(begin));
                // to the end of the row when the selection goes on in the next
                let goes_on = next >= 0 && b >= next as u32;
                let right = if goes_on { place_of(e, (next as u32).saturating_sub(1).max(begin)).x + px(6) } else { place_of(e, b).x };
                unsafe { tint(dc, RECT { left: x.x, top: x.y, right, bottom: x.y + high }, accent) };
            }
        }
        let p = place_of(e, c.caret);
        unsafe {
            let brush = CreateSolidBrush(accent);
            FillRect(dc, &RECT { left: p.x, top: p.y, right: p.x + px(2), bottom: p.y + high }, brush);
            DeleteObject(brush);
        }
    }
}

//! Paints the two panes with the name and size of each, and the chosen one framed.
use super::{STATE, Shot, view};
use crate::{APP, buttons::{panel, text}, render::{blit_dib, clip_blit}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::GetClientRect};
use winrust_common::style::pal;

fn client(hwnd: HWND) -> (i32, i32) {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    (rc.right, rc.bottom)
}

/// Width and height of one side.
pub(super) fn pane_size(hwnd: HWND) -> (i32, i32) {
    let (w, h) = client(hwnd);
    ((w / 2 - 1).max(1), h.max(1))
}

/// The side under a client point, and the point inside it.
pub(super) fn side_at(hwnd: HWND, (x, y): (i32, i32)) -> (usize, (i32, i32)) {
    let w = client(hwnd).0;
    let side = usize::from(x >= w / 2);
    (side, (x - side as i32 * (w - pane_size(hwnd).0), y))
}

unsafe fn picture(dc: HDC, shot: &Shot, look: view::Look, pane: (i32, i32)) {
    let i = &shot.img;
    let (z, x, y) = view::place(look, (i.w, i.h), pane);
    unsafe {
        if let Some((w, h, px)) = shot.small.as_ref().filter(|s| z * i.w as f64 <= s.0 as f64) {
            let z = z * i.w as f64 / *w as f64;
            if let Some(r) = clip_blit(pane.0, pane.1, *w, *h, x, y, z, z) {
                blit_dib(dc, *w, *h, px, r.dst_x, r.dst_y, r.dst_w, r.dst_h, r.src_x, r.gdi_src_y(*h), r.src_w, r.src_h);
            }
        } else if let Some(r) = clip_blit(pane.0, pane.1, i.w, i.h, x, y, z, z) {
            blit_dib(dc, i.w, i.h, &i.bgra, r.dst_x, r.dst_y, r.dst_w, r.dst_h, r.src_x, r.gdi_src_y(i.h), r.src_w, r.src_h);
        }
    }
}

pub(crate) fn draw(hwnd: HWND, dc: HDC, cw: i32, ch: i32) {
    let pane = pane_size(hwnd);
    let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.font as HFONT));
    let (p, px) = (pal(), |v: i32| v * dpi / 96);
    STATE.with_borrow(|s| {
        let Some(s) = s else { return };
        for (n, side) in s.panes.iter().enumerate() {
            let left = n as i32 * (cw - pane.0);
            unsafe {
                let saved = SaveDC(dc);
                IntersectClipRect(dc, left, 0, left + pane.0, ch);
                SetViewportOrgEx(dc, left, 0, std::ptr::null_mut());
                let about = match &side.shot {
                    Some(shot) => {
                        picture(dc, shot, s.look, pane);
                        format!("  \u{B7}  {} \u{D7} {}{}", shot.img.w, shot.img.h, shot.bytes)
                    }
                    None => {
                        let note = if side.error.is_empty() { "..." } else { &side.error };
                        text(dc, note, RECT { left: 0, top: 0, right: pane.0, bottom: ch }, 0x93_8e_8e, font);
                        String::new()
                    }
                };
                let name = side.path.file_name().unwrap_or_default().to_string_lossy();
                let s_text = format!("{name}{about}");
                let mut m = RECT::default();
                let old = SelectObject(dc, font as _);
                DrawTextW(dc, crate::wide(&s_text).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(dc, old);
                let w = (m.right + px(24)).min(pane.0 - px(16));
                if w > px(24) {
                    let r = RECT { left: (pane.0 - w) / 2, top: ch - m.bottom - px(28), right: (pane.0 + w) / 2, bottom: ch - px(12) };
                    panel(dc, r, px(10), |dc| {
                        let old = SelectObject(dc, font as _);
                        SetBkMode(dc, TRANSPARENT as _);
                        SetTextColor(dc, p.text);
                        let mut inner = RECT { left: r.left + px(12), right: r.right - px(12), ..r };
                        DrawTextW(dc, crate::wide(&s_text).as_ptr(), -1, &mut inner, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_PATH_ELLIPSIS);
                        SelectObject(dc, old);
                    });
                }
                SetViewportOrgEx(dc, 0, 0, std::ptr::null_mut());
                RestoreDC(dc, saved);
                if n == s.active {
                    let b = CreateSolidBrush(p.accent);
                    let r = RECT { left, top: 0, right: left + pane.0, bottom: ch };
                    for i in 0..px(2).max(1) {
                        FrameRect(dc, &RECT { left: r.left + i, top: r.top + i, right: r.right - i, bottom: r.bottom - i }, b);
                    }
                    DeleteObject(b as _);
                }
            }
        }
    });
}

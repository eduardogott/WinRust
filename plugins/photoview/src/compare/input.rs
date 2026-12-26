//! Keys and mouse while two pictures are shown.
use super::{FIT, Look, STATE, active, paint, run, view};
use crate::keys::{KeyAction, key_action};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{InvalidateRect, ScreenToClient},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::shortcuts::{current_mods, snapshot};

/// Sees every message before the others; Some = it was for the comparison.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !active() {
        return None;
    }
    let p = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
    let repaint = || unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    // zoom or move at a client point, with the picture of the side under it
    let over = |p: (i32, i32), f: &dyn Fn(Look, (i32, i32), (i32, i32), (i32, i32)) -> Look| {
        let pane = paint::pane_size(hwnd);
        STATE.with_borrow_mut(|s| {
            let Some(s) = s else { return };
            let (side, inside) = paint::side_at(hwnd, p);
            if let Some(shot) = &s.panes[side].shot {
                s.look = f(s.look, inside, (shot.img.w, shot.img.h), pane);
            }
        });
        repaint();
    };
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mods = current_mods();
            let act = match key_action(&snapshot(), wp as u32, mods, false) {
                Some(a) => Some(a),
                None if wp == VK_TAB as usize => Some(KeyAction::Side),
                None if wp == b'S' as usize && mods == 0 => Some(KeyAction::Swap),
                None => None,
            };
            match act {
                Some(KeyAction::Delete | KeyAction::Compare | KeyAction::Menu) if lp & (1 << 30) != 0 => {} // held down
                Some(a) => {
                    run(hwnd, a);
                }
                None if msg == WM_SYSKEYDOWN => return Some(unsafe { DefWindowProcW(hwnd, msg, wp, lp) }),
                None => {}
            }
            Some(0)
        }
        WM_MOUSEWHEEL => {
            let mut at = POINT { x: p.0, y: p.1 };
            unsafe { ScreenToClient(hwnd, &mut at) };
            let k = crate::render::wheel_zoom_factor((wp >> 16) as i16);
            over((at.x, at.y), &|l, inside, size, pane| view::zoomed(l, k, inside, size, pane));
            Some(0)
        }
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(hwnd) };
            let side = paint::side_at(hwnd, p).0;
            STATE.with_borrow_mut(|s| if let Some(s) = s {
                (s.active, s.drag) = (side, Some(p));
            });
            repaint();
            Some(0)
        }
        WM_MOUSEMOVE => {
            let from = STATE.with_borrow_mut(|s| s.as_mut().and_then(|s| s.drag.as_mut().map(|d| std::mem::replace(d, p))));
            if let Some(from) = from {
                over(p, &|l, _, size, pane| view::dragged(l, (p.0 - from.0, p.1 - from.1), size, pane));
            }
            Some(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            STATE.with_borrow_mut(|s| if let Some(s) = s { s.drag = None });
            if msg == WM_LBUTTONUP {
                unsafe { ReleaseCapture() };
            }
            Some(0)
        }
        WM_LBUTTONDBLCLK => {
            over(p, &|l, inside, size, pane| if l.zoom > 1.0 { FIT } else { view::zoomed(l, view::one_to_one(size, pane), inside, size, pane) });
            Some(0)
        }
        _ => None,
    }
}


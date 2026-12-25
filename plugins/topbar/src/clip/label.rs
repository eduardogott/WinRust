//! The text tool: typing a label right on the picture, with an IME too. The finished label is a `Stroke::Text` like any
//! other mark; until then it lives here, and only the overlay shows it.
use super::*;
use super::label_text::{Go, Line, from_utf16, unit};
use windows_sys::Win32::UI::Input::Ime::*;

#[derive(Default)]
struct Label {
    start: (i32, i32),
    line: Line,
    preedit: String, // what the IME has not confirmed yet
    cursor: usize,   // in it, UTF-16
    high: Option<u16>,
}

thread_local! {
    static EDIT: RefCell<Option<Label>> = const { RefCell::new(None) };
}

/// The label as it is on screen now, in overlay coordinates.
struct View {
    at: (i32, i32),
    size: (i32, i32),
    line: i32,           // height of one
    caret: (i32, i32),
    text: String,
    under: Option<RECT>, // the line below the unconfirmed input
}

/// Text that would leave the selection moves left and up instead, as long as it fits.
fn keep_in(start: (i32, i32), size: (i32, i32), sel: Rect, margin: i32) -> (i32, i32) {
    (start.0.min(sel.right - size.0 - margin).max(sel.left), start.1.min(sel.bottom - size.1).max(sel.top))
}

unsafe fn view(s: &St) -> Option<View> {
    let sel = s.sel?;
    EDIT.with_borrow(|slot| {
        let l = slot.as_ref()?;
        let (text, input) = l.line.shown(&l.preedit);
        let m = marks::Ruler::new(s.scale);
        let size = m.size(&text);
        let at = keep_in(l.start, size, sel, (4.0 * s.scale).round() as i32);
        let place = |i: usize| {
            let (x, line) = m.place(&text, i);
            (at.0 + x, at.1 + line * m.line)
        };
        let caret = place(input.start + from_utf16(&l.preedit, l.cursor));
        let (a, b) = (place(input.start), place(input.end));
        let under = (!input.is_empty()).then_some(RECT { left: a.0, top: a.1 + m.line - 1, right: b.0, bottom: a.1 + m.line });
        Some(View { at, size, line: m.line, caret, text, under })
    })
}

pub(super) fn editing() -> bool {
    EDIT.with_borrow(Option::is_some)
}

pub(super) fn reset() {
    EDIT.set(None);
}

pub(super) unsafe fn begin(hw: HWND, pt: (i32, i32)) {
    let Some(scale) = ST.with_borrow(|s| s.as_ref().map(|s| s.scale)) else { return };
    let half = marks::Ruler::new(scale).line / 2;
    EDIT.set(Some(Label { start: (pt.0, pt.1 - half), ..Default::default() }));
    CreateCaret(hw, null_mut(), 1, half * 2); // never shown: IMEs and screen readers look for it
    changed(hw);
}

/// The label looks different: repaint it and tell the IME where its window goes. No borrow may be held here.
unsafe fn changed(hw: HWND) {
    let Some((v, sel)) = ST.with_borrow(|s| s.as_ref().and_then(|s| Some((view(s)?, s.sel?)))) else { return };
    InvalidateRect(hw, &to_win_rect(sel), 0);
    let pt = POINT { x: v.caret.0, y: v.caret.1 };
    SetCaretPos(pt.x, pt.y);
    let ctx = ImmGetContext(hw);
    if !ctx.is_null() {
        let area = RECT { left: pt.x, top: pt.y, right: pt.x + 1, bottom: pt.y + v.line };
        ImmSetCompositionWindow(ctx, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: pt, rcArea: area });
        ImmSetCandidateWindow(ctx, &CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: pt, rcArea: area });
        ImmReleaseContext(hw, ctx);
    }
}

unsafe fn end_input(hw: HWND, how: u32) {
    if EDIT.with_borrow(|l| l.as_ref().is_none_or(|l| l.preedit.is_empty())) {
        return;
    }
    let ctx = ImmGetContext(hw);
    if !ctx.is_null() {
        ImmNotifyIME(ctx, NI_COMPOSITIONSTR, how, 0); // its answer comes back through `message` before this returns
        ImmReleaseContext(hw, ctx);
    }
}

/// Makes a mark of what was typed. False when there was nothing to keep.
pub(super) unsafe fn commit(hw: HWND) -> bool {
    if !editing() {
        return false;
    }
    end_input(hw, CPS_COMPLETE);
    EDIT.with_borrow_mut(|l| if let Some(l) = l { l.preedit.clear() });
    let kept = ST.with_borrow_mut(|slot| {
        let Some(s) = slot.as_mut() else { return false };
        let Some(v) = view(s).filter(|v| !v.text.trim().is_empty()) else { return false };
        s.undone.clear();
        s.strokes.push(Stroke::Text(v.at, v.text));
        true
    });
    close(hw);
    kept
}

unsafe fn close(hw: HWND) {
    reset();
    DestroyCaret();
    InvalidateRect(hw, null(), 0); // Undo may join the bar
}

/// A click while a label is typed: in it, it sets the caret; elsewhere it ends the label. True: that was all of it.
pub(super) unsafe fn click(hw: HWND, pt: (i32, i32)) -> bool {
    let inside = ST.with_borrow(|slot| {
        let s = slot.as_ref()?;
        let v = view(s)?;
        let pad = (6.0 * s.scale).round() as i32;
        let area = Rect { left: v.at.0 - pad, top: v.at.1, right: v.at.0 + v.size.0 + pad, bottom: v.at.1 + v.size.1 };
        (v.size.0 > 0 && area.contains(pt)).then(|| marks::Ruler::new(s.scale).hit(&v.text, (pt.0 - v.at.0, pt.1 - v.at.1)))
    });
    let Some(at) = inside else { return commit(hw) };
    if EDIT.with_borrow(|l| l.as_ref().is_some_and(|l| !l.preedit.is_empty())) {
        end_input(hw, CPS_COMPLETE); // the text may be another one now: the caret stays behind the input
    } else {
        EDIT.with_borrow_mut(|l| if let Some(l) = l { l.line.caret = at });
    }
    changed(hw);
    true
}

/// WM_KEYDOWN while a label is typed. False: the overlay takes the key, after the label became a mark.
pub(super) unsafe fn key(hw: HWND, key: u16, ctrl: bool, shift: bool, alt: bool) -> bool {
    if !editing() {
        return false;
    }
    if ctrl && !alt && matches!(key, VK_C | VK_S | VK_T | VK_Y | VK_Z) {
        commit(hw);
        return false;
    }
    match key {
        VK_ESCAPE => {
            end_input(hw, CPS_CANCEL);
            close(hw);
            return true;
        }
        VK_RETURN if !shift => {
            commit(hw);
            return true;
        }
        _ => {}
    }
    // asked before the label is borrowed: another program may have to render the clipboard first
    let pasted = if key == VK_V && ctrl && !alt || key == VK_INSERT && shift { crate::hist::get_text_capped(hw, 8192) } else { None };
    EDIT.with_borrow_mut(|slot| {
        let Some(l) = slot else { return };
        let line = &mut l.line;
        match key {
            VK_RETURN => line.insert("\n"),
            VK_BACK => line.back(ctrl),
            VK_DELETE if !shift => line.delete(),
            VK_LEFT => line.go(Go::Left),
            VK_RIGHT => line.go(Go::Right),
            VK_UP => line.go(Go::Up),
            VK_DOWN => line.go(Go::Down),
            VK_HOME => line.go(Go::Home),
            VK_END => line.go(Go::End),
            _ => if let Some(s) = pasted { line.paste(&s) },
        }
    });
    changed(hw);
    true
}

/// The keyboard's other messages while a label is typed.
pub(super) unsafe fn message(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !editing() {
        return None;
    }
    match msg {
        WM_CHAR => EDIT.with_borrow_mut(|slot| {
            let Some(l) = slot else { return };
            if let Some(c) = unit(&mut l.high, wp as u16) {
                l.line.insert(c.encode_utf8(&mut [0; 4]));
            }
        }),
        WM_SETFOCUS => {
            CreateCaret(hw, null_mut(), 1, 16);
        }
        WM_KILLFOCUS => {
            DestroyCaret();
            EDIT.with_borrow_mut(|l| if let Some(l) = l { l.preedit.clear() });
        }
        WM_IME_SETCONTEXT => return Some(DefWindowProcW(hw, msg, wp, lp & !(ISC_SHOWUICOMPOSITIONWINDOW as isize))),
        WM_IME_STARTCOMPOSITION => {}
        WM_IME_ENDCOMPOSITION => EDIT.with_borrow_mut(|l| if let Some(l) = l { l.preedit.clear() }),
        WM_IME_COMPOSITION => {
            let ctx = ImmGetContext(hw);
            if ctx.is_null() {
                return None;
            }
            let flags = lp as u32;
            let result = if flags & GCS_RESULTSTR != 0 { crate::fly::ime::read(ctx, GCS_RESULTSTR) } else { None };
            let preedit = if flags & (GCS_COMPSTR | GCS_CURSORPOS | GCS_COMPATTR | GCS_COMPCLAUSE) != 0 { crate::fly::ime::read(ctx, GCS_COMPSTR) } else { None };
            let cursor = ImmGetCompositionStringW(ctx, GCS_CURSORPOS, null_mut(), 0);
            ImmReleaseContext(hw, ctx);
            if flags & GCS_RESULTSTR != 0 && result.is_none() {
                return None; // the default way: it comes as WM_CHAR
            }
            EDIT.with_borrow_mut(|slot| {
                let Some(l) = slot else { return };
                l.line.insert(&result.unwrap_or_default());
                l.preedit = preedit.unwrap_or_default();
                l.cursor = usize::try_from(cursor).unwrap_or(usize::MAX);
            });
        }
        _ => return None,
    }
    changed(hw);
    Some(0)
}

/// On the picture, cut off at the selection as the finished mark is.
pub(super) unsafe fn paint(dc: HDC, s: &St) {
    let Some(v) = view(s) else { return };
    marks::text(dc, v.at, &v.text, s.scale);
    let br = CreateSolidBrush(pal().accent);
    let px = |n: f32| (n * s.scale).round() as i32;
    let pad = px(4.0);
    FrameRect(dc, &RECT { left: v.at.0 - pad, top: v.at.1 - 1, right: v.at.0 + v.size.0.max(px(12.0)) + pad, bottom: v.at.1 + v.size.1 + 1 }, br);
    FillRect(dc, &RECT { left: v.caret.0, top: v.caret.1 + 2, right: v.caret.0 + px(2.0).max(1), bottom: v.caret.1 + v.line - 2 }, br);
    if let Some(r) = v.under {
        FillRect(dc, &r, br);
    }
    DeleteObject(br);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_moves_in_from_the_edges_while_it_fits() {
        let sel = Rect { left: 100, top: 50, right: 500, bottom: 250 };
        assert_eq!(keep_in((200, 100), (80, 24), sel, 4), (200, 100));
        assert_eq!(keep_in((480, 240), (80, 24), sel, 4), (416, 226));
        assert_eq!(keep_in((90, 40), (80, 24), sel, 4), (100, 50));
        assert_eq!(keep_in((480, 100), (900, 24), sel, 4), (100, 100)); // too long for it: its beginning shows
    }
}

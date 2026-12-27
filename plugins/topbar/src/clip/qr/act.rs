//! The card under the mouse and the keys: Tab next code, Q copy, O open a web address. Nothing happens by itself.
use super::*;
use super::card::Do;
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

/// UTF-16 text, and for a password the marks that keep it out of clipboard histories.
unsafe fn set_clipboard(hw: HWND, text: &str, secret: bool) -> bool {
    unsafe fn put(format: u32, bytes: &[u8]) -> bool {
        let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if g.is_null() { return false; }
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() { GlobalFree(g); return false; }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        GlobalUnlock(g);
        let ok = !SetClipboardData(format, g as _).is_null(); // the clipboard owns the memory from here on
        if !ok { GlobalFree(g); }
        ok
    }
    let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    if OpenClipboard(hw) == 0 { return false; }
    EmptyClipboard();
    if secret {
        for name in ["ExcludeClipboardContentFromMonitorProcessing", "CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
            put(RegisterClipboardFormatW(crate::wide(name).as_ptr()), &0u32.to_le_bytes());
        }
    }
    let ok = put(13, &wide); // CF_UNICODETEXT
    CloseClipboard();
    ok
}

/// What a button copies.
fn copied(code: &Code, what: Do) -> Option<(String, bool)> {
    match (&code.content, what) {
        (Content::Wifi { password, .. }, Do::Password) => Some((content::copyable(password), true)),
        (Content::Wifi { name, .. }, Do::Name) => Some((content::copyable(name), false)),
        (Content::Wifi { .. }, _) | (_, Do::Password | Do::Name | Do::Open | Do::Close) => None,
        (_, Do::Copy) => Some((content::copyable(&code.text), false)),
    }
}

unsafe fn run(hw: HWND, what: Do) {
    let index = VIEW.with_borrow(|v| v.card.as_ref().and_then(|c| c.buttons.iter().position(|b| b.0 == what)));
    let Some(index) = index else { return };
    match what {
        Do::Close => VIEW.with_borrow_mut(|v| { v.closed = true; v.hover = None; }),
        Do::Open => {
            let url = VIEW.with_borrow(|v| match v.codes.get(v.current).map(|c| &c.content) {
                Some(Content::Link { url, .. }) => Some(url.clone()),
                _ => None,
            });
            let Some(url) = url else { return };
            // while the overlay is still in front, so that the browser may come forward
            if winrust_common::launch::web_page(&url) {
                DestroyWindow(hw);
                return;
            }
            let failed = t!("Не открылось", "Could not open", ja: "開けません", pt: "Falha ao abrir", zh: "无法打开", cs: "Nelze otevřít", es: "No se abrió", de: "Fehlgeschlagen", fr: "Échec", tr: "Açılamadı", tw: "無法開啟", ko: "열기 실패", uk: "Не відкрилося");
            VIEW.with_borrow_mut(|v| v.said = Some((index, failed)));
        }
        _ => {
            let Some((text, secret)) = VIEW.with_borrow(|v| v.codes.get(v.current).and_then(|c| copied(c, what))) else { return };
            let word = if set_clipboard(hw, &text, secret) {
                card::copied_word()
            } else {
                t!("Не вышло", "Failed", ja: "失敗", pt: "Falhou", zh: "失败", cs: "Selhalo", es: "Error", de: "Fehler", fr: "Échec", tr: "Başarısız", tw: "失敗", ko: "실패", uk: "Не вдалося")
            };
            VIEW.with_borrow_mut(|v| v.said = Some((index, word)));
        }
    }
    InvalidateRect(hw, null(), 0);
}

unsafe fn show(hw: HWND, index: usize) {
    VIEW.with_borrow_mut(|v| {
        v.current = index;
        v.closed = false;
        v.said = None;
        v.hover = None;
    });
    InvalidateRect(hw, null(), 0);
}

/// A press on the card or on a code's number; true when it was one, and no selection starts there.
pub(in crate::clip) unsafe fn click(hw: HWND, pt: (i32, i32)) -> bool {
    let (badge, on_card, button) = VIEW.with_borrow(|v| (
        v.badges.iter().position(|r| r.contains(pt)),
        v.card.as_ref().is_some_and(|c| c.bar.contains(pt)),
        v.card.as_ref().and_then(|c| c.buttons.iter().find(|b| b.1.contains(pt)).map(|b| b.0)),
    ));
    if let Some(what) = button {
        run(hw, what);
    } else if on_card {
    } else if let Some(i) = badge {
        show(hw, i);
    } else {
        return false;
    }
    true
}

/// After the overlay's own mouse move: an arrow or a hand over the card instead of the cross.
pub(in crate::clip) unsafe fn hover(hw: HWND, pt: (i32, i32)) {
    let (over, button, changed, bar) = VIEW.with_borrow_mut(|v| {
        let badge = v.badges.iter().any(|r| r.contains(pt));
        let button = v.card.as_ref().and_then(|c| c.buttons.iter().position(|b| b.1.contains(pt)));
        let over = badge || v.card.as_ref().is_some_and(|c| c.bar.contains(pt));
        let changed = v.hover != button;
        v.hover = button;
        (over, button.is_some() || badge, changed, v.card.as_ref().map(|c| c.bar))
    });
    if over {
        let cursor = if button { IDC_HAND } else { IDC_ARROW };
        ST.with_borrow_mut(|slot| if let Some(s) = slot.as_mut().filter(|s| s.drag.is_none()) { s.cursor = cursor; });
        set_pointer(cursor);
    }
    if let Some(bar) = bar.filter(|_| changed) {
        InvalidateRect(hw, &to_win_rect(bar), 0);
    }
}

/// Tab, Q and O, without modifiers and only while there is a code.
pub(in crate::clip) unsafe fn key(hw: HWND, key: u16) -> bool {
    let (count, current, open) = VIEW.with_borrow(|v| (v.codes.len(), v.current, v.card.is_some()));
    if count == 0 || ST.with_borrow(|s| s.as_ref().is_some_and(|s| s.video)) { return false; }
    match key {
        VK_TAB => {
            let closed = VIEW.with_borrow(|v| v.closed);
            show(hw, if closed { current } else { (current + 1) % count });
        }
        VK_Q if open => {
            // Wi-Fi: the password, or the name of an open network
            match VIEW.with_borrow(|v| v.card.as_ref().and_then(|c| c.buttons.first().map(|b| b.0))) {
                Some(Do::Open) => run(hw, Do::Copy),
                Some(first) => run(hw, first),
                None => {}
            }
        }
        VK_O if open => run(hw, Do::Open),
        _ => return false,
    }
    true
}

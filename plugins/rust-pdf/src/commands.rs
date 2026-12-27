//! What each command does.
use crate::marks::{self, Tool};
use crate::state::*;
use crate::texts::{self, *};
use crate::{board, busy, files, ocr, print, reader, scanner, search, sheet, wnd};
use pdf_core::desk::{Span, Spot};
use std::collections::BTreeSet;
use winrust_common::t;
use winrust_gui::gui::*;

/// Commands from menus, buttons and keys. Without a document only those that make one.
pub fn command(id: usize) {
    if search::takes(id) {
        return;
    }
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let empty = with(|a| a.pages().is_empty()).unwrap_or(true);
    if empty && !matches!(id, OPEN | ADD | SCAN | EXIT | CONTENTS | NIGHT | UNDO | REDO) {
        return;
    }
    match id {
        OPEN => files::ask_open(),
        ADD => files::ask_add(),
        SCAN => scanner::show(),
        SAVE if shift => files::save_as(),
        SAVE => files::save(|| {}),
        SAVE_AS => files::save_as(),
        SMALL => files::smaller(),
        LOCK => files::lock(),
        PRINT => print::print(),
        EXIT => _ = unsafe { PostMessageW(main_h(), WM_CLOSE, 0, 0) },
        UNDO | REDO => {
            if with(|a| if id == UNDO { a.doc.undo() } else { a.doc.redo() }) == Some(true) {
                changed();
            }
        }
        COPY => copy(),
        ALL => all(),
        DELETE => {
            if !marks::delete_held() && with(|a| a.sorting) == Some(true) {
                take_out();
            }
        }
        FIND => search::focus(),
        NEXT => search::step(!shift),
        BEFORE => search::step(false),
        SELECT => marks::set_tool(Tool::Select),
        HAND => marks::set_tool(Tool::Hand),
        HIGHLIGHT => marks::set_tool(Tool::Highlight),
        PEN => marks::set_tool(Tool::Pen),
        LETTERS => marks::set_tool(Tool::Text),
        BLACK => marks::set_tool(Tool::Black),
        WRITE => marks::write(),
        BOARD => board::show(!with(|a| a.sorting).unwrap_or(false)),
        RIGHT if shift => turn(-1),
        RIGHT => turn(1),
        LEFT => turn(-1),
        TAKE_OUT => take_out(),
        EXTRACT => files::extract(),
        SPLIT => files::split(),
        READ => ocr::read(),
        BIGGER | SMALLER => sheet::zoom_step(id == BIGGER, with(|a| (a.wide / 2, a.high / 2)).unwrap_or_default()),
        REAL => sheet::zoom(real(), with(|a| (a.wide / 2, a.high / 2)).unwrap_or_default()),
        WIDE => sheet::fit(Fit::Width),
        WHOLE => sheet::fit(Fit::Page),
        CONTENTS => {
            with(|a| { a.options.contents = !a.options.contents; a.options.save(); });
            wnd::layout(main_h());
            fresh();
        }
        NIGHT => {
            with(|a| { a.options.night = !a.options.night; a.options.save(); });
            fresh();
        }
        GO => go(),
        _ => {}
    }
}

/// Esc: ends what is most in the way.
pub fn escape() {
    if busy::stop() {
        return;
    }
    let left = with(|a| {
        a.notice.clear();
        if a.drag.take().is_some() || a.held.take().is_some() || a.span.take().is_some() {
            return false;
        }
        if std::mem::replace(&mut a.tool, Tool::Select) != Tool::Select {
            return false;
        }
        a.sorting
    });
    if left == Some(true) {
        board::show(false);
    }
    fresh();
}

fn turn(by: i32) {
    with(|a| {
        let which = a.meant();
        a.doc.turn(&which, by);
    });
    changed();
}

fn take_out() {
    let which = with(|a| a.meant()).unwrap_or_default();
    if which.is_empty() {
        return;
    }
    if with(|a| a.pages().len() == which.len()) == Some(true) {
        return say(t!("Хотя бы одна страница должна остаться", "At least one page has to stay", ja: "少なくとも 1 ページは残す必要があります", pt: "Pelo menos uma página precisa ficar", zh: "至少要保留一页", es: "Debe quedar al menos una página", de: "Mindestens eine Seite muss bleiben", fr: "Il doit rester au moins une page", tr: "En az bir sayfa kalmalı", tw: "至少要保留一頁", uk: "Має лишитися принаймні одна сторінка", ko: "페이지가 하나 이상 남아 있어야 합니다"));
    }
    with(|a| {
        a.doc.delete(&which);
        // the next page is chosen: Del again takes that one
        let next = which.first().copied().unwrap_or(0).min(a.pages().len() - 1);
        a.chosen = BTreeSet::from([next]);
        a.first = next;
    });
    changed();
}

fn all() {
    with(|a| {
        let n = a.pages().len();
        if a.sorting {
            a.chosen = (0..n).collect();
        } else {
            a.span = Some(Span::new(Spot { page: 0, at: 0 }, Spot { page: n - 1, at: usize::MAX }));
        }
    });
    fresh();
}

fn copy() {
    if let Some(s) = reader::selected() {
        let done = copy_text(&s);
        say(if done { t!("Скопировано", "Copied", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", uk: "Скопійовано", ko: "복사됨") } else { t!("Буфер обмена занят другой программой", "Another program is using the clipboard", ja: "クリップボードは別のプログラムが使用中です", pt: "Outro programa está usando a área de transferência", zh: "剪贴板正被其他程序使用", es: "Otro programa está usando el portapapeles", de: "Ein anderes Programm benutzt die Zwischenablage", fr: "Un autre programme utilise le presse-papiers", tr: "Panoyu başka bir program kullanıyor", tw: "剪貼簿正由其他程式使用", uk: "Буфер обміну зайнятий іншою програмою", ko: "다른 프로그램이 클립보드를 사용 중입니다") });
    }
}

fn copy_text(s: &str) -> bool {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let s = w(s);
    unsafe {
        let mut n = 0;
        while OpenClipboard(main_h()) == 0 {
            n += 1;
            if n > 10 {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, s.len() * 2);
        let p = if g.is_null() { std::ptr::null_mut() } else { GlobalLock(g) as *mut u16 };
        let mut done = false;
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len());
            GlobalUnlock(g);
            done = !SetClipboardData(13, g).is_null(); // CF_UNICODETEXT; Windows owns it then
        }
        if !done && !g.is_null() {
            GlobalFree(g);
        }
        CloseClipboard();
        done
    }
}

fn go() {
    let now = with(|a| a.page() + 1).unwrap_or(1);
    let Some(n) = prompt(main_h(), texts::name(GO).0.trim_end_matches('…'), &now.to_string()).and_then(|s| s.trim().parse::<usize>().ok()) else { return };
    with(|a| a.go_to(n.clamp(1, a.pages().len()) - 1, 0.0));
    sheet::scroll_bars();
    fresh();
}

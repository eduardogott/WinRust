//! The headings of the page: in the pane on the left when a file is open, else as a menu.
use crate::{book, menus, state::*};
use notes_core::inline::spans;
use notes_core::lines::Kind;
use notes_core::shown::show;
use winrust_gui::gui::*;

pub const TIMER: usize = 3;

pub struct Heading { pub level: u8, pub text: String, pub line: usize }

pub fn headings() -> Vec<Heading> {
    with(|a| {
        a.doc.lines().iter().enumerate().filter_map(|(i, l)| {
            let Kind::Head(level) = l.kind else { return None };
            let s = a.doc.line_text(i);
            Some(Heading { level, text: String::from_utf16_lossy(&show(s, 0, &spans(s, &|_| None), None).text), line: i })
        }).collect()
    }).unwrap_or_default()
}

pub fn go(line: usize) {
    with(|a| {
        let Some(at) = a.doc.lines().get(line).map(|l| l.body) else { return };
        a.doc.put(at, false);
        a.view.ready(&a.doc);
        a.view.top = (line, 0.0);
        a.view.scroll(&a.doc, -12.0);
    });
    unsafe { SetFocus(sheet_h()) };
    fresh();
}

/// Some time after the last change.
pub fn soon() {
    if with(|a| !a.book && a.pane()) == Some(true) { unsafe { SetTimer(main_h(), TIMER, 500, None) }; }
}

pub fn fill() {
    unsafe { KillTimer(main_h(), TIMER) };
    if with(|a| a.book || !a.pane()) != Some(false) { return }
    let all = headings();
    let t = with(|a| a.tree).unwrap_or(0) as HWND;
    let same = SHOWN.with_borrow(|s| s.len() == all.len() && s.iter().zip(&all).all(|(a, b)| a.0 == b.level && a.1 == b.text));
    SHOWN.set(all.iter().map(|h| (h.level, h.text.clone(), h.line)).collect());
    if same { return }
    book::quietly(t, || {
        let mut above: Vec<(u8, HTREEITEM)> = vec![(0, TVI_ROOT)];
        let mut nodes = Vec::new();
        for (i, h) in all.iter().enumerate() {
            while above.len() > 1 && above[above.len() - 1].0 >= h.level { above.pop(); }
            let kids = all.get(i + 1).is_some_and(|n| n.level > h.level);
            let n = node(t, above[above.len() - 1].1, if h.text.is_empty() { "—" } else { &h.text }, i as isize, kids);
            above.push((h.level, n));
            nodes.extend(kids.then_some(n));
        }
        for n in nodes { expand(t, n) }
    });
}

thread_local!(static SHOWN: std::cell::RefCell<Vec<(u8, String, usize)>> = const { std::cell::RefCell::new(Vec::new()) });

pub fn chosen(i: usize) {
    // the lines may have moved since: the tree is filled anew first
    fill();
    if let Some(l) = SHOWN.with_borrow(|s| s.get(i).map(|h| h.2)) { go(l) }
}

pub fn ask() {
    let all = headings();
    let names: Vec<String> = all.iter().take(60).map(|h| format!("{}{}", "      ".repeat(h.level as usize - 1), h.text)).collect();
    if let Some(i) = menus::choose(&names) { go(all[i].line) }
}

/// The pane on the left comes or goes.
pub fn toggle() {
    with(|a| {
        let now = !a.pane();
        if a.book { a.options.book_pane = now } else { a.options.file_pane = now }
        a.options.save();
    });
    SHOWN.set(Vec::new());
    crate::wnd::layout(main_h());
    fill();
}

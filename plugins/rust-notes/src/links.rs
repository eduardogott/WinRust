//! Opening what a link leads to, and making links.
use crate::{book, files, outline, state::*, texts};
use notes_core::links::{To, anchor, from_file, to};
use notes_core::store::is_page;
use std::path::Path;
use winrust_gui::gui::*;

pub fn open(u: &str) {
    match with(|a| to(u, a.base())).flatten() {
        Some(To::Web(u)) => _ = winrust_common::launch::url(&u),
        Some(To::Here(h)) => heading(&h),
        Some(To::File(p, h)) => file(&p, h),
        None => say(texts::not_opened()),
    }
}

fn heading(h: &str) {
    let want = anchor(h);
    if let Some(l) = outline::headings().into_iter().find(|x| anchor(&x.text) == want) { outline::go(l.line) }
}

fn file(p: &Path, h: Option<String>) {
    // `../x` as the disk knows it
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let s = p.to_string_lossy().into_owned();
    if winrust_common::launch::is_program(&s) { return say(texts::not_opened()) }
    if !p.exists() { return say(texts::no_file()) }
    if is_page(&p) {
        if with(|a| a.path.as_deref() != Some(p.as_path())) == Some(true) {
            files::open(&p);
            // in a window of its own the file opens at its beginning
            if with(|a| a.path.as_deref() == Some(p.as_path())) != Some(true) { return }
        }
        if let Some(h) = h { heading(&h) }
        return;
    }
    winrust_common::launch::program(&s);
}

pub fn ask() {
    let Some(now) = with(|a| a.open.then(|| a.doc.link().map(|l| l.0))).flatten() else { return };
    let selected = with(|a| a.doc.selected().trim().to_string()).unwrap_or_default();
    let first = now.clone().unwrap_or_else(|| if selected.contains("://") { selected } else { String::new() });
    let Some(u) = prompt(main_h(), texts::ask_link(), &first) else { return };
    let u = u.trim();
    // the name of a page is as good as an address
    let page = with(|a| {
        let low = u.to_lowercase();
        let p = a.folder.all_pages().into_iter().find(|p| p.title.to_lowercase() == low)?;
        Some((p.title.clone(), from_file(&p.path, a.base())))
    }).flatten();
    edit(|d| match page {
        Some((title, u)) => {
            if d.selected().is_empty() && now.is_none() {
                let (at, _) = d.selection();
                d.insert(&title);
                let z = d.caret;
                d.select(at, z);
            }
            d.set_link(&u);
        }
        None => d.set_link(u),
    });
}

/// Ctrl+N with the notebooks makes a page, with a file another window.
pub fn new() {
    if with(|a| a.book) == Some(true) { book::new_page() } else { files::another(&["--markdown"]) }
}

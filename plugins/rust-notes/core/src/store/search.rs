//! Words in all pages.
use super::{Page, load};
use crate::find::{How, around, find};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub title: String,
    /// Where in the text (with `\n` as line ends) the first word stands.
    pub at: (usize, usize),
    pub piece: String,
    /// The word within `piece`.
    pub mark: (usize, usize),
}

/// Pages that hold every word, in their title or their text; those with a word in the title come first. `go`: false ends it.
pub fn search(pages: &[Page], wanted: &str, go: &dyn Fn() -> bool, each: &mut dyn FnMut(Hit)) {
    let words: Vec<&str> = wanted.split_whitespace().collect();
    if words.is_empty() { return }
    let how = How::default();
    let titled = |p: &Page| words.iter().any(|w| !find(&p.title, w, how).is_empty());
    let mut all: Vec<(&Page, bool)> = pages.iter().map(|p| (p, titled(p))).collect();
    all.sort_by_key(|p| !p.1);
    for (p, _) in all {
        if !go() { return }
        let Ok(l) = load(&p.path) else { continue };
        let text = if l.text.contains('\r') { l.text.replace("\r\n", "\n") } else { l.text };
        // the words next to each other are what was meant most likely
        let whole = find(&text, wanted.trim(), how).first().copied();
        let first: Vec<Option<(usize, usize)>> = words.iter().map(|w| find(&text, w, how).first().copied()).collect();
        if !words.iter().zip(&first).all(|(w, f)| f.is_some() || !find(&p.title, w, how).is_empty()) { continue }
        let hit = whole.or_else(|| first.into_iter().flatten().next());
        let (piece, mark) = match hit { Some(h) => around(&text, h), None => (text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(100).collect(), (0, 0)) };
        each(Hit { path: p.path.clone(), title: p.title.clone(), at: hit.unwrap_or((0, 0)), piece, mark });
    }
}

//! The text that is open: the caret, what is selected, changes and their undo. Places are bytes of the text.
mod blocks;
mod keys;
mod marks;
mod walk;

pub use blocks::List;

use crate::lines::{self, Kind, Line};
use std::collections::HashMap;

/// One change: at a place, these letters became those.
#[derive(Clone, Debug)]
struct Edit { at: usize, old: String, new: String }

#[derive(Clone, Debug)]
struct Step { edits: Vec<Edit>, before: (usize, usize), after: (usize, usize), typed: bool, rev: (u64, u64) }

pub struct Doc {
    text: String,
    lines: Vec<Line>,
    refs: HashMap<String, String>,
    pub caret: usize,
    /// The other end of the selection.
    pub anchor: usize,
    undo: Vec<Step>,
    redo: Vec<Step>,
    rev: u64,
    next: u64,
    saved: u64,
    joining: bool,
    /// The text is shown with all its marks, and Enter is just a line end.
    pub source: bool,
}

const MOST_STEPS: usize = 2000;
/// Bytes that undo may hold.
const MOST_UNDO: usize = 64 << 20;

impl Default for Doc {
    fn default() -> Self {
        Doc::new("")
    }
}

impl Doc {
    /// Line ends become `\n`; whoever saves puts them back.
    pub fn new(text: &str) -> Doc {
        let text = plain(text);
        let mut d = Doc { text, lines: Vec::new(), refs: HashMap::new(), caret: 0, anchor: 0, undo: Vec::new(), redo: Vec::new(), rev: 0, next: 1, saved: 0, joining: false, source: false };
        d.read();
        d.caret = d.settle(0, true);
        d.anchor = d.caret;
        d
    }

    fn read(&mut self) {
        self.lines = lines::scan(&self.text);
        self.refs = self.lines.iter().filter(|l| l.kind == Kind::Text).filter_map(|l| crate::inline::reference(&self.text[l.body..l.tail])).collect();
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// A line without its marks.
    pub fn line_text(&self, i: usize) -> &str {
        let l = &self.lines[i];
        &self.text[l.body..l.tail]
    }

    pub fn reference(&self, name: &str) -> Option<String> {
        if self.refs.is_empty() { return None }
        self.refs.get(&name.to_lowercase()).cloned()
    }

    /// A number that is different for every state of the text.
    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn changed(&self) -> bool {
        self.rev != self.saved
    }

    /// `rev`: what was written to the disk; more may have been typed since.
    pub fn is_saved(&mut self, rev: u64) {
        self.saved = rev;
    }

    pub fn line_of(&self, at: usize) -> usize {
        lines::line_at(&self.lines, at)
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected(&self) -> &str {
        let (a, z) = self.selection();
        &self.text[a..z]
    }

    /// Puts the caret, and the selection's other end unless it is kept.
    pub fn put(&mut self, at: usize, keep: bool) {
        let forward = at >= self.caret;
        self.caret = self.settle(at, forward);
        if !keep {
            self.anchor = self.caret;
        }
        self.joining = false;
    }

    pub fn select(&mut self, from: usize, to: usize) {
        self.anchor = self.char_at(from);
        self.caret = self.char_at(to);
        self.joining = false;
    }

    /// The next change does not join the typing before it.
    pub fn pause(&mut self) {
        self.joining = false;
    }

    fn char_at(&self, at: usize) -> usize {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    /// Makes one step of these changes; they are given from the first place to the last and refer to the text as it is now.
    /// `caret` and `anchor` are places in the new text.
    pub fn change(&mut self, edits: &[(usize, usize, &str)], anchor: usize, caret: usize) {
        self.step(edits, anchor, caret, false);
    }

    fn step(&mut self, edits: &[(usize, usize, &str)], anchor: usize, caret: usize, typed: bool) {
        let before = (self.anchor, self.caret);
        let mut done: Vec<Edit> = Vec::with_capacity(edits.len());
        if let [(a, z, new)] = *edits {
            let old = self.text[a..z].to_string();
            self.text.replace_range(a..z, new);
            done.push(Edit { at: a, old, new: new.into() });
        } else {
            // many at once (replace all): written in one go
            let mut out = String::with_capacity(self.text.len());
            let mut from = 0;
            for &(a, z, new) in edits {
                out += &self.text[from..a];
                done.push(Edit { at: out.len(), old: self.text[a..z].into(), new: new.into() });
                out += new;
                from = z;
            }
            out += &self.text[from..];
            self.text = out;
        }
        done.retain(|e| e.old != e.new);
        self.read();
        self.anchor = self.char_at(anchor);
        self.caret = self.char_at(caret);
        if self.caret == self.anchor {
            // what was typed may have become a mark
            self.caret = self.settle(self.caret, true);
            self.anchor = self.caret;
        }
        if done.is_empty() { return }
        let rev = (self.rev, self.next);
        self.rev = self.next;
        self.next += 1;
        self.redo.clear();
        let after = (self.anchor, self.caret);
        let join = typed && self.joining && self.saved != rev.0;
        match self.undo.last_mut() {
            Some(s) if join && s.typed && s.after == before && s.edits.len() == 1 && done.len() == 1 && done[0].old.is_empty() && s.edits[0].at + s.edits[0].new.len() == done[0].at => {
                s.edits[0].new += &done[0].new;
                s.after = after;
                s.rev.1 = rev.1;
            }
            _ => self.undo.push(Step { edits: done, before, after, typed, rev }),
        }
        self.joining = typed;
        let size = |s: &Step| s.edits.iter().map(|e| e.old.len() + e.new.len() + 48).sum::<usize>();
        if self.undo.len() > MOST_STEPS { self.undo.remove(0); }
        let mut all: usize = self.undo.iter().map(size).sum();
        while all > MOST_UNDO && self.undo.len() > 1 {
            all -= size(&self.undo.remove(0));
        }
    }

    pub fn can(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        for e in s.edits.iter().rev() {
            self.text.replace_range(e.at..e.at + e.new.len(), &e.old);
        }
        (self.anchor, self.caret, self.rev, self.joining) = (s.before.0, s.before.1, s.rev.0, false);
        self.redo.push(s);
        self.read();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        for e in &s.edits {
            self.text.replace_range(e.at..e.at + e.old.len(), &e.new);
        }
        (self.anchor, self.caret, self.rev, self.joining) = (s.after.0, s.after.1, s.rev.1, false);
        self.undo.push(s);
        self.read();
        true
    }

    /// Takes over a text from outside (the file was changed by another program). It can be undone.
    pub fn take(&mut self, text: &str) {
        let new = plain(text);
        let same = self.text.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        let caret = if self.caret <= same { self.caret } else { self.caret.min(new.len()) };
        let end = self.text.len();
        self.step(&[(0, end, &new)], caret, caret, false);
        self.saved = self.rev;
    }

    /// Puts `new` in place of the selection, the caret after it.
    pub fn insert(&mut self, new: &str) {
        let (a, z) = self.selection();
        let new = plain(new);
        self.step(&[(a, z, &new)], a + new.len(), a + new.len(), false);
    }

    /// Several places at once, from the first to the last.
    pub fn replace(&mut self, all: &[(usize, usize)], new: &str) {
        let Some(first) = all.first() else { return };
        let edits: Vec<_> = all.iter().map(|&(a, z)| (a, z, new)).collect();
        let at = first.0 + new.len();
        self.step(&edits, at, at, false);
    }

    /// Words and letters without the marks of Markdown.
    pub fn count(&self) -> (usize, usize) {
        let (a, z) = self.selection();
        let (a, z) = if a == z { (0, self.text.len()) } else { (a, z) };
        let mut n = (0, 0);
        for l in &self.lines {
            let (a, z) = (a.max(l.body), z.min(l.tail));
            if a >= z || matches!(l.kind, Kind::Rule | Kind::Under | Kind::TableRule | Kind::Fence | Kind::Meta) { continue }
            let t = &self.text[a..z];
            use unicode_segmentation::UnicodeSegmentation;
            n.0 += t.unicode_words().count();
            n.1 += t.chars().count();
        }
        n
    }
}

/// One kind of line end, and none of the characters no text has.
fn plain(s: &str) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    if s.contains('\0') { s.replace('\0', "\u{FFFD}") } else { s }
}

#[cfg(test)]
mod tests;

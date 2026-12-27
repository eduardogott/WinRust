//! Several selections over one text, with no window calls. Places are UTF-16 units as the text control counts them: a line
//! ends with one `\r`, and nothing may stand between the halves of a surrogate pair. Characters and words: `words.rs`.

use super::words::{next, prev, whole, word_left, word_right};

/// More carets than this are not made.
pub(crate) const MOST: usize = 10_000;

/// One selection; `anchor == caret` is a bare caret. `goal` is the column that Up and Down hold on to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Cursor {
    pub(crate) anchor: u32,
    pub(crate) caret: u32,
    pub(crate) goal: Option<u32>,
}

impl Cursor {
    pub(crate) fn new(anchor: u32, caret: u32) -> Self {
        Self { anchor, caret, goal: None }
    }
    pub(crate) fn range(self) -> (u32, u32) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }
}

/// The cursors in the order of the text, none over another, and which of them the control's own caret is.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Set {
    pub(crate) list: Vec<Cursor>,
    pub(crate) main: usize,
}

impl Set {
    /// `list[main]` stays the main one, also when it is merged with others.
    pub(crate) fn new(list: Vec<Cursor>, main: usize) -> Self {
        let mut order: Vec<(Cursor, bool)> = list.into_iter().enumerate().map(|(i, c)| (c, i == main)).collect();
        order.sort_by_key(|(c, _)| c.range());
        let mut out: Vec<(Cursor, bool)> = Vec::with_capacity(order.len());
        for (c, is_main) in order {
            if let Some((last, last_main)) = out.last_mut() {
                let ((a, b), (x, y)) = (last.range(), c.range());
                // selections that only touch stay two; a bare caret joins what it touches
                if x < b || (x == b && (a == b || x == y)) || (a, b) == (x, y) {
                    let back = if a == b { c.caret < c.anchor } else { last.caret < last.anchor };
                    let (lo, hi) = (a, b.max(y));
                    *last = if back { Cursor::new(hi, lo) } else { Cursor::new(lo, hi) };
                    *last_main |= is_main;
                    continue;
                }
            }
            out.push((c, is_main));
        }
        let main = out.iter().position(|(_, m)| *m).unwrap_or(0);
        Self { list: out.into_iter().map(|(c, _)| c).collect(), main }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    /// The same at every cursor.
    Type(Vec<u16>),
    /// One piece for each cursor, in their order.
    Each(Vec<Vec<u16>>),
    Backspace { word: bool },
    Delete { word: bool },
}

/// One write that does an edit at every cursor: `from..to` becomes `text`, and `after` are the carets then.
#[derive(Debug, PartialEq)]
pub(crate) struct Change {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) text: Vec<u16>,
    pub(crate) after: Set,
}

/// None: nothing changes.
pub(crate) fn apply(text: &[u16], set: &Set, edit: &Edit) -> Option<Change> {
    let mut reached = 0;
    let parts: Vec<(u32, u32, &[u16])> = set.list.iter().enumerate().map(|(i, c)| {
        let (mut a, mut b) = c.range();
        if a == b {
            match *edit {
                Edit::Backspace { word } => a = if word { word_left(text, a) } else { prev(text, a) },
                Edit::Delete { word } => b = if word { word_right(text, b) } else { next(text, b) },
                _ => {}
            }
        }
        // two word deletions may reach into one another
        let a = a.min(text.len() as u32).max(reached);
        let b = b.min(text.len() as u32).max(a);
        reached = b;
        let new: &[u16] = match edit {
            Edit::Type(t) => t,
            Edit::Each(v) => v.get(i).map_or(&[], Vec::as_slice),
            _ => &[],
        };
        (a, b, new)
    }).collect();
    if parts.iter().all(|&(a, b, new)| a == b && new.is_empty()) {
        return None;
    }
    let (from, to) = (parts.first()?.0, parts.last()?.1);
    let mut out = vec![];
    let mut done = from as usize;
    let mut after = Vec::with_capacity(parts.len());
    for (a, b, new) in parts {
        out.extend_from_slice(&text[done..a as usize]);
        out.extend_from_slice(new);
        done = b as usize;
        let caret = from + out.len() as u32;
        after.push(Cursor::new(caret, caret));
    }
    Some(Change { from, to, text: out, after: Set::new(after, set.main) })
}

/// The lines as the window breaks them.
pub(crate) trait Lines {
    fn count(&self) -> u32;
    fn of(&self, at: u32) -> u32;
    /// The first caret place of a line and the last one.
    fn span(&self, line: u32) -> (u32, u32);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Motion {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

/// The place one line up or down in the column `goal`; None at the first or last line.
fn vertical(text: &[u16], lines: &dyn Lines, at: u32, up: bool, goal: u32) -> Option<u32> {
    let line = lines.of(at);
    let to = if up { line.checked_sub(1)? } else { Some(line + 1).filter(|&l| l < lines.count())? };
    let (a, b) = lines.span(to);
    Some(whole(text, a.saturating_add(goal).min(b)))
}

fn column(lines: &dyn Lines, c: Cursor) -> u32 {
    c.goal.unwrap_or_else(|| c.caret.saturating_sub(lines.span(lines.of(c.caret)).0))
}

/// An arrow, Home or End at every cursor. `extend`: Shift is held.
pub(crate) fn motion(text: &[u16], set: &Set, lines: &dyn Lines, m: Motion, word: bool, extend: bool) -> Set {
    let list = set.list.iter().map(|&c| {
        let (a, b) = c.range();
        let mut goal = None;
        let to = match m {
            Motion::Left if a != b && !extend => a,
            Motion::Right if a != b && !extend => b,
            Motion::Left if word => word_left(text, c.caret),
            Motion::Right if word => word_right(text, c.caret),
            Motion::Left => prev(text, c.caret),
            Motion::Right => next(text, c.caret),
            Motion::Home => lines.span(lines.of(c.caret)).0,
            Motion::End => lines.span(lines.of(c.caret)).1,
            Motion::Up | Motion::Down => {
                let col = column(lines, c);
                goal = Some(col);
                vertical(text, lines, c.caret, m == Motion::Up, col).unwrap_or(c.caret)
            }
        };
        Cursor { anchor: if extend { c.anchor } else { to }, caret: to, goal }
    }).collect();
    let moved = Set::new(list, set.main);
    // merging keeps no column
    if matches!(m, Motion::Up | Motion::Down) && moved.list.len() == set.list.len() {
        let goals = set.list.iter().map(|&c| column(lines, c));
        return Set { list: moved.list.iter().zip(goals).map(|(&c, g)| Cursor { goal: Some(g), ..c }).collect(), main: moved.main };
    }
    moved
}

/// A caret above (or below) every cursor, in its column.
pub(crate) fn add_vertical(text: &[u16], set: &Set, lines: &dyn Lines, up: bool) -> Set {
    let mut list = set.list.clone();
    let mut main = set.main;
    for (i, &c) in set.list.iter().enumerate() {
        let col = column(lines, c);
        if let Some(at) = vertical(text, lines, c.caret, up, col).filter(|_| list.len() < MOST) {
            // the new one in the direction of travel becomes the main one, so that it stays in sight
            if (up && i == 0) || (!up && i + 1 == set.list.len()) {
                main = list.len();
            }
            list.push(Cursor { anchor: at, caret: at, goal: Some(col) });
        }
    }
    Set::new(list, main)
}

/// The texts of the selections as one for the clipboard, a line each. Empty when nothing is selected.
pub(crate) fn copied(text: &[u16], set: &Set) -> Vec<u16> {
    let mut out = vec![];
    for c in set.list.iter().filter(|c| c.anchor != c.caret) {
        let (a, b) = c.range();
        if !out.is_empty() {
            out.extend([13, 10]);
        }
        for &u in text.get(a as usize..b as usize).unwrap_or_default() {
            out.push(u);
            if u == 13 {
                out.push(10);
            }
        }
    }
    out
}

/// What pasting `clip` does with `n` cursors: a line each when there are as many lines as cursors.
pub(crate) fn pasted(clip: &[u16], n: usize) -> Edit {
    let mut all = Vec::with_capacity(clip.len());
    let mut after_r = false;
    for &u in clip.iter().take_while(|&&u| u != 0) {
        if u != 10 || !after_r {
            all.push(if u == 10 { 13 } else { u });
        }
        after_r = u == 13;
    }
    let body = all.strip_suffix(&[13]).unwrap_or(&all);
    let lines: Vec<&[u16]> = body.split(|&u| u == 13).collect();
    if n > 1 && lines.len() == n { Edit::Each(lines.into_iter().map(<[u16]>::to_vec).collect()) } else { Edit::Type(all) }
}

#[cfg(test)]
#[path = "ranges_tests.rs"]
mod tests;

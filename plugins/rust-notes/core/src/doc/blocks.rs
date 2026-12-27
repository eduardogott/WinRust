//! Headings, lists, quotes, code and tables: what a whole line is.
use super::Doc;
use crate::lines::{self, Kind, Line, Mark, Side};
use crate::table;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List { Bullet, Number, Task }

impl Doc {
    fn chosen(&self) -> std::ops::RangeInclusive<usize> {
        let (a, z) = self.selection();
        self.line_of(a)..=self.line_of(z)
    }

    /// 0 makes plain text of it.
    pub fn heading(&mut self, level: u8) {
        let mut edits = Vec::new();
        for i in self.chosen() {
            let l = self.lines[i];
            if l.kind.plain() || l.kind.table() || matches!(l.kind, Kind::Rule | Kind::Under) || (l.kind == Kind::Blank && self.chosen().count() > 1) { continue }
            let from = if matches!(l.kind, Kind::Head(_)) { l.at + self.text[l.at..l.body].find('#').unwrap_or(l.body - l.at) } else { l.body };
            let new = if level == 0 { String::new() } else { "#".repeat(level as usize) + " " };
            edits.push((from, l.body, new));
            if l.tail < l.end && matches!(l.kind, Kind::Head(_)) { edits.push((l.tail, l.end, String::new())) }
            // one with a line of `===` below it
            if let Some(u) = self.lines.get(i + 1).filter(|u| u.kind == Kind::Under) { edits.push((l.end, u.end, String::new())) }
        }
        self.apply_after(edits);
    }

    /// Like `apply`, but the caret at the end of an insertion goes behind it.
    fn apply_after(&mut self, edits: Vec<(usize, usize, String)>) {
        self.apply(edits);
        (self.anchor, self.caret) = if self.anchor <= self.caret { (self.settle(self.anchor, true), self.settle(self.caret, false)) } else { (self.settle(self.anchor, false), self.settle(self.caret, true)) };
    }

    pub fn list(&mut self, want: List) {
        let is = |m: Mark| matches!((m, want), (Mark::Bullet, List::Bullet) | (Mark::Number(_), List::Number) | (Mark::Task(..), List::Task));
        let lines: Vec<Line> = self.chosen().map(|i| self.lines[i]).filter(|l| !l.kind.plain() && !l.kind.table() && !matches!(l.kind, Kind::Rule | Kind::Under)).collect();
        let lines: Vec<Line> = if lines.len() > 1 { lines.into_iter().filter(|l| l.kind != Kind::Blank).collect() } else { lines };
        let off = !lines.is_empty() && lines.iter().all(|l| is(l.mark));
        let mut edits = Vec::new();
        for (n, l) in lines.iter().enumerate() {
            let from = if l.mark == Mark::None { l.body } else { l.mark_at };
            let from = if matches!(l.kind, Kind::Head(_)) && l.mark == Mark::None { l.at + self.text[l.at..l.body].find('#').unwrap_or(0) } else { from };
            let new = if off { String::new() } else { match want { List::Bullet => "- ".into(), List::Number => format!("{}. ", n + 1), List::Task => "- [ ] ".into() } };
            edits.push((from, l.body, new));
        }
        self.apply_after(edits);
        if want == List::Number && !off { self.number() }
    }

    pub fn quote(&mut self) {
        let r = self.chosen();
        let off = r.clone().all(|i| self.lines[i].quote > 0);
        let mut edits = Vec::new();
        for i in r {
            let l = self.lines[i];
            if off {
                let t = &self.text[l.at..l.end];
                let a = t.find('>').unwrap_or(0);
                let n = 1 + (t.as_bytes().get(a + 1) == Some(&b' ')) as usize;
                edits.push((l.at + a, l.at + a + n, String::new()));
            } else {
                edits.push((l.at, l.at, "> ".into()));
            }
        }
        self.apply_after(edits);
    }

    /// Ticks the task of a line, or takes the tick away. The caret stays where it is.
    pub fn tick(&mut self, line: usize) {
        let Some(Mark::Task(on, at)) = self.lines.get(line).map(|l| l.mark) else { return };
        let (a, c) = (self.anchor, self.caret);
        self.change(&[(at + 1, at + 2, if on { " " } else { "x" })], a, c);
    }

    /// Lines of their own: a rule, a block of code around what is selected, a table.
    fn own(&mut self, new: &str, caret: usize) {
        let (a, z) = self.selection();
        let (f, l) = (self.lines[self.line_of(a)], self.lines[self.line_of(z)]);
        let (from, to) = if a == z { if f.body >= f.tail { (f.at, f.end) } else { (f.end, f.end) } } else { (f.at, l.end) };
        let first = self.line_of(from);
        let mut head = String::new();
        if from == f.end && from != f.at { head += "\n\n" } else if first > 0 && self.lines[first - 1].kind != Kind::Blank { head += "\n" }
        let tail = if to == self.text.len() { "\n" } else if self.lines.get(self.line_of(to) + 1).is_some_and(|n| n.kind != Kind::Blank) { "\n" } else { "" };
        let at = from + head.len() + caret;
        let new = format!("{head}{new}{tail}");
        self.change(&[(from, to, &new)], at, at);
    }

    pub fn rule(&mut self) {
        self.own("---\n", 4);
    }

    pub fn code_block(&mut self) {
        let (a, z) = self.selection();
        let l = self.lines[self.line_of(a)];
        if matches!(l.kind, Kind::Code | Kind::Fence) && !self.source {
            // take the fences away
            let ends: Vec<_> = self.lines.iter().enumerate().filter(|(_, x)| x.kind == Kind::Fence && x.group == l.group).map(|(_, x)| (x.at, (x.end + 1).min(self.text.len()), String::new())).collect();
            return self.apply(ends);
        }
        let (f, e) = (self.lines[self.line_of(a)], self.lines[self.line_of(z)]);
        let t = if a == z { String::new() } else { self.text[f.at..e.end].to_string() };
        let most = t.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(most.max(2) + 1);
        self.own(&format!("{fence}\n{t}\n{fence}"), fence.len() + 1);
    }

    pub fn table(&mut self, columns: usize, rows: usize) {
        let (new, at) = table::empty(columns.clamp(1, 20), rows.clamp(1, 100));
        self.own(&new, at);
    }

    /// The table the caret is in: its first and last line, and the caret's row (without the line of dashes) and column.
    pub fn in_table(&self) -> Option<(usize, usize, usize, usize)> {
        let i = self.line_of(self.caret);
        let l = self.lines[i];
        if !l.kind.table() || self.source { return None }
        let last = i + self.lines[i..].iter().take_while(|x| x.kind.table() && x.group == l.group).count() - 1;
        let col = lines::cells(&self.text[l.body..l.tail]).iter().position(|c| self.caret <= l.body + c.1).unwrap_or(0);
        Some((l.group, last, if i > l.group { i - l.group - 1 } else { 0 }, col))
    }

    /// Reads the table, lets `f` change it and writes it back with its columns below each other.
    pub fn edit_table(&mut self, f: impl FnOnce(&mut table::Table, &mut (usize, usize))) {
        let Some((first, last, row, col)) = self.in_table() else { return };
        let (from, to) = (self.lines[first].at, self.lines[last].end);
        let rows: Vec<&str> = self.lines[first..=last].iter().map(|l| &self.text[l.body..l.tail]).collect();
        let Some(mut t) = table::Table::read(&rows) else { return };
        let lead = self.text[self.lines[first].at..self.lines[first].body].to_string();
        let lead = if self.lines[first].mark == Mark::None { lead.clone() } else { " ".repeat(lead.chars().count()) };
        let mut at = (row, col);
        f(&mut t, &mut at);
        if t.rows.is_empty() || t.sides.is_empty() {
            return self.change(&[(from, to, "")], from, from);
        }
        let (new, caret) = t.write(&lead, at);
        // the first line keeps its own mark, if it had one
        let new = format!("{}{}", &self.text[from..self.lines[first].body], &new[lead.len()..]);
        self.change(&[(from, to, &new)], from + caret, from + caret);
    }

    pub(super) fn row_below(&mut self) {
        self.edit_table(|t, at| {
            t.rows.insert(at.0 + 1, vec![String::new(); t.sides.len()]);
            *at = (at.0 + 1, 0);
        });
    }

    pub(super) fn cell_beside(&mut self, forward: bool) {
        let Some((first, last, row, col)) = self.in_table() else { return };
        let columns = lines::cells(&self.text[self.lines[first].body..self.lines[first].tail]).len();
        let rows = last - first;
        if forward && row + 1 == rows && col + 1 >= columns { return self.row_below() }
        let (row, col) = if forward { if col + 1 < columns { (row, col + 1) } else { (row + 1, 0) } } else if col > 0 { (row, col - 1) } else if row > 0 { (row - 1, columns - 1) } else { return };
        let l = self.lines[if row == 0 { first } else { first + row + 1 }];
        if let Some(c) = lines::cells(&self.text[l.body..l.tail]).get(col) {
            self.select(l.body + c.0, l.body + c.1);
        } else {
            // a row that is short of cells gets them
            self.edit_table(|_, at| *at = (row, col));
        }
    }

    pub fn column_side(&mut self, side: Side) {
        self.edit_table(|t, at| t.sides[at.1] = side);
    }

    /// Moves the chosen lines over the one above or below.
    pub fn shift(&mut self, down: bool) {
        let r = self.chosen();
        let (i, k) = (*r.start(), *r.end());
        if if down { k + 1 >= self.lines.len() } else { i == 0 } { return }
        let (a, z) = (self.lines[i].at, self.lines[k].end);
        let this = self.text[a..z].to_string();
        let (from, to, new, by) = if down {
            let n = self.lines[k + 1];
            let other = &self.text[n.at..n.end];
            (a, n.end, format!("{other}\n{this}"), other.len() as isize + 1)
        } else {
            let p = self.lines[i - 1];
            let other = &self.text[p.at..p.end];
            (p.at, z, format!("{this}\n{other}"), -(other.len() as isize) - 1)
        };
        let to_new = |at: usize| (at as isize + by) as usize;
        let (x, y) = (to_new(self.anchor), to_new(self.caret));
        self.change(&[(from, to, &new)], x, y);
        self.number();
    }
}

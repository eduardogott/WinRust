//! What typing, Enter, Backspace, Delete and Tab do.
use super::Doc;
use crate::lines::{Kind, Line, Mark};

impl Doc {
    /// The marks a new line after this one begins with: of its quote and its list.
    fn prefix(&self, l: &Line, next: bool) -> String {
        let mut s: String = self.text[l.at..l.body.max(l.at)].into();
        if l.mark == Mark::None { return if matches!(l.kind, Kind::Head(_)) { s.trim_end_matches(['#', ' ']).into() } else { s } }
        s.truncate(l.mark_at - l.at);
        if !next {
            let n = l.body - l.mark_at;
            return s + &" ".repeat(n);
        }
        let mark = &self.text[l.mark_at..l.body];
        match l.mark {
            Mark::Number(n) => {
                let sign = mark.trim_start_matches(|c: char| c.is_ascii_digit()).chars().next().unwrap_or('.');
                s + &format!("{}{sign} ", n.saturating_add(1))
            }
            Mark::Task(..) => {
                let own = mark.split('[').next().unwrap_or("- ");
                let own = own.trim_end();
                let own = own.trim_end_matches(['.', ')']).parse::<u32>().map_or(own.to_string(), |n| format!("{}{}", n.saturating_add(1), &own[own.len() - 1..]));
                s + &own + " [ ] "
            }
            _ => s + mark.trim_end() + " ",
        }
    }

    pub fn type_text(&mut self, new: &str) {
        let (a, z) = self.selection();
        let l = self.lines[self.line_of(a)];
        // a bar would end the cell
        let safe;
        let new = if new == "|" && l.kind.table() && !self.source { safe = "\\|".to_string(); &safe } else { new };
        let whole = new.chars().all(|c| !c.is_whitespace());
        self.step(&[(a, z, new)], a + new.len(), a + new.len(), a == z);
        // undo goes back word by word
        if !whole { self.joining = false }
    }

    /// `soft`: only a new line, not a new paragraph.
    pub fn enter(&mut self, soft: bool) {
        let (a, z) = self.selection();
        let i = self.line_of(a);
        let l = self.lines[i];
        let put = |d: &mut Doc, new: &str| d.step(&[(a, z, new)], a + new.len(), a + new.len(), false);
        if self.source || matches!(l.kind, Kind::Html | Kind::Meta) {
            let indent = &self.text[l.at..l.end];
            let indent = &indent[..indent.len() - indent.trim_start().len()];
            let new = format!("\n{}", &indent[..indent.len().min(a - l.at)]);
            return put(self, &new);
        }
        match l.kind {
            Kind::TableHead | Kind::TableRow => return if a == z { self.row_below() },
            Kind::Code | Kind::Fence => {
                let head = l.kind == Kind::Fence && l.group == i;
                let t = &self.text[l.body..l.end];
                let more = &t[..t.len() - t.trim_start().len()];
                let more = if head { "" } else { &more[..more.len().min(a.saturating_sub(l.body))] };
                // below the last line of the block the text goes on
                let mut new = format!("\n{}{more}", &self.text[l.at..l.body]);
                let open = head && !self.lines.iter().skip(i + 1).any(|x| x.kind == Kind::Fence && x.group == i);
                let caret = a + new.len();
                if open {
                    let fence: String = t.chars().take_while(|c| "`~".contains(*c)).collect();
                    new += &format!("\n{}{fence}", &self.text[l.at..l.body]);
                }
                return self.step(&[(a, z, &new)], caret, caret, false);
            }
            _ => {}
        }
        if l.body >= l.tail && a == z && (l.mark != Mark::None || l.quote > 0 || l.depth > 0) && !soft {
            // Enter in an empty item ends the list; in an empty line of a quote, the quote
            if l.mark == Mark::None && l.quote == 0 { return self.change(&[(l.at, l.end, "")], l.at, l.at) }
            return self.lift();
        }
        if l.mark != Mark::None || l.depth > 0 {
            let new = format!("\n{}", self.prefix(&l, !soft && l.mark != Mark::None));
            put(self, &new);
            return self.number();
        }
        let p = self.prefix(&l, false);
        // the space the line was cut at would be hidden at the start of the next one
        let gap = self.text[z..l.tail.max(z)].bytes().take_while(|b| *b == b' ').count();
        let z = if self.line_of(z) == i { z + gap } else { z };
        let put = |d: &mut Doc, new: &str| d.step(&[(a, z, new)], a + new.len(), a + new.len(), false);
        // a paragraph of Markdown ends with an empty line
        let new = if soft || l.kind == Kind::Blank || a <= l.body { format!("\n{p}") } else { format!("\n{}\n{p}", p.trim_end()) };
        put(self, &new);
    }

    /// Backspace at the start of a line: first its marks go, one after the other, then the line end.
    pub fn backspace(&mut self, word: bool) {
        let (a, z) = self.selection();
        if a != z { return self.step(&[(a, z, "")], a, a, false) }
        let i = self.line_of(a);
        let l = self.lines[i];
        if !self.source && l.kind.table() {
            let from = if word { self.word_beside(false) } else { self.beside(false) };
            // never across the bars between cells
            return if self.line_ends(a).0 <= from { self.step(&[(from, a, "")], from, from, false) } else { self.put(from, false) };
        }
        if !self.source && a == l.body && l.at < l.body && !matches!(l.kind, Kind::Code | Kind::Fence) { return self.lift() }
        if a == 0 { return }
        if a == l.at || (!self.source && a <= l.body) {
            let p = self.lines[i - 1];
            // the empty line between two paragraphs goes with it
            let both = !self.source && l.kind == Kind::Text && p.kind == Kind::Blank && i >= 2 && self.lines[i - 2].kind == Kind::Text;
            let from = if both { self.lines[i - 2].end } else { p.end };
            if self.skipped_or_table(i - 1) && !self.source { return self.put(p.end, false) }
            return self.step(&[(from, a, "")], from, from, false);
        }
        let from = if word { self.word_beside(false) } else { self.beside(false) };
        let step = from < a;
        if step { self.step(&[(from, a, "")], from, from, false) }
    }

    fn skipped_or_table(&self, i: usize) -> bool {
        self.lines[i].kind.table() || self.lines[i].kind == Kind::Under
    }

    pub fn delete(&mut self, word: bool) {
        let (a, z) = self.selection();
        if a != z { return self.step(&[(a, z, "")], a, a, false) }
        let i = self.line_of(a);
        let l = self.lines[i];
        let to = if word { self.word_beside(true) } else { self.beside(true) };
        if to <= a { return }
        if to > l.end && !self.source {
            // the next line comes up, without its marks
            if l.kind.table() || self.skipped_or_table(i + 1) { return }
            let n = self.lines[i + 1];
            let two = n.kind == Kind::Blank && l.kind == Kind::Text && self.lines.get(i + 2).is_some_and(|x| x.kind == Kind::Text);
            let to = if two { self.lines[i + 2].body } else { n.body };
            return self.step(&[(l.tail, to, "")], a.min(l.tail), a.min(l.tail), false);
        }
        if l.kind.table() && to > self.line_ends(a).1 && !self.source { return }
        self.step(&[(a, to, "")], a, a, false);
    }

    /// Takes one mark away from the start of the line: the list's, a heading's, then the quote's.
    fn lift(&mut self) {
        let l = self.lines[self.line_of(self.caret)];
        let (from, new) = match l.kind {
            Kind::Head(_) => {
                let t = &self.text[l.at..l.body];
                (l.at + t.find('#').unwrap_or(0), String::new())
            }
            _ if l.mark != Mark::None => {
                // a sub-item goes out one step first
                if l.depth > 1 && l.body >= l.tail { return self.indent(false) }
                (l.mark_at, String::new())
            }
            _ if l.depth > 0 && l.quote == 0 => (l.at, String::new()),
            _ => {
                let t = &self.text[l.at..l.body];
                (l.at + t.rfind('>').unwrap_or(0), String::new())
            }
        };
        let caret = self.caret.max(l.body) - (l.body - from);
        self.change(&[(from, l.body, &new)], caret, caret);
        self.number();
    }

    pub fn tab(&mut self, back: bool) {
        let (a, z) = self.selection();
        let (i, k) = (self.line_of(a), self.line_of(z));
        let l = self.lines[i];
        if !self.source && l.kind.table() && i == k { return self.cell_beside(!back) }
        if i != k || (!self.source && l.depth > 0) || back { return self.indent(!back) }
        let n = if l.kind.plain() || self.source { 4 } else { 1 };
        let new = if n == 4 { "    " } else { "\t" };
        // a tab at the start would make code of the line
        if n == 1 && a <= l.body { return self.insert("\u{2003}") }
        self.insert(new);
    }

    /// The chosen lines one step in or out.
    pub fn indent(&mut self, deeper: bool) {
        let (a, z) = self.selection();
        let (i, k) = (self.line_of(a), self.line_of(z));
        let first = self.lines[i];
        // as far as the item above is written in, so that this one lies within it
        let step = if self.source || first.mark == Mark::None { if first.depth > 0 { 2 } else { 4 } } else {
            let above = self.lines[..i].iter().rev().take_while(|l| l.depth > 0 || l.kind == Kind::Blank).find(|l| l.mark != Mark::None && l.depth <= first.depth);
            above.filter(|_| deeper).or(Some(&first)).map_or(2, |l| self.own_width(l))
        };
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        // what belongs to the last item goes with it
        let last = if first.mark == Mark::None { k } else { k + self.lines[k + 1..].iter().take_while(|l| l.depth > self.lines[k].depth || (l.depth == self.lines[k].depth && l.mark == Mark::None && l.kind != Kind::Blank && l.depth > 0)).count() };
        for l in &self.lines[i..=last] {
            if l.kind == Kind::Blank && i != last { continue }
            let from = if self.source || l.quote == 0 { l.at } else { l.at + self.text[l.at..l.end].rfind('>').map_or(0, |n| n + 2).min(l.body - l.at) };
            if deeper { edits.push((from, from, " ".repeat(step))) } else {
                let t = &self.text[from..l.end];
                let n = if t.starts_with('\t') { 1 } else { t.bytes().take_while(|b| *b == b' ').count().min(step) };
                if n > 0 { edits.push((from, from + n, String::new())) }
            }
        }
        if edits.is_empty() { return if !deeper && first.mark != Mark::None { self.lift_out() } }
        self.apply(edits);
        self.number();
    }

    fn lift_out(&mut self) {
        let l = self.lines[self.line_of(self.caret)];
        self.apply(vec![(l.mark_at, l.body, String::new())]);
        self.number();
    }

    /// Columns from the item's mark to its text; the box of a task is part of the text.
    fn own_width(&self, l: &Line) -> usize {
        let end = if let Mark::Task(_, at) = l.mark { at } else { l.body };
        (end - l.mark_at).clamp(2, 12)
    }

    /// Changes that lie before, after or around the caret: it stays on its letter.
    pub(super) fn apply(&mut self, edits: Vec<(usize, usize, String)>) {
        if edits.is_empty() { return }
        let to = |at: usize| {
            let mut n = at as isize;
            for (a, z, new) in &edits {
                if at >= *z { n += new.len() as isize - (z - a) as isize } else if at > *a { n -= (at - a) as isize }
            }
            n.max(0) as usize
        };
        let (anchor, caret) = (to(self.anchor), to(self.caret));
        let e: Vec<_> = edits.iter().map(|(a, z, s)| (*a, *z, s.as_str())).collect();
        self.change(&e, anchor, caret);
    }

    /// Items of a numbered list get their numbers in order again, as a part of the change just made.
    pub(super) fn number(&mut self) {
        let i = self.line_of(self.caret);
        let (mut first, mut last) = (i, i);
        while first > 0 && self.lines[first - 1].depth > 0 { first -= 1 }
        while last + 1 < self.lines.len() && self.lines[last + 1].depth > 0 { last += 1 }
        let mut next: Vec<Option<u32>> = Vec::new();
        let mut edits = Vec::new();
        let digits = |l: &Line| self.text[l.mark_at..l.body.max(l.mark_at)].bytes().take_while(u8::is_ascii_digit).count();
        let number = |l: &Line| self.text[l.mark_at..l.mark_at + digits(l)].parse::<u32>().ok();
        for (k, l) in (first..).zip(&self.lines[first..=last]) {
            let digits = digits(l);
            if l.mark == Mark::None || l.depth == 0 { continue }
            let d = l.depth as usize;
            next.truncate(d);
            next.resize(d, None);
            let Some(n) = number(l) else { next[d - 1] = None; continue };
            // a list begins with its smallest number, also when its first item was moved down
            let want = next[d - 1].unwrap_or_else(|| self.lines[k..=last].iter().take_while(|x| x.depth >= l.depth).filter(|x| x.depth == l.depth && x.mark != Mark::None).map_while(number).min().unwrap_or(n));
            if want != n && want < 1_000_000_000 { edits.push((l.mark_at, l.mark_at + digits, want.to_string())) }
            next[d - 1] = Some(want + 1);
        }
        if edits.is_empty() { return }
        self.apply(edits);
        self.join();
    }

    /// The last step becomes a part of the one before it.
    pub(super) fn join(&mut self) {
        if self.undo.len() < 2 { return }
        let Some(b) = self.undo.pop() else { return };
        if let Some(a) = self.undo.last_mut() {
            a.edits.extend(b.edits);
            (a.after, a.rev.1) = (b.after, b.rev.1);
        }
    }
}

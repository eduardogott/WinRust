//! Bold and the like: put around what is selected, or taken away again.
use super::Doc;
use crate::inline::{Span, What, spans};

impl Doc {
    /// The spans of a line, with places in the whole text.
    pub fn spans(&self, line: usize) -> Vec<Span> {
        let l = &self.lines[line];
        if l.kind.plain() || self.source { return Vec::new() }
        let mut v = spans(&self.text[l.body..l.tail], &|n| self.reference(n));
        for s in &mut v {
            s.from += l.body;
            s.to += l.body;
            s.inner = (s.inner.0 + l.body, s.inner.1 + l.body);
        }
        v
    }

    /// The innermost span of this kind that holds the selection.
    pub fn within(&self, is: impl Fn(&What) -> bool) -> Option<Span> {
        let (a, z) = self.selection();
        self.spans(self.line_of(a)).into_iter().rfind(|s| is(&s.what) && s.from <= a && z <= s.to)
    }

    /// `mark` is `**`, `*`, `~~`, `==` or `` ` ``.
    pub fn toggle(&mut self, mark: &str) {
        let what = match mark { "**" => What::Strong, "*" => What::Emph, "~~" => What::Strike, "==" => What::Bright, _ => What::Code };
        if let Some(s) = self.within(|w| *w == what) {
            return self.apply(vec![(s.from, s.inner.0, String::new()), (s.inner.1, s.to, String::new())]);
        }
        let (mut a, mut z) = self.selection();
        if a == z {
            let w = self.word_at(a);
            if self.text[w.0..w.1].chars().any(char::is_alphanumeric) && w.0 < a && a < w.1 { (a, z) = w } else {
                // nothing there yet: the marks, and the caret between them
                let at = a + mark.len();
                return self.change(&[(a, a, &format!("{mark}{mark}"))], at, at);
            }
        }
        // each line of its own; the space at the ends stays outside, else it would not count
        let mut edits = Vec::new();
        for i in self.line_of(a)..=self.line_of(z) {
            let l = self.lines[i];
            if l.kind.plain() { continue }
            let (a, z) = (a.max(l.body), z.min(l.tail));
            if a >= z { continue }
            let t = &self.text[a..z];
            let (a, z) = (a + t.len() - t.trim_start().len(), a + t.trim_end().len());
            if a < z {
                edits.push((a, a, mark.to_string()));
                edits.push((z, z, mark.to_string()));
            }
        }
        let (Some(first), Some(last)) = (edits.first().map(|e| e.0), edits.last().map(|e| e.0)) else { return };
        let grown = mark.len() * (edits.len() - 1);
        let e: Vec<_> = edits.iter().map(|(a, z, s)| (*a, *z, s.as_str())).collect();
        self.change(&e, first + mark.len(), last + grown);
    }

    /// Everything within the selection as plain letters.
    pub fn clear_marks(&mut self) {
        let (a, z) = self.selection();
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        for i in self.line_of(a)..=self.line_of(z) {
            for s in self.spans(i).into_iter().filter(|s| s.from <= z && s.to >= a && !matches!(s.what, What::Escape | What::Tag | What::Picture(_))) {
                edits.push((s.from, s.inner.0, String::new()));
                edits.push((s.inner.1, s.to, String::new()));
            }
        }
        edits.retain(|e| e.0 < e.1);
        edits.sort_by_key(|e| e.0);
        edits.dedup();
        self.apply(edits);
    }

    /// The link the caret is in: its address, and where it stands.
    pub fn link(&self) -> Option<(String, Span)> {
        let s = self.within(|w| matches!(w, What::Link(_)))?;
        let What::Link(u) = &s.what else { return None };
        Some((u.clone(), s))
    }

    /// Makes a link of what is selected, or changes the one the caret is in. An empty address takes it away.
    pub fn set_link(&mut self, address: &str) {
        let u = if address.contains([' ', '(', ')', '<', '>']) { format!("<{}>", address.replace(['<', '>'], "")) } else { address.to_string() };
        if let Some((_, s)) = self.link() {
            let t = self.text[s.inner.0..s.inner.1].to_string();
            let new = if address.is_empty() { t.clone() } else { format!("[{t}]({u})") };
            let at = s.from + new.len();
            return self.change(&[(s.from, s.to, &new)], at, at);
        }
        if address.is_empty() { return }
        let (a, z) = self.selection();
        let t = self.text[a..z].replace('\n', " ");
        let new = if a == z { format!("[]({u})") } else { format!("[{t}]({u})") };
        let at = if a == z { a + 1 } else { a + new.len() };
        self.change(&[(a, z, &new)], at, at);
    }
}

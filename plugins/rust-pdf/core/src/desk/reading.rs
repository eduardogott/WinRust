//! The text of the pages as far as it is known, what is selected in it, and what is searched for.
use crate::find::Ready;
use crate::links::Link;
use crate::text::Text;
use crate::write::Sheet;
use std::collections::HashMap;
use std::sync::Arc;

/// Text and links of pages that were read. Those of one page are found by its file and number, wherever it stands now.
#[derive(Default)]
pub struct Known { pages: HashMap<(u64, usize), (Arc<Text>, Arc<Vec<Link>>, u64)>, clock: u64 }

const PAGES: usize = 300;

impl Known {
    pub fn put(&mut self, file: u64, page: usize, t: Text, l: Vec<Link>) {
        self.clock += 1;
        self.pages.insert((file, page), (Arc::new(t), Arc::new(l), self.clock));
        if self.pages.len() > PAGES {
            if let Some(k) = self.pages.iter().min_by_key(|(_, v)| v.2).map(|(k, _)| *k) {
                self.pages.remove(&k);
            }
        }
    }

    pub fn has(&self, s: &Sheet) -> bool {
        self.pages.contains_key(&(s.file.id, s.page))
    }

    /// None: not read yet.
    pub fn text(&mut self, s: &Sheet) -> Option<Arc<Text>> {
        if let Some(w) = &s.words {
            return Some(Arc::new(Text::of_words(w)));
        }
        self.clock += 1;
        let p = self.pages.get_mut(&(s.file.id, s.page))?;
        p.2 = self.clock;
        Some(p.0.clone())
    }

    pub fn links(&self, s: &Sheet) -> Option<Arc<Vec<Link>>> {
        self.pages.get(&(s.file.id, s.page)).map(|p| p.1.clone())
    }
}

/// A gap between two letters of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot { pub page: usize, pub at: usize }

/// What is selected: from where it began to where it ends, which may be before that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub from: Spot, pub to: Spot }

impl Span {
    pub fn new(from: Spot, to: Spot) -> Span {
        Span { from, to }
    }

    pub fn is_empty(&self) -> bool {
        self.from == self.to
    }

    pub fn pages(&self) -> std::ops::RangeInclusive<usize> {
        self.from.min(self.to).page..=self.from.max(self.to).page
    }

    /// The part of it on a page, which may go to the end of the page: usize::MAX.
    pub fn on(&self, page: usize) -> Option<(usize, usize)> {
        let (a, b) = (self.from.min(self.to), self.from.max(self.to));
        let r = (if page == a.page { a.at } else { 0 }, if page == b.page { b.at } else { usize::MAX });
        (self.pages().contains(&page) && r.0 < r.1).then_some(r)
    }
}

/// A search through all pages, which are read one after the other.
#[derive(Default)]
pub struct Find {
    pub wanted: String,
    /// Page, from, to; in the order of the pages.
    pub hits: Vec<(usize, usize, usize)>,
    pub now: Option<usize>,
    /// For each page whether it was looked at.
    done: Vec<bool>,
}

/// Places found at most: more are of no help.
const HITS: usize = 20_000;

impl Find {
    pub fn new(wanted: &str, pages: usize) -> Find {
        Find { wanted: wanted.to_string(), done: vec![wanted.trim().is_empty(); pages], ..Find::default() }
    }

    pub fn active(&self) -> bool {
        !self.wanted.trim().is_empty()
    }

    /// The pages still to be looked at, beginning with the one being read.
    pub fn left(&self, first: usize) -> impl Iterator<Item = usize> {
        let n = self.done.len();
        (0..n).map(move |i| (first + i) % n).filter(|i| !self.done[*i])
    }

    pub fn busy(&self) -> bool {
        self.done.iter().any(|d| !d)
    }

    pub fn look(&mut self, page: usize, t: &Text) {
        if self.done.get(page) != Some(&false) {
            return;
        }
        self.done[page] = true;
        if self.hits.len() >= HITS {
            return;
        }
        let new = Ready::new(t.letters.iter().map(|l| l.c)).find(&self.wanted);
        let at = self.hits.partition_point(|h| h.0 < page);
        if let Some(n) = self.now.filter(|n| *n >= at) {
            self.now = Some(n + new.len());
        }
        self.hits.splice(at..at, new.into_iter().map(|(a, b)| (page, a, b)));
    }

    /// Goes to the next hit, or the one before; the first time to one that is not before `page`.
    pub fn step(&mut self, forward: bool, page: usize) -> Option<(usize, usize, usize)> {
        let n = self.hits.len();
        if n == 0 {
            return None;
        }
        let i = match self.now {
            Some(i) => (i + if forward { 1 } else { n - 1 }) % n,
            None if forward => self.hits.partition_point(|h| h.0 < page) % n,
            None => (self.hits.partition_point(|h| h.0 <= page) + n - 1) % n,
        };
        self.now = Some(i);
        Some(self.hits[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;
    use crate::text::Letter;

    fn text(s: &str) -> Text {
        Text { letters: s.chars().map(|c| Letter { c, at: Rect::default() }).collect() }
    }

    #[test]
    fn a_selection_over_pages() {
        let s = |p, a| Spot { page: p, at: a };
        let x = Span::new(s(3, 4), s(1, 7));
        assert_eq!([0, 1, 2, 3, 4].map(|p| x.on(p)), [None, Some((7, usize::MAX)), Some((0, usize::MAX)), Some((0, 4)), None]);
        assert_eq!(Span::new(s(1, 2), s(1, 2)).on(1), None);
    }

    #[test]
    fn hits_come_in_order_whatever_is_read_first() {
        let mut f = Find::new("ab", 3);
        assert_eq!(f.left(2).collect::<Vec<_>>(), [2, 0, 1]);
        f.look(2, &text("ab ab"));
        assert_eq!(f.step(true, 1), Some((2, 0, 2)));
        f.look(0, &text("AB"));
        assert_eq!((f.now, f.busy()), (Some(1), true), "the same hit as before");
        f.look(1, &text("none"));
        f.look(1, &text("ab"));
        assert_eq!((f.hits.len(), f.busy()), (3, false));
        assert_eq!((f.step(true, 0), f.step(true, 0), f.step(false, 0)), (Some((2, 3, 5)), Some((0, 0, 2)), Some((2, 3, 5))));
        assert!(!Find::new(" ", 4).busy() && Find::new("x", 0).left(0).count() == 0);
        assert_eq!(Find::new("x", 2).step(true, 0), None);
    }
}

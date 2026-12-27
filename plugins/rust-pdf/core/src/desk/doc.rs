//! The open document. Every change makes a new list of pages, so each step back is just an old list.
use crate::mark::Mark;
use crate::write::{Sheet, Word};
use crate::{File, Turn};
use std::collections::BTreeSet;
use std::sync::Arc;

type Pages = Arc<Vec<Sheet>>;

pub struct Doc {
    /// The file whose title, contents and forms are kept.
    pub main: Option<Arc<File>>,
    pages: Pages,
    undo: Vec<Pages>,
    redo: Vec<Pages>,
    saved: Pages,
}

impl Default for Doc {
    fn default() -> Doc {
        let pages = Pages::default();
        Doc { main: None, saved: pages.clone(), pages, undo: Vec::new(), redo: Vec::new() }
    }
}

/// Steps back at most.
const STEPS: usize = 200;

impl Doc {
    pub fn open(file: Arc<File>) -> Doc {
        let pages = Arc::new(Sheet::all(&file));
        Doc { main: Some(file), saved: pages.clone(), pages, ..Doc::default() }
    }

    pub fn pages(&self) -> &[Sheet] {
        &self.pages
    }

    /// As it is now, for work that takes longer.
    pub fn now(&self) -> Pages {
        self.pages.clone()
    }

    pub fn changed(&self) -> bool {
        !Arc::ptr_eq(&self.pages, &self.saved)
    }

    /// These pages are in the file now; more may have changed since.
    pub fn is_saved(&mut self, pages: Pages) {
        self.saved = pages;
    }

    /// The file to start a saved one from.
    pub fn base(&self) -> Option<Arc<File>> {
        self.main.clone().or_else(|| self.pages.first().map(|s| s.file.clone()))
    }

    fn change(&mut self, f: impl FnOnce(&mut Vec<Sheet>)) {
        let mut new = (*self.pages).clone();
        f(&mut new);
        if new.len() == self.pages.len() && new.iter().zip(self.pages.iter()).all(|(a, b)| a.same(b)) {
            return;
        }
        self.undo.push(std::mem::replace(&mut self.pages, Arc::new(new)));
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    pub fn undo(&mut self) -> bool {
        let Some(old) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.pages, old));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(new) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.pages, new));
        true
    }

    pub fn turn(&mut self, which: &BTreeSet<usize>, by: i32) {
        self.change(|p| which.iter().for_each(|i| if let Some(s) = p.get_mut(*i) { s.turn = s.turn.then(Turn::new(by)) }));
    }

    pub fn delete(&mut self, which: &BTreeSet<usize>) {
        self.change(|p| { let mut i = 0; p.retain(|_| { i += 1; !which.contains(&(i - 1)) }) });
    }

    pub fn insert(&mut self, at: usize, new: Vec<Sheet>) {
        self.change(|p| { let at = at.min(p.len()); p.splice(at..at, new); });
    }

    /// More pages at the end as part of the last step: a scan is one step, however many pages it has.
    pub fn follow(&mut self, new: Vec<Sheet>) {
        let mut all = (*self.pages).clone();
        all.extend(new);
        self.pages = Arc::new(all);
        self.redo.clear();
    }

    /// Puts pages before the one at `to`; returns where they are then.
    pub fn move_to(&mut self, which: &BTreeSet<usize>, to: usize) -> BTreeSet<usize> {
        let which: BTreeSet<usize> = which.iter().copied().filter(|i| *i < self.pages.len()).collect();
        let at = to.min(self.pages.len()) - which.range(..to).count();
        self.change(|p| {
            let held: Vec<Sheet> = which.iter().map(|i| p[*i].clone()).collect();
            let mut i = 0;
            p.retain(|_| { i += 1; !which.contains(&(i - 1)) });
            p.splice(at..at, held);
        });
        (at..at + which.len()).collect()
    }

    /// Several marks at once are one step: a highlight may go over the end of a page.
    pub fn mark(&mut self, new: Vec<(usize, Mark)>) {
        self.change(|p| for (i, m) in new { if let Some(s) = p.get_mut(i) { Arc::make_mut(&mut s.marks).push(m) } });
    }

    /// Another mark in place of one, or none.
    pub fn remark(&mut self, page: usize, n: usize, new: Option<Mark>) {
        self.change(|p| {
            let Some(s) = p.get_mut(page).filter(|s| n < s.marks.len()) else { return };
            let all = Arc::make_mut(&mut s.marks);
            match new {
                Some(m) => all[n] = m,
                None => _ = all.remove(n),
            }
        });
    }

    /// What was read from pictures. Pages may have moved meanwhile: they are found by where they come from.
    pub fn read(&mut self, words: Vec<(Sheet, Vec<Word>)>) {
        self.change(|p| for (from, w) in words {
            let w = Arc::new(w);
            p.iter_mut().filter(|s| s.file.id == from.file.id && s.page == from.page).for_each(|s| s.words = Some(w.clone()));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::sample;

    fn doc(n: usize) -> Doc {
        Doc::open(Arc::new(File::new(Arc::new(sample(&vec!["x"; n])), "").unwrap()))
    }

    fn order(d: &Doc) -> Vec<usize> {
        d.pages().iter().map(|s| s.page).collect()
    }

    fn set(v: &[usize]) -> BTreeSet<usize> {
        v.iter().copied().collect()
    }

    #[test]
    fn pages_move_and_go_and_come_back() {
        let mut d = doc(6);
        assert_eq!(d.move_to(&set(&[1, 4]), 3), set(&[2, 3]));
        assert_eq!(order(&d), [0, 2, 1, 4, 3, 5]);
        assert_eq!(d.move_to(&set(&[0]), 6), set(&[5]));
        d.delete(&set(&[0, 5]));
        assert_eq!(order(&d), [1, 4, 3, 5]);
        d.turn(&set(&[1]), -1);
        assert_eq!(d.pages()[1].turn, Turn::new(3));
        while d.undo() {}
        assert_eq!((order(&d), d.changed()), ((0..6).collect(), false));
        while d.redo() {}
        assert_eq!((order(&d), d.changed()), (vec![1, 4, 3, 5], true));
        d.is_saved(d.now());
        assert!(!d.changed());
        d.undo();
        assert!(d.changed());
        let steps = d.can();
        d.move_to(&set(&[2]), 2);
        d.delete(&set(&[]));
        assert_eq!(d.can(), steps, "nothing changed, so there is no step");
    }

    #[test]
    fn marks_and_scans_are_steps() {
        assert!(!Doc::default().changed());
        let mut d = doc(2);
        let m = Mark::black(crate::Rect::new(0.0, 0.0, 9.0, 9.0));
        d.mark(vec![(0, m.clone()), (1, m.clone())]);
        d.remark(0, 0, Some(m.moved(5.0, 0.0)));
        d.remark(1, 0, None);
        d.remark(1, 7, None);
        assert_eq!((d.pages()[0].marks[0].area().x0, d.pages()[1].marks.len()), (5.0, 0));
        for _ in 0..3 { d.undo(); }
        assert!(!d.changed());
        let more = d.pages()[0].clone();
        d.insert(2, vec![more.clone()]);
        d.follow(vec![more.clone(), more]);
        assert_eq!(d.pages().len(), 5);
        d.undo();
        assert_eq!(d.pages().len(), 2);
    }
}

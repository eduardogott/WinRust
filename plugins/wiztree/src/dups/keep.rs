//! Which copies are ticked for deletion. One copy of every group always stays: no rule and no click ticks the last one.
use winrust_common::disk::same::{Copy, Group};

/// A group on screen. `locked` copies cannot be deleted here (system folders, names the shell cannot handle).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Set { pub(crate) group: Group, pub(crate) ticks: Vec<bool>, pub(crate) locked: Vec<bool>, pub(crate) open: bool }

/// What is asked of the deletion for one group: `keep` is never empty.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan { pub(crate) size: u64, pub(crate) keep: Vec<Copy>, pub(crate) drop: Vec<Copy> }

impl Set {
    pub(crate) fn new(group: Group, locked: Vec<bool>) -> Set {
        Set { ticks: vec![false; group.copies.len()], locked, group, open: false }
    }

    /// Ticks or unticks a copy. False when it is locked or the last one that would stay.
    pub(crate) fn tick(&mut self, n: usize) -> bool {
        let Some(&on) = self.ticks.get(n) else { return false };
        if !on && (self.locked[n] || self.ticks.iter().filter(|t| !**t).count() < 2) { return false; }
        self.ticks[n] = !on;
        true
    }

    /// Ticks everything that `stays` does not hold for, if anything is left then.
    fn keep(&mut self, stays: impl Fn(usize) -> bool) {
        if !(0..self.ticks.len()).any(&stays) { return; }
        for n in 0..self.ticks.len() { self.ticks[n] = !stays(n) && !self.locked[n]; }
    }

    /// By the time of the last change; copies made in Explorer share it, so then by when the copy was made. Of equal ones the
    /// shortest path stays.
    fn keep_by_age(&mut self, newest: bool) {
        let c = &self.group.copies;
        let age = |n: usize| { let s = &c[n].seen; if newest { (!s.modified, !s.created) } else { (s.modified, s.created) } };
        let best = (0..c.len()).min_by_key(|&n| (age(n), c[n].path.len(), n));
        self.keep(|n| Some(n) == best);
    }

    pub(crate) fn keep_newest(&mut self) { self.keep_by_age(true); }
    pub(crate) fn keep_oldest(&mut self) { self.keep_by_age(false); }

    /// Keeps the copies in `dir` and the folders below it. A group without one there stays as it is.
    pub(crate) fn keep_in(&mut self, dir: &str) {
        let dir = dir.to_lowercase();
        let there: Vec<bool> = self.group.copies.iter().map(|c| winrust_common::disk::same::inside(&c.path, &dir)).collect();
        self.keep(|n| there[n]);
    }

    pub(crate) fn clear(&mut self) { self.ticks.fill(false); }

    /// Takes out the copies that are gone. False when nothing is left to compare.
    pub(crate) fn forget(&mut self, gone: impl Fn(u32) -> bool) -> bool {
        let stay: Vec<bool> = self.group.copies.iter().map(|c| !gone(c.id)).collect();
        fn pick<T>(v: &mut Vec<T>, stay: &[bool]) { let mut i = stay.iter(); v.retain(|_| *i.next().unwrap_or(&true)); }
        pick(&mut self.group.copies, &stay);
        pick(&mut self.ticks, &stay);
        pick(&mut self.locked, &stay);
        if self.ticks.iter().all(|t| *t) { self.clear(); } // the one that was to stay was deleted elsewhere
        self.ticks.len() > 1
    }
}

/// (files, bytes) that are ticked.
pub(crate) fn ticked(sets: &[Set]) -> (usize, u64) {
    sets.iter().fold((0, 0u64), |(n, bytes), s| {
        let t = s.ticks.iter().filter(|t| **t).count();
        (n + t, bytes.saturating_add(s.group.size.saturating_mul(t as u64)))
    })
}

/// The deletion that the ticks ask for.
pub(crate) fn plans(sets: &[Set]) -> Vec<Plan> {
    sets.iter().filter_map(|s| {
        let part = |on: bool| s.group.copies.iter().zip(&s.ticks).filter(|(_, t)| **t == on).map(|(c, _)| c.clone()).collect::<Vec<_>>();
        let p = Plan { size: s.group.size, keep: part(false), drop: part(true) };
        (!p.keep.is_empty() && !p.drop.is_empty()).then_some(p)
    }).collect()
}

#[cfg(test)]
pub(crate) fn set(files: &[(&str, u64, u64)]) -> Set {
    use winrust_common::disk::reader::Seen;
    let copies: Vec<Copy> = files.iter().zip(100..).map(|(&(path, modified, created), id)| Copy { id, path: path.into(), seen: Seen { modified, created, links: 1, size: 10, ..Default::default() } }).collect();
    let locked = vec![false; copies.len()];
    Set::new(Group { size: 10, copies }, locked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_copy_cannot_be_ticked() {
        let mut s = set(&[("a", 1, 1), ("b", 1, 1), ("c", 1, 1)]);
        assert!(s.tick(0) && s.tick(2) && !s.tick(1) && !s.tick(9));
        assert_eq!(s.ticks, [true, false, true]);
        assert!(s.tick(0) && s.tick(1), "another one stays now");
        s.locked[0] = true;
        assert!(!s.tick(0));
        assert_eq!((ticked(&[s]), ticked(&[])), ((2, 20), (0, 0)));
    }

    #[test]
    fn rules_keep_one_or_a_folder() {
        let mut s = set(&[(r"C:\x\old", 5, 50), (r"C:\y\new", 9, 20), (r"C:\x\z\newer copy", 9, 30), (r"C:\xx\old2", 5, 40)]);
        s.keep_newest();
        assert_eq!(s.ticks, [true, true, false, true]);
        s.keep_oldest();
        assert_eq!(s.ticks, [true, true, true, false]);
        s.keep_in(r"C:\X");
        assert_eq!(s.ticks, [false, true, false, true], "and what is below it, but not xx");
        s.keep_in(r"D:\");
        assert_eq!(s.ticks, [false, true, false, true], "none is there: nothing changes");
        s.keep_in(r"C:\");
        assert_eq!(s.ticks, [false; 4]);
        let mut same = set(&[(r"C:\long name", 1, 1), (r"C:\b", 1, 1), (r"C:\a", 1, 1)]);
        same.keep_newest();
        assert_eq!(same.ticks, [true, false, true]);
        same.locked[0] = true;
        same.keep_oldest();
        assert_eq!(same.ticks, [false, false, true], "a locked one is never ticked");
        same.clear();
        assert_eq!(plans(&[same]), []);
    }

    #[test]
    fn a_plan_always_has_a_copy_that_stays() {
        let mut s = set(&[("a", 1, 1), ("b", 2, 1), ("c", 3, 1)]);
        s.keep_newest();
        let p = plans(std::slice::from_ref(&s));
        assert_eq!((p.len(), p[0].keep.len(), p[0].drop.len(), p[0].keep[0].path.as_str()), (1, 1, 2, "c"));
        s.ticks.fill(true); // cannot happen through the window
        assert!(plans(std::slice::from_ref(&s)).is_empty());
        s.keep_newest();
        assert!(s.forget(|id| id == 102));
        assert_eq!((s.ticks.clone(), s.locked.len()), (vec![false, false], 2), "the kept one was deleted on the map");
        assert!(!s.forget(|id| id == 100));
    }
}

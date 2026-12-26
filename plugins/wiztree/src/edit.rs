//! Changes the scanned tree after a deletion, so that the map and the totals are right without reading the disk again.
use crate::{layout::{App, Tree}, types};
use std::cmp::Reverse;
use winrust_common::mft::{MAX_CHAIN, ROOT, Rec};

impl Tree {
    fn key(&self, id: u32) -> (Reverse<u64>, u32) { (Reverse(self.size(id)), id) }

    /// `id` and everything below it.
    pub(crate) fn subtree(&self, id: u32) -> Vec<u32> {
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            // every record has one parent, so only `id` itself can turn up again (a loop in damaged metadata)
            if let Some(k) = self.kids.get(&out[i]) { out.extend(k.iter().copied().filter(|&k| k != id)); }
            i += 1;
        }
        out
    }

    pub(crate) fn files(&self, id: u32) -> usize {
        self.subtree(id).iter().filter(|i| self.recs.get(i).is_some_and(|r| !r.dir)).count()
    }

    fn unlist(&mut self, parent: u32, id: u32) {
        let key = self.key(id);
        let Some(ids) = self.kids.get(&parent) else { return };
        let at = ids.binary_search_by_key(&key, |&k| self.key(k)).ok().or_else(|| ids.iter().position(|&k| k == id));
        if let (Some(at), Some(ids)) = (at, self.kids.get_mut(&parent)) { ids.remove(at); }
    }

    fn list(&mut self, parent: u32, id: u32) {
        let key = self.key(id);
        let at = self.kids.get(&parent).map_or(0, |ids| ids.partition_point(|&k| self.key(k) < key));
        self.kids.entry(parent).or_default().insert(at, id);
    }

    /// `dir` and the folders above it grew or shrank by `bytes`: their totals and their places among their siblings change.
    fn resize(&mut self, mut dir: u32, bytes: u64, grow: bool) {
        for _ in 0..if bytes == 0 { 0 } else { MAX_CHAIN } {
            let size = if grow { self.size(dir).saturating_add(bytes) } else { self.size(dir).saturating_sub(bytes) };
            let parent = self.recs.get(&dir).map(|r| r.parent).filter(|_| dir != ROOT);
            if let Some(p) = parent { self.unlist(p, dir); }
            if size == 0 { self.tot.remove(&dir); } else { self.tot.insert(dir, size); }
            let Some(p) = parent else { return };
            self.list(p, dir);
            dir = p;
        }
    }

    fn detach(&mut self, id: u32) {
        let Some(parent) = self.recs.get(&id).map(|r| r.parent) else { return };
        self.unlist(parent, id);
        self.resize(parent, self.size(id), false);
    }

    /// `id` and all below it are gone from the disk.
    pub(crate) fn remove(&mut self, id: u32) {
        self.detach(id);
        let mut files = vec![];
        for i in self.subtree(id) {
            let size = self.tot.remove(&i).unwrap_or(0);
            if let Some(r) = self.recs.remove(&i).filter(|r| !r.dir) { files.push((i, r.name, size)); }
            self.kids.remove(&i);
        }
        types::forget(&mut self.types, &files);
    }

    /// `id` was renamed to `name` in the folder at the end of `chain`: (id, name) from the drive's root down. Folders that
    /// were made after the scan (the first Recycle Bin of an account) are added.
    pub(crate) fn move_to(&mut self, id: u32, name: String, chain: &[(u32, String)]) {
        let below = self.subtree(id);
        if chain.is_empty() || chain.iter().any(|c| below.contains(&c.0)) { return; }
        self.detach(id);
        let mut parent = ROOT;
        for (dir, name) in chain {
            if !self.recs.contains_key(dir) {
                self.recs.insert(*dir, Rec { parent, name: name.clone(), dir: true, alloc: 0, logical: 0 });
                self.list(parent, *dir);
            }
            parent = *dir;
        }
        if let Some(r) = self.recs.get_mut(&id) { (r.parent, r.name) = (parent, name); }
        self.list(parent, id);
        self.resize(parent, self.size(id), true);
    }
}

/// Where a deleted item is now.
pub(crate) enum Fate { Gone, Bin { name: String, chain: Vec<(u32, String)> } }

impl App {
    /// The map after items were deleted: (id, where it is now). Somebody who went into one of the folders is taken out of it.
    pub(crate) fn deleted(&mut self, items: Vec<(u32, Fate)>) {
        let mut all = std::collections::HashSet::new();
        for (id, fate) in items {
            let Some(t) = &mut self.tree else { return };
            let Some(parent) = t.recs.get(&id).map(|r| r.parent) else { continue };
            let below: std::collections::HashSet<u32> = t.subtree(id).into_iter().collect();
            match fate {
                Fate::Gone => t.remove(id),
                Fate::Bin { name, chain } => t.move_to(id, name, &chain),
            }
            self.history.retain(|h| !below.contains(&h.0));
            if below.contains(&self.cur) {
                (self.cur, self.offset) = (parent, 0);
                while self.history.last().is_some_and(|h| h.0 == parent) { self.history.pop(); }
            }
            all.extend(below);
        }
        self.dups.forget(&all);
        self.settle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::build;
    use std::collections::HashMap;

    fn rec(parent: u32, name: &str, alloc: u64) -> Rec { Rec { parent, name: name.into(), dir: alloc == 0, alloc, logical: 0 } }

    /// root: a (100) { f 30, b (110) { g 40 } }, h 50, $Recycle.Bin (200, empty)
    fn records() -> HashMap<u32, Rec> {
        [(ROOT, rec(ROOT, ".", 0)), (100, rec(ROOT, "a", 0)), (101, rec(100, "f", 30)), (110, rec(100, "b", 0)), (111, rec(110, "g", 40)),
            (120, rec(ROOT, "h", 50)), (200, rec(ROOT, "$Recycle.Bin", 0))].into_iter().collect()
    }

    /// The edited tree must be the one a new scan would build.
    fn same_as_rebuilt(t: Tree) {
        let (tot, mut kids, types) = (t.tot.clone(), t.kids.clone(), t.types);
        let fresh = build(t.recs);
        let mut want = fresh.kids;
        for k in [&mut kids, &mut want] { k.retain(|_, v| !v.is_empty()); }
        assert_eq!((tot, kids, types), (fresh.tot, want, fresh.types));
    }

    #[test]
    fn removing_updates_every_folder_above() {
        let mut t = build(records());
        assert_eq!((t.size(ROOT), t.shown(ROOT)), (120, &[100, 120][..]));
        assert_eq!((t.files(100), t.files(ROOT)), (2, 3));
        t.remove(110);
        assert_eq!((t.size(ROOT), t.size(100), t.shown(ROOT)), (80, 30, &[120, 100][..]));
        assert!(!t.recs.contains_key(&111));
        same_as_rebuilt(t);
        let mut t = build(records());
        for id in [101, 110] { t.remove(id); }
        assert_eq!(t.shown(ROOT), [120], "an empty folder takes no place on the map");
        t.remove(12345); // unknown: nothing happens
        same_as_rebuilt(t);
    }

    #[test]
    fn the_recycle_bin_still_takes_the_space() {
        let mut t = build(records());
        t.move_to(110, "$RABC".into(), &[(200, "$Recycle.Bin".into()), (201, "S-1-5".into())]);
        assert_eq!((t.size(ROOT), t.size(100), t.size(200), t.size(201)), (120, 30, 40, 40));
        assert_eq!(winrust_common::mft::path_of(&t.recs, 111, 'C').0, r"C:\$Recycle.Bin\S-1-5\$RABC\g");
        same_as_rebuilt(t);
    }

    #[test]
    fn a_loop_of_parents_does_not_hang() {
        let mut t = build([(10, rec(11, "p", 0)), (11, rec(10, "q", 0)), (12, rec(11, "f", 5))].into_iter().collect());
        t.move_to(10, "x".into(), &[(11, "q".into())]); // into itself: refused
        t.remove(10);
        assert!(t.recs.is_empty());
    }

    #[test]
    fn whoever_stands_in_the_deleted_folder_is_taken_out() {
        let mut a = App { tree: Some(build(records())), cur: ROOT, ..Default::default() };
        a.enter(100);
        a.enter(110);
        a.deleted(vec![(110, Fate::Gone)]);
        assert_eq!((a.cur, a.history.as_slice()), (100, &[(ROOT, 0)][..]));
        a.deleted(vec![(12345, Fate::Gone), (100, Fate::Gone)]);
        assert_eq!((a.cur, a.history.as_slice()), (ROOT, &[][..]));
    }
}

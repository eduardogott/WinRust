//! The files of the scanned tree that share their size with another one.
use crate::layout::Tree;
use winrust_common::{disk::same::{Candidate, left_out, same_size}, mft::{ROOT, path_of}};

impl Tree {
    /// The folder or file at `path` (`X:\a\b`), by the names in the scan.
    fn at(&self, path: &str) -> Option<u32> {
        path.split('\\').skip(1).filter(|p| !p.is_empty()).try_fold(ROOT, |dir, name| {
            self.kids.get(&dir)?.iter().copied().find(|k| self.recs.get(k).is_some_and(|r| r.name.to_lowercase() == name))
        })
    }

    /// Files of `least` bytes and more below `dir`, in groups of one size. Without the folders of Windows and of programs.
    pub(crate) fn alike(&self, dir: u32, drive: char, least: u64) -> Vec<(u64, Vec<Candidate>)> {
        let out: Vec<u32> = left_out(&path_of(&self.recs, dir, drive).0).iter().filter(|p| p.starts_with(drive.to_ascii_lowercase())).filter_map(|p| self.at(p)).collect();
        let (mut dirs, mut files) = (vec![dir], vec![]);
        while let Some(d) = dirs.pop() {
            for &id in self.kids.get(&d).into_iter().flatten() {
                let Some(r) = self.recs.get(&id) else { continue };
                if !r.dir { files.push((r.logical, id)); }
                else if id != dir && !out.contains(&id) { dirs.push(id); } // `dir` again: a loop in damaged metadata
            }
        }
        let path = |id| Candidate { id, path: path_of(&self.recs, id, drive).0 };
        same_size(files.into_iter(), least).into_iter().map(|(size, ids)| (size, ids.into_iter().map(path).collect())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::build;
    use winrust_common::mft::Rec;

    #[test]
    fn files_of_one_size_outside_windows_are_candidates() {
        let f = |parent, name: &str, logical| Rec { parent, name: name.into(), dir: logical == 0, alloc: logical, logical };
        let t = build([(10, f(ROOT, "Windows", 0)), (11, f(10, "a", 7)), (12, f(ROOT, "Docs", 0)), (13, f(12, "b", 7)), (14, f(12, "sub", 0)), (15, f(14, "c", 7)), (16, f(12, "d", 9)),
            (17, f(ROOT, "e", 7)), (18, f(10, "f", 7)), (20, f(21, "p", 0)), (21, f(20, "q", 0))].into_iter().collect());
        let ids = |dir, least| { let mut v: Vec<(u32, String)> = t.alike(dir, 'X', least).into_iter().flat_map(|g| g.1).map(|c| (c.id, c.path)).collect(); v.sort(); v };
        assert_eq!(ids(ROOT, 1), [(13, r"X:\Docs\b".into()), (15, r"X:\Docs\sub\c".into()), (17, r"X:\e".into())]);
        assert_eq!(ids(12, 1).len(), 2);
        assert_eq!(ids(10, 1).len(), 2, "Windows itself was asked for");
        assert!(ids(ROOT, 8).is_empty() && ids(20, 1).is_empty());
        assert_eq!((t.at(r"x:\docs\sub"), t.at(r"x:\"), t.at(r"x:\no\sub")), (Some(14), Some(ROOT), None));
    }
}

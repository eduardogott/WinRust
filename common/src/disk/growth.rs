//! What grew and what shrank since an earlier scan. A change is counted once, at the deepest folder it can be pinned to: a
//! folder is in the list for what changed in it apart from the folders below it that are in the list themselves.
use super::folders::{FLOOR, Folders, MAX_DEPTH, usable};
use std::collections::HashMap;

/// Changes below this are left to the folder above.
const LEAST: u64 = FLOOR;
/// Changes kept of each kind, growth and shrinkage.
const MAX: usize = 1000;

/// The scan of now: the size of an id, and the folders right in it as (id, name).
pub trait Now {
    fn size(&self, id: u32) -> u64;
    fn folders(&self, id: u32) -> Vec<(u32, &str)>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// None: the folder is not there any more.
    pub id: Option<u32>,
    /// Without the drive, `a\b`; empty for the drive itself.
    pub path: String,
    /// None: it did not exist, or was too small to be written down.
    pub then: Option<u64>,
    pub now: u64,
    /// Folders below it have lines of their own, and `then` and `now` are without them.
    pub rest: bool,
}

impl Change {
    pub fn diff(&self) -> i64 {
        let d = self.now as i128 - self.then.unwrap_or(0) as i128;
        d.clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }
}

struct Walk<'a, N> { old: &'a Folders, now: &'a N, out: Vec<Change> }

/// The biggest growth first, then what shrank, the most first.
pub fn compare(old: &Folders, now: &impl Now, root: u32) -> Vec<Change> {
    let mut w = Walk { old, now, out: vec![] };
    w.both(0, root, "", 0);
    let (mut up, mut down): (Vec<_>, Vec<_>) = w.out.into_iter().partition(|c| c.diff() > 0);
    for v in [&mut up, &mut down] {
        v.sort_by(|a, b| b.diff().unsigned_abs().cmp(&a.diff().unsigned_abs()).then_with(|| a.path.cmp(&b.path)));
        v.truncate(MAX);
    }
    up.append(&mut down);
    up
}

fn join(dir: &str, name: &str) -> String { if dir.is_empty() { name.into() } else { format!(r"{dir}\{name}") } }

/// The one of `kids` (what, size) that holds nearly all of `size`.
fn nearly_all<T>(kids: impl Iterator<Item = (T, u64)>, size: u64) -> Option<(T, u64)> { kids.max_by_key(|k| k.1).filter(|k| k.1 >= size - size / 10) }

impl<N: Now> Walk<'_, N> {
    /// Compares a folder that is in both scans. Returns what it had then and has now that no line speaks for yet, and whether
    /// there is a line for something in it.
    fn both(&mut self, o: usize, id: u32, path: &str, depth: usize) -> (u64, u64, bool) {
        let (old, now) = (self.old, self.now);
        let (mut then, mut size, mut listed) = (old.all[o].size, now.size(id), false);
        let mut here: HashMap<String, (u32, &str)> = HashMap::new();
        if depth < MAX_DEPTH {
            for (kid, name) in now.folders(id) { if usable(name) { here.entry(name.to_lowercase()).or_insert((kid, name)); } }
        }
        for &k in &old.all[o].kids {
            let f = &old.all[k];
            let at = join(path, &f.name);
            if let Some((kid, name)) = here.remove(&f.name.to_lowercase()) {
                let whole = now.size(kid);
                let (t, n, l) = self.both(k, kid, &join(path, name), depth + 1);
                (then, size, listed) = (then.saturating_sub(f.size - t), size.saturating_sub(whole - n), listed | l);
            } else if f.size >= LEAST {
                then = then.saturating_sub(self.gone(k, at));
                listed = true;
            }
        }
        for (kid, name) in here.into_values() {
            // it may have been there, just below the floor: only what must be growth counts as such
            if now.size(kid) >= old.floor.saturating_add(LEAST) {
                size = size.saturating_sub(self.added(kid, join(path, name), depth + 1));
                listed = true;
            }
        }
        if size.abs_diff(then) < LEAST { return (then, size, listed); }
        self.out.push(Change { id: Some(id), path: path.into(), then: Some(then), now: size, rest: listed });
        (0, 0, true)
    }

    /// A folder that is only in the old scan. Returns the bytes its line speaks for.
    fn gone(&mut self, mut k: usize, mut path: String) -> u64 {
        while let Some((d, _)) = nearly_all(self.old.all[k].kids.iter().map(|&d| (d, self.old.all[d].size)), self.old.all[k].size) {
            path = join(&path, &self.old.all[d].name);
            k = d;
        }
        let size = self.old.all[k].size;
        self.out.push(Change { id: None, path, then: Some(size), now: 0, rest: false });
        size
    }

    /// The same for one that is only in the new scan.
    fn added(&mut self, mut id: u32, mut path: String, mut depth: usize) -> u64 {
        let now = self.now;
        while let Some(((kid, name), _)) = nearly_all(now.folders(id).into_iter().map(|f| (f, now.size(f.0))), now.size(id)).filter(|k| depth < MAX_DEPTH && usable(k.0.1)) {
            path = join(&path, name);
            (id, depth) = (kid, depth + 1);
        }
        let size = now.size(id);
        self.out.push(Change { id: Some(id), path, then: None, now: size, rest: false });
        size
    }
}

#[cfg(test)]
mod tests {
    use super::{super::folders::tests::tree, *};
    use crate::mft::{ROOT, Rec};

    struct Scan(HashMap<u32, Rec>, HashMap<u32, u64>);
    impl Now for Scan {
        fn size(&self, id: u32) -> u64 { self.1.get(&id).copied().unwrap_or(0) }
        fn folders(&self, id: u32) -> Vec<(u32, &str)> { self.0.iter().filter(|(i, r)| r.parent == id && r.dir && **i != ROOT).map(|(i, r)| (*i, r.name.as_str())).collect() }
    }

    type List<'a> = &'a [(u32, u32, &'a str, u64)];

    /// (path, then, now, rest) in MB.
    fn run(old: List, new: List) -> Vec<(String, Option<u64>, u64, bool)> {
        let ((recs, tot), (now, sizes)) = (tree(old), tree(new));
        let total = |t: &HashMap<u32, u64>| t.get(&ROOT).copied().unwrap_or(0) as i64;
        let want = total(&sizes) - total(&tot);
        let v = compare(&Folders::of(&recs, &tot, 1), &Scan(now, sizes), ROOT);
        let sum: i64 = v.iter().map(Change::diff).sum();
        assert!((want - sum).unsigned_abs() < LEAST, "nothing is counted twice: {want} {sum}");
        v.into_iter().map(|c| (c.path, c.then.map(|t| t >> 20), c.now >> 20, c.rest)).collect()
    }

    #[test]
    fn growth_is_at_the_deepest_folder_and_not_at_its_parents() {
        let old = [(10, ROOT, "Users", 0), (11, 10, "me", 0), (12, 11, "Videos", 0), (13, 12, "a.mkv", 500), (14, 11, "Docs", 0), (15, 14, "b.bin", 300)];
        assert_eq!(run(&old, &old), []);
        let mut new = old.to_vec();
        new.push((16, 12, "c.mkv", 1000));
        assert_eq!(run(&old, &new), [(r"Users\me\Videos".into(), Some(500), 1500, false)]);
        new[5].3 = 100; // Docs shrank meanwhile
        new.push((17, 11, "loose.zip", 40)); // right in the profile
        new.push((18, ROOT, "page.sys", 5)); // not worth a line
        assert_eq!(run(&old, &new), [(r"Users\me\Videos".into(), Some(500), 1500, false), (r"Users\me".into(), Some(0), 40, true), (r"Users\me\Docs".into(), Some(300), 100, false)]);
    }

    #[test]
    fn many_small_changes_belong_to_the_folder_above() {
        let names: Vec<String> = (0..40).map(|i| format!("p{i}")).collect();
        let make = |mb: u64| -> Vec<(u32, u32, &str, u64)> {
            [(10, ROOT, "cache", 0)].into_iter().chain((0..40u32).flat_map(|i| [(100 + i, 10, names[i as usize].as_str(), 0), (200 + i, 100 + i, "f.bin", mb)])).collect()
        };
        assert_eq!(run(&make(20), &make(23)), [("cache".into(), Some(800), 920, false)]);
        // from just below the floor to just above it: not forty new folders
        assert_eq!(run(&make(9), &make(12)), [("cache".into(), Some(360), 480, false)]);
    }

    #[test]
    fn new_and_deleted_folders_are_one_line() {
        let base = [(10, ROOT, "Games", 0), (11, 10, "Old", 0), (12, 11, "Data", 0), (13, 12, "a.pak", 900), (14, 12, "Sub", 0), (15, 14, "b.pak", 300), (16, 11, "c.txt", 9)];
        let new = [(10, ROOT, "Games", 0), (31, 10, "New", 0), (32, 31, "x.pak", 700), (33, 31, "Maps", 0), (34, 33, "y.pak", 800)];
        assert_eq!(run(&base, &new), [(r"Games\New".into(), None, 1500, false), (r"Games\Old\Data".into(), Some(1200), 0, false)]);
        let renamed = [(10, ROOT, "GAMES", 0), (11, 10, "old", 0), (12, 11, "DATA", 0), (13, 12, "a.pak", 900), (14, 12, "Sub", 0), (15, 14, "b.pak", 300), (16, 11, "c.txt", 9)];
        assert_eq!(run(&base, &renamed), [], "the case of a name does not matter");
    }

    #[test]
    fn a_forged_snapshot_does_no_harm() {
        let big = u64::MAX;
        let t = format!("WinRust folder sizes 1\t5\t{FLOOR}\t{big}\n1\t{big}\ta\n2\t{big}\tb\n2\t{big}\tb\n1\t{big}\tA\n");
        let old = Folders::parse(&t).unwrap();
        let (recs, tot) = tree(&[(10, ROOT, "a", 0), (11, 10, "f.bin", 50)]);
        let v = compare(&old, &Scan(recs, tot), ROOT);
        assert!(!v.is_empty() && v[0].diff() <= 50 << 20 && v[v.len() - 1].diff() == i64::MIN);
        assert_eq!(compare(&old, &Scan(HashMap::new(), HashMap::new()), ROOT).iter().filter(|c| c.id.is_none()).count(), 2);
    }
}

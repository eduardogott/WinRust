//! Gives a batch of files their new names: all of them or none. Swaps and rings (a to b, b to a) go through temporary
//! names, and nothing is ever renamed onto another file.
use std::{collections::{HashMap, HashSet}, io, path::{Path, PathBuf}};

/// Why nothing was renamed. `stuck`: (old, now) of files that could not get their old name back either.
#[derive(Debug)]
pub(crate) struct Failed { pub(crate) text: String, pub(crate) stuck: Vec<(PathBuf, PathBuf)> }

fn key(p: &Path) -> String { p.to_string_lossy().to_lowercase() }

/// A name of our own next to `p`. It starts with the old one, so a file left with it after a power cut can still be told.
fn temporary(p: &Path, n: usize) -> PathBuf {
    let mut old = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    while old.encode_utf16().count() > 200 { old.pop(); }
    p.with_file_name(format!("{old}.~rename{}-{n}", std::process::id()))
}

/// Renames each (from, to). `mv` is one rename that must refuse an existing target; `go_on` is asked before each file with
/// the number done, and false stops. Ok(false): stopped, all names are the old ones again.
pub(crate) fn rename_all(pairs: &[(PathBuf, PathBuf)], mut mv: impl FnMut(&Path, &Path) -> io::Result<()>, mut go_on: impl FnMut(usize) -> bool) -> Result<bool, Failed> {
    let mut targets = HashSet::new();
    for (_, to) in pairs {
        if !targets.insert(key(to)) { return Err(Failed { text: super::taken_text(to), stuck: Vec::new() }); }
    }
    let mut now: Vec<PathBuf> = pairs.iter().map(|p| p.0.clone()).collect();
    let mut log: Vec<(usize, PathBuf)> = Vec::new(); // (item, the name it had before the step)
    let mut stop = None; // what ended it early: an error, or None in it for a cancel
    // first the names others of the batch need are cleared, then everyone takes the new one
    for step in 0..2 {
        for (i, (from, to)) in pairs.iter().enumerate() {
            let goal = if step == 1 { to.clone() } else if key(from) != key(to) && targets.contains(&key(from)) { temporary(from, i) } else { continue };
            if now[i] == goal { continue; }
            if !go_on(if step == 1 { i } else { 0 }) { stop = Some(None); break; }
            match mv(&now[i], &goal) {
                Ok(()) => log.push((i, std::mem::replace(&mut now[i], goal))),
                Err(e) => { stop = Some(Some(super::error_text(from, to, &e))); break; }
            }
        }
        if stop.is_some() { break; }
    }
    let Some(why) = stop else { return Ok(true) };
    let mut lost = HashMap::new(); // an item whose way back is blocked stays where it is
    for (i, before) in log.into_iter().rev() {
        if lost.contains_key(&i) { continue; }
        match mv(&now[i], &before) { Ok(()) => now[i] = before, Err(_) => { lost.insert(i, now[i].clone()); } }
    }
    let mut stuck: Vec<(usize, PathBuf)> = lost.into_iter().collect();
    stuck.sort_by_key(|s| s.0);
    let stuck: Vec<_> = stuck.into_iter().map(|(i, now)| (pairs[i].0.clone(), now)).collect();
    match why {
        None if stuck.is_empty() => Ok(false),
        why => Err(Failed { text: why.unwrap_or_default(), stuck }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    /// A folder in memory: name -> content. Refuses taken targets, letter case aside, like Windows.
    struct Disk { files: RefCell<BTreeMap<String, String>>, refuse: Vec<&'static str> }
    impl Disk {
        fn new(names: &[&str]) -> Self { Disk { files: RefCell::new(names.iter().map(|n| (n.to_string(), n.to_string())).collect()), refuse: vec![] } }
        fn mv(&self, a: &Path, b: &Path) -> io::Result<()> {
            let (a, b) = (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned());
            let mut f = self.files.borrow_mut();
            if self.refuse.contains(&b.as_str()) { return Err(io::ErrorKind::PermissionDenied.into()); }
            if a.to_lowercase() != b.to_lowercase() && f.keys().any(|k| k.to_lowercase() == b.to_lowercase()) { return Err(io::ErrorKind::AlreadyExists.into()); }
            let v = f.remove(&a).ok_or(io::ErrorKind::NotFound)?;
            f.insert(b, v);
            Ok(())
        }
        fn run(&self, pairs: &[(&str, &str)]) -> Result<bool, Failed> { rename_all(&paths(pairs), |a, b| self.mv(a, b), |_| true) }
        fn shows(&self, want: &[(&str, &str)]) { assert_eq!(*self.files.borrow(), want.iter().map(|(n, c)| (n.to_string(), c.to_string())).collect()); }
    }
    fn paths(p: &[(&str, &str)]) -> Vec<(PathBuf, PathBuf)> { p.iter().map(|(a, b)| (a.into(), b.into())).collect() }

    #[test]
    fn swaps_rings_chains_and_letter_case() {
        let d = Disk::new(&["a", "b", "c", "x", "y"]);
        assert!(d.run(&[("a", "b"), ("b", "c"), ("c", "a"), ("x", "y"), ("y", "z")]).unwrap());
        d.shows(&[("b", "a"), ("c", "b"), ("a", "c"), ("y", "x"), ("z", "y")]);
        let d = Disk::new(&["a", "B"]);
        assert!(d.run(&[("a", "b"), ("B", "A")]).unwrap());
        d.shows(&[("b", "a"), ("A", "B")]);
        let d = Disk::new(&["Name"]);
        assert!(d.run(&[("Name", "NAME")]).unwrap());
        d.shows(&[("NAME", "Name")]);
    }

    #[test]
    fn one_refusal_puts_every_name_back() {
        let all = [("a", "a"), ("b", "b"), ("c", "c"), ("old", "old")];
        let d = Disk::new(&["a", "b", "c", "old"]);
        let e = d.run(&[("a", "b"), ("b", "a"), ("c", "old")]).unwrap_err();
        assert!(e.stuck.is_empty() && !e.text.is_empty());
        d.shows(&all);
        let e = d.run(&[("a", "n"), ("b", "N")]).unwrap_err();
        assert!(e.stuck.is_empty());
        d.shows(&all);
        assert!(d.run(&[("a", "x"), ("gone", "y")]).is_err());
        d.shows(&all);
    }

    #[test]
    fn a_cancel_puts_every_name_back() {
        let d = Disk::new(&["a", "b", "c"]);
        let mut left = 3;
        let r = rename_all(&paths(&[("a", "b"), ("b", "a"), ("c", "d")]), |a, b| d.mv(a, b), |_| { left -= 1; left >= 0 });
        assert!(!r.unwrap());
        d.shows(&[("a", "a"), ("b", "b"), ("c", "c")]);
    }

    #[test]
    fn a_file_that_cannot_go_back_is_reported_under_the_name_it_has() {
        let mut d = Disk::new(&["a", "b"]);
        d.refuse = vec!["a", "z"];
        let e = d.run(&[("a", "x"), ("b", "z")]).unwrap_err();
        assert_eq!(e.stuck, paths(&[("a", "x")]));
        d.shows(&[("x", "a"), ("b", "b")]);
    }

    #[test]
    fn on_a_real_disk() {
        let dir = std::env::temp_dir().join(format!("rx-batch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["a.txt", "b.txt", "keep.txt"] { std::fs::write(dir.join(n), n).unwrap(); }
        let p = |a: &str, b: &str| (dir.join(a), dir.join(b));
        let mv = |a: &Path, b: &Path| crate::recycle::move_no_replace(a, b);
        assert!(rename_all(&[p("a.txt", "b.txt"), p("b.txt", "a.txt")], mv, |_| true).unwrap());
        let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
        assert_eq!((read("a.txt"), read("b.txt")), ("b.txt".into(), "a.txt".into()));
        assert!(rename_all(&[p("a.txt", "new.txt"), p("b.txt", "keep.txt")], mv, |_| true).is_err());
        assert_eq!((read("a.txt"), read("b.txt"), read("keep.txt")), ("b.txt".into(), "a.txt".into(), "keep.txt".into()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_temporary_name_fits() {
        assert!(temporary(&PathBuf::from("é".repeat(255)), 99_999).as_os_str().len() < 600);
        assert_eq!(temporary(Path::new("d/a.txt"), 3).file_name().unwrap().to_string_lossy(), format!("a.txt.~rename{}-3", std::process::id()));
    }
}

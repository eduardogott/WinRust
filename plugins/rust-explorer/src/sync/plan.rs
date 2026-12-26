//! What two scanned folders differ in and what is to be done about it. Pure.

use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf};

/// FAT keeps times to 2 seconds. FILETIME units.
const SLACK: u64 = 20_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Meta { pub(crate) dir: bool, pub(crate) size: u64, pub(crate) time: u64 }

/// Everything found under one folder, by its relative path in lower case (names are compared as Windows does).
#[derive(Debug, Default)]
pub(crate) struct Scan {
    pub(crate) items: BTreeMap<String, (PathBuf, Meta)>,
    /// Paths about which nothing is known (no access, partly read, a link): nothing at or below them may be touched.
    pub(crate) unknown: BTreeMap<String, (PathBuf, Why)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Why { NoAccess, Link, SameName, BadName, Unread }

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State { OnlyLeft, OnlyRight, NewerLeft, NewerRight, Differs, Same, Kind, Unknown(Why) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act { Nothing, CopyRight, CopyLeft, DeleteLeft, DeleteRight }

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Preset { MirrorRight, MirrorLeft, Both, Nothing }

#[derive(Clone, Debug)]
pub(crate) struct Item { pub(crate) rel: PathBuf, pub(crate) left: Option<Meta>, pub(crate) right: Option<Meta>, pub(crate) state: State, pub(crate) act: Act }

/// `key` or one of the folders it is in.
fn covered(set: &BTreeSet<&str>, key: &str) -> bool {
    set.contains(key) || key.match_indices('\\').any(|(i, _)| set.contains(&key[..i])) || set.contains("")
}

/// Size and time only.
pub(crate) fn by_stamp(l: Meta, r: Meta) -> State {
    let newer = l.time.abs_diff(r.time) > SLACK;
    match (newer, l.size == r.size) {
        (false, true) => State::Same,
        (false, false) => State::Differs,
        (true, _) if l.time > r.time => State::NewerLeft,
        (true, _) => State::NewerRight,
    }
}

/// The rows: every file of either side, and the folders only one side has (so that empty ones count too).
pub(crate) fn compare(l: &Scan, r: &Scan) -> Vec<Item> {
    let mut blocked: BTreeSet<&str> = l.unknown.keys().chain(r.unknown.keys()).map(String::as_str).collect();
    let keys: BTreeSet<&String> = l.items.keys().chain(r.items.keys()).collect();
    for k in &keys {
        if let (Some(a), Some(b)) = (l.items.get(*k), r.items.get(*k)) { if a.1.dir != b.1.dir { blocked.insert(k); } }
    }
    let mut out = Vec::new();
    for k in &keys {
        let (a, b) = (l.items.get(*k), r.items.get(*k));
        let Some(rel) = a.or(b).map(|i| i.0.clone()) else { continue };
        let (left, right) = (a.map(|i| i.1), b.map(|i| i.1));
        let state = match (left, right) {
            (Some(x), Some(y)) if x.dir != y.dir => State::Kind,
            _ if covered(&blocked, k) => continue, // shown once, by the row of what blocks it
            (Some(x), Some(_)) if x.dir => continue,
            (Some(x), Some(y)) => by_stamp(x, y),
            (Some(_), None) => State::OnlyLeft,
            _ => State::OnlyRight,
        };
        out.push(Item { rel, left, right, state, act: Act::Nothing });
    }
    for (k, (rel, why)) in l.unknown.iter().chain(r.unknown.iter().filter(|(k, _)| !l.unknown.contains_key(*k))) {
        let (left, right) = (l.items.get(k).map(|i| i.1), r.items.get(k).map(|i| i.1));
        out.push(Item { rel: rel.clone(), left, right, state: State::Unknown(*why), act: Act::Nothing });
    }
    out.sort_by_cached_key(|i| i.rel.to_string_lossy().to_lowercase());
    out
}

/// What may be chosen for a row.
pub(crate) fn allowed(i: &Item, act: Act) -> bool {
    if matches!(i.state, State::Kind | State::Unknown(_) | State::Same) { return act == Act::Nothing; }
    match act {
        Act::Nothing => true,
        Act::CopyRight => i.left.is_some(),
        Act::CopyLeft => i.right.is_some(),
        Act::DeleteLeft => i.left.is_some() && i.right.is_none(),
        Act::DeleteRight => i.right.is_some() && i.left.is_none(),
    }
}

pub(crate) fn preset(i: &Item, p: Preset) -> Act {
    let act = match (p, i.state) {
        (Preset::Nothing, _) => Act::Nothing,
        (Preset::MirrorRight, State::OnlyRight) => Act::DeleteRight,
        (Preset::MirrorRight, _) => Act::CopyRight,
        (Preset::MirrorLeft, State::OnlyLeft) => Act::DeleteLeft,
        (Preset::MirrorLeft, _) => Act::CopyLeft,
        (Preset::Both, State::OnlyLeft | State::NewerLeft) => Act::CopyRight,
        (Preset::Both, State::OnlyRight | State::NewerRight) => Act::CopyLeft,
        (Preset::Both, _) => Act::Nothing,
    };
    if allowed(i, act) { act } else { Act::Nothing }
}

/// Space: the next action the row may have.
pub(crate) fn cycle(i: &Item) -> Act {
    const ALL: [Act; 5] = [Act::Nothing, Act::CopyRight, Act::CopyLeft, Act::DeleteLeft, Act::DeleteRight];
    let at = ALL.iter().position(|&a| a == i.act).unwrap_or(0);
    (1..=ALL.len()).map(|k| ALL[(at + k) % ALL.len()]).find(|&a| allowed(i, a)).unwrap_or(Act::Nothing)
}

/// The Delete key: only the side that has the file alone can lose it.
pub(crate) fn delete(i: &Item) -> Act { if i.left.is_none() { Act::DeleteRight } else { Act::DeleteLeft } }

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Summary { pub(crate) new: usize, pub(crate) over: usize, pub(crate) delete: usize, pub(crate) bytes: u64, pub(crate) lost_left: usize, pub(crate) lost_right: usize }

/// `lost_*`: files of that side that are deleted or overwritten.
pub(crate) fn summary(items: &[Item]) -> Summary {
    let mut s = Summary::default();
    for i in items {
        let (from, to, right) = match i.act {
            Act::Nothing => continue,
            Act::DeleteLeft => { s.delete += 1; if i.left.is_some_and(|m| !m.dir) { s.lost_left += 1; } continue; }
            Act::DeleteRight => { s.delete += 1; if i.right.is_some_and(|m| !m.dir) { s.lost_right += 1; } continue; }
            Act::CopyRight => (i.left, i.right, true),
            Act::CopyLeft => (i.right, i.left, false),
        };
        let Some(from) = from else { continue };
        if to.is_some() { s.over += 1; if right { s.lost_right += 1; } else { s.lost_left += 1; } } else { s.new += 1; }
        if !from.dir { s.bytes = s.bytes.saturating_add(from.size); }
    }
    s
}

/// `a` is `b`, lies in it, or holds it (by names, case aside).
pub(crate) fn nested(a: &str, b: &str) -> bool {
    let norm = |p: &str| format!("{}\\", p.trim_end_matches('\\').to_lowercase());
    let (a, b) = (norm(a), norm(b));
    a.starts_with(&b) || b.starts_with(&a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(size: u64, secs: u64) -> Meta { Meta { dir: false, size, time: secs * 10_000_000 } }
    const D: Meta = Meta { dir: true, size: 0, time: 0 };
    fn scan(items: &[(&str, Meta)], unknown: &[&str]) -> Scan {
        Scan {
            items: items.iter().map(|(p, m)| (p.to_lowercase(), (PathBuf::from(p), *m))).collect(),
            unknown: unknown.iter().map(|p| (p.to_lowercase(), (PathBuf::from(p), Why::NoAccess))).collect(),
        }
    }
    fn states(v: &[Item]) -> Vec<(String, State)> { v.iter().map(|i| (i.rel.to_string_lossy().into_owned(), i.state)).collect() }

    #[test]
    fn size_and_time_with_the_slack_of_fat() {
        assert_eq!(by_stamp(m(1, 100), m(1, 102)), State::Same);
        assert_eq!(by_stamp(m(1, 100), m(2, 101)), State::Differs);
        assert_eq!(by_stamp(m(1, 103), m(1, 100)), State::NewerLeft);
        assert_eq!(by_stamp(m(2, 100), m(1, 103)), State::NewerRight);
    }

    #[test]
    fn what_one_side_could_not_read_is_never_only_there() {
        let l = scan(&[("Sub", D)], &["Sub"]);
        let r = scan(&[("sub", D), (r"sub\a", m(1, 1)), ("x", m(1, 1))], &[]);
        let v = compare(&l, &r);
        assert_eq!(states(&v), [("Sub".to_string(), State::Unknown(Why::NoAccess)), ("x".into(), State::OnlyRight)]);
        assert_eq!(preset(&v[0], Preset::MirrorRight), Act::Nothing);
        assert_eq!(preset(&v[0], Preset::MirrorLeft), Act::Nothing);
    }

    #[test]
    fn a_file_against_a_folder_is_left_alone_with_all_in_it() {
        let v = compare(&scan(&[("a", m(1, 1))], &[]), &scan(&[("A", D), (r"A\b", m(1, 1))], &[]));
        assert_eq!(states(&v), [("a".to_string(), State::Kind)]);
        assert!([Preset::MirrorRight, Preset::MirrorLeft, Preset::Both].iter().all(|p| preset(&v[0], *p) == Act::Nothing));
    }

    #[test]
    fn presets_and_their_counts() {
        let l = scan(&[("new", m(5, 1)), ("upd", m(7, 100)), ("same", m(1, 1)), ("empty", D)], &[]);
        let r = scan(&[("upd", m(3, 1)), ("same", m(1, 1)), ("old", m(9, 1))], &[]);
        let mut v = compare(&l, &r);
        for i in &mut v { i.act = preset(i, Preset::MirrorRight); }
        assert_eq!(summary(&v), Summary { new: 2, over: 1, delete: 1, bytes: 12, lost_left: 0, lost_right: 2 });
        for i in &mut v { i.act = preset(i, Preset::Both); }
        assert_eq!(summary(&v), Summary { new: 3, over: 1, delete: 0, bytes: 21, lost_left: 0, lost_right: 1 });
        assert!(v.iter().all(|i| !matches!(i.act, Act::DeleteLeft | Act::DeleteRight)));
    }

    #[test]
    fn a_folder_in_the_other_is_refused() {
        assert!(nested(r"C:\A", r"c:\a\"));
        assert!(nested(r"C:\a\b", r"C:\A"));
        assert!(nested("C:\\", r"C:\a"));
        assert!(!nested(r"C:\ab", r"C:\a"));
    }
}

//! The list of tagged files as data: what the file on disk says and what a rename, a move or a copy does to it. Pure.
//!
//! One line per file, fields between tabs: file id, state, path, tags. A path or a tag can hold no tab.
//! The state is `-`, or the day (since 1970) the file was first missed, with `!` when the file itself could not take the tags.

use super::names;
use std::collections::BTreeMap;

const HEADER: &str = "# WinRust file tags v1";
const ANY_HEADER: &str = "# WinRust file tags v";
const END: &str = "# end";
pub(crate) const MAX_FILES: usize = 100_000;
pub(super) const KEEP_DAYS: u32 = 60; // a file that was not found stays in the list this long: it may come back

/// Volume and number of a file: it keeps them when it is renamed or moved on its drive.
pub(crate) type FileId = (u64, u128);

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Entry {
    pub(crate) path: String,
    pub(crate) id: Option<FileId>,
    pub(crate) gone: Option<u32>,
    pub(crate) only_here: bool, // the tags in the file, if it has any, are older than these
    pub(crate) tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Index { files: BTreeMap<String, Entry> }

/// Why a file is no list of tags.
#[derive(Debug, PartialEq)]
pub(super) enum Bad { Newer, Damaged(Index) } // Damaged: what could still be read

fn key(path: &str) -> String { path.trim_end_matches('\\').to_lowercase() }

fn parse(line: &str) -> Option<Entry> {
    let mut f = line.split('\t');
    let (id, state, path) = (f.next()?, f.next()?, f.next()?);
    let id = match id {
        "-" => None,
        id => { let (v, n) = id.split_once(':')?; Some((u64::from_str_radix(v, 16).ok()?, u128::from_str_radix(n, 16).ok()?)) }
    };
    let (only_here, day) = state.strip_prefix('!').map_or((false, state), |d| (true, d));
    let gone = if day == "-" { None } else { Some(day.parse().ok()?) };
    if path.is_empty() || path.chars().any(char::is_control) { return None; }
    let mut tags = Vec::new();
    for t in f { if names::clean(t).as_deref() != Some(t) || !names::add(&mut tags, t) { return None; } }
    (!tags.is_empty() || only_here).then(|| Entry { path: path.to_string(), id, gone, only_here, tags })
}

impl Index {
    pub(super) fn decode(bytes: &[u8]) -> Result<Index, Bad> {
        let text = String::from_utf8_lossy(bytes);
        let cut = text.rfind('\n').map_or(0, |n| n + 1); // a line without an end was not written to its end
        let mut lines = text[..cut].trim_start_matches('\u{FEFF}').lines();
        let first = lines.next().unwrap_or_default();
        let known = first == HEADER;
        if !known && text.trim_start_matches('\u{FEFF}').lines().next().is_some_and(|l| l != HEADER && l.starts_with(ANY_HEADER)) { return Err(Bad::Newer); }
        let (mut index, mut whole, mut ended) = (Index::default(), known, false);
        for line in lines {
            if line.starts_with('#') { ended |= line == END; continue; }
            match parse(line) {
                Some(e) if !ended && index.files.len() < MAX_FILES => { index.files.insert(key(&e.path), e); }
                _ => whole = false,
            }
        }
        if whole && ended { Ok(index) } else { Err(Bad::Damaged(index)) }
    }

    pub(super) fn encode(&self) -> String {
        let mut out = format!("{HEADER}\n");
        for e in self.files.values() {
            out += &e.id.map_or("-".to_string(), |(v, n)| format!("{v:x}:{n:x}"));
            out += if e.only_here { "\t!" } else { "\t" };
            out += &e.gone.map_or("-".to_string(), |d| d.to_string());
            out += "\t";
            out += &e.path;
            for t in &e.tags { out += "\t"; out += t; }
            out += "\n";
        }
        out + END + "\n"
    }

    /// Takes over the files of `other` that this list does not have.
    pub(super) fn fill_from(&mut self, other: Index) { for (k, e) in other.files { self.files.entry(k).or_insert(e); } }

    pub(crate) fn len(&self) -> usize { self.files.len() }
    pub(crate) fn get(&self, path: &str) -> Option<&Entry> { self.files.get(&key(path)) }
    pub(crate) fn tags(&self, path: &str) -> &[String] { self.get(path).map_or(&[], |e| &e.tags) }
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Entry> { self.files.values() }
    pub(crate) fn remove(&mut self, path: &str) -> Option<Entry> { self.files.remove(&key(path)) }

    /// Puts `e` in, in the place of what was known about its path. False: the list is full.
    pub(crate) fn put(&mut self, e: Entry) -> bool {
        if e.tags.is_empty() && !e.only_here { self.remove(&e.path); return true; }
        let key = key(&e.path);
        if self.files.len() >= MAX_FILES && !self.files.contains_key(&key) { return false; }
        self.files.insert(key, e);
        true
    }

    /// Every entry that is `path` or lies in it.
    fn under(&self, path: &str) -> Vec<String> {
        let own = key(path);
        let inside = format!("{own}\\");
        let mut found: Vec<String> = self.files.range(inside.clone()..).map(|(k, _)| k).take_while(|k| k.starts_with(&inside)).cloned().collect();
        if self.files.contains_key(&own) { found.push(own); }
        found
    }

    /// The path `e` has once `from` is `to`.
    fn rebased(e: &Entry, from: &str, to: &str) -> String {
        // by characters: the lower case of a name can have another length
        let skip = from.trim_end_matches('\\').chars().count();
        to.trim_end_matches('\\').to_string() + &e.path.chars().skip(skip).collect::<String>()
    }

    /// Each first path and all in it is at the second one now. All at once: names can be swapped. True: something had tags.
    pub(crate) fn moved(&mut self, pairs: &[(&str, &str)]) -> bool {
        let mut moving = Vec::new();
        for (from, to) in pairs {
            for e in self.under(from).iter().filter_map(|k| self.files.remove(k)) { moving.push(Entry { path: Self::rebased(&e, from, to), gone: None, ..e }); }
        }
        let any = !moving.is_empty();
        for e in moving { self.files.insert(key(&e.path), e); }
        any
    }

    /// The tagged files of `from` have copies in `to`: these, with the tags they should have.
    pub(crate) fn copies(&self, from: &str, to: &str) -> Vec<(String, Vec<String>)> {
        self.under(from).iter().filter_map(|k| self.files.get(k)).filter(|e| !e.tags.is_empty()).map(|e| (Self::rebased(e, from, to), e.tags.clone())).collect()
    }

    /// Every tag of files that are there, by name, in the spelling met first.
    pub(crate) fn all_tags(&self) -> Vec<String> {
        let mut all = BTreeMap::new();
        for t in self.files.values().filter(|e| e.gone.is_none()).flat_map(|e| &e.tags) { all.entry(names::key(t)).or_insert_with(|| t.clone()); }
        all.into_values().collect()
    }

    /// Drops what has been missing for long. True: there was some.
    pub(super) fn prune(&mut self, today: u32) -> bool {
        let before = self.files.len();
        self.files.retain(|_, e| e.gone.is_none_or(|d| today.saturating_sub(d) <= KEEP_DAYS));
        self.files.len() != before
    }
}

/// `tags` with `from` spelled `to` (None: without it).
pub(crate) fn renamed(tags: &[String], from: &str, to: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    for t in tags {
        let new = if names::same(t, from) { to } else { Some(t.as_str()) };
        if let Some(new) = new { names::add(&mut out, new); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(path: &str, tags: &[&str]) -> Entry { Entry { path: path.into(), tags: tags.iter().map(|t| t.to_string()).collect(), ..Entry::default() } }
    fn index(files: &[(&str, &[&str])]) -> Index { let mut i = Index::default(); for (p, t) in files { assert!(i.put(e(p, t))); } i }
    fn paths(i: &Index) -> Vec<&str> { i.iter().map(|e| e.path.as_str()).collect() }

    #[test]
    fn the_file_says_the_same_after_a_round_trip() {
        let mut i = index(&[(r"C:\Счета\a.pdf", &["invoice", "2026"]), (r"D:\b #1", &["x y"])]);
        i.put(Entry { id: Some((0xABCD, u128::MAX)), gone: Some(20_000), only_here: true, ..e(r"\\nas\share\c", &["z"]) });
        i.put(Entry { only_here: true, ..e(r"C:\untagged but read-only", &[]) });
        assert_eq!(Index::decode(i.encode().as_bytes()), Ok(i));
        assert_eq!(Index::decode(Index::default().encode().as_bytes()), Ok(Index::default()));
    }

    #[test]
    fn a_damaged_file_gives_what_is_left_of_it_and_a_newer_one_is_left_alone() {
        let i = index(&[(r"C:\a", &["one"]), (r"C:\b", &["two"])]);
        let text = i.encode();
        assert_eq!(Index::decode(text.replace("# end\n", "").as_bytes()), Err(Bad::Damaged(i.clone()))); // cut off
        let Err(Bad::Damaged(rest)) = Index::decode(text.replace("\tone", "\to\u{1}ne").as_bytes()) else { panic!() };
        assert_eq!(paths(&rest), [r"C:\b"]);
        for junk in [&b""[..], b"\0\0\0\0", &[0xFF; 100], b"# WinRust file tags v1", b"zz\tzz\tzz\n\t\t\n"] { assert!(matches!(Index::decode(junk), Err(Bad::Damaged(_))), "{junk:?}"); }
        assert_eq!(Index::decode(b"# WinRust file tags v2\nwhatever"), Err(Bad::Newer));
    }

    #[test]
    fn a_renamed_folder_takes_its_files_along_and_no_neighbour() {
        let mut i = index(&[(r"C:\İş\a", &["1"]), (r"C:\İş\sub\b", &["2"]), (r"C:\İş 2\c", &["3"]), (r"C:\İş", &["4"])]);
        assert!(i.moved(&[(r"c:\İŞ", r"D:\work")]));
        assert_eq!(i.tags(r"d:\WORK\sub\b"), ["2"]);
        assert_eq!(i.tags(r"D:\work\a"), ["1"]);
        assert_eq!(i.tags(r"D:\work"), ["4"]);
        assert_eq!(i.tags(r"C:\İş 2\c"), ["3"]);
        assert_eq!(i.len(), 4);
        assert!(!i.moved(&[(r"C:\nothing", r"C:\else")]));
        assert!(i.moved(&[(r"D:\work\a", r"D:\work\A.txt")]));
        assert!(i.moved(&[(r"D:\work\A.txt", r"D:\work\a.TXT")])); // only the case
        assert_eq!(i.get(r"d:\work\a.txt").unwrap().path, r"D:\work\a.TXT");
        assert!(i.moved(&[(r"D:\work\a.txt", r"D:\work\sub\b"), (r"D:\work\sub\b", r"D:\work\a.txt")])); // swapped
        assert_eq!((i.tags(r"D:\work\sub\b"), i.tags(r"D:\work\a.txt")), (&["1".to_string()][..], &["2".to_string()][..]));
    }

    #[test]
    fn copies_get_the_tags_of_their_originals() {
        let i = index(&[(r"C:\a\x", &["1"]), (r"C:\a", &["2"]), (r"C:\ab", &["3"])]);
        let mut c = i.copies(r"C:\a", r"E:\");
        c.sort();
        assert_eq!(c, [("E:".to_string(), vec!["2".to_string()]), (r"E:\x".to_string(), vec!["1".to_string()])]);
    }

    #[test]
    fn the_list_of_tags_has_each_once_and_none_of_files_that_are_gone() {
        let mut i = index(&[(r"C:\a", &["Beta", "alpha"]), (r"C:\b", &["beta"])]);
        i.put(Entry { gone: Some(1), ..e(r"C:\c", &["lost"]) });
        assert_eq!(i.all_tags(), ["alpha", "Beta"]);
        assert!(!i.prune(1 + KEEP_DAYS));
        assert!(i.prune(2 + KEEP_DAYS));
        assert_eq!(i.len(), 2);
    }

    #[test]
    fn a_tag_renamed_onto_another_does_not_come_twice() {
        let tags = ["a".to_string(), "b".into(), "c".into()];
        assert_eq!(renamed(&tags, "A", Some("c")), ["c", "b"]);
        assert_eq!(renamed(&tags, "b", None), ["a", "c"]);
        assert_eq!(renamed(&tags, "a", Some("A")), ["A", "b", "c"]);
    }
}

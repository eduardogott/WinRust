//! What each file of a batch rename will be called, and which of the new names cannot be used. No Windows calls.
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Case { #[default] Keep, Lower, Upper, Title }

impl Case {
    /// The next one of the switch in the dialog; an extension has no title case.
    pub(super) fn next(self, title: bool) -> Self {
        match self { Case::Keep => Case::Lower, Case::Lower => Case::Upper, Case::Upper if title => Case::Title, _ => Case::Keep }
    }

    fn apply(self, s: &str) -> String {
        match self {
            Case::Keep => s.to_string(),
            Case::Lower => s.to_lowercase(),
            Case::Upper => s.to_uppercase(),
            Case::Title => {
                let mut inside = false;
                s.chars().flat_map(|c| {
                    let first = !inside && c.is_alphanumeric();
                    inside = c.is_alphanumeric() || (inside && c == '\'');
                    if first { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() }
                }).collect()
            }
        }
    }
}

/// The dialog's fields.
#[derive(Clone, Debug, Default)]
pub(super) struct Rules {
    pub(super) pattern: String, // "" = "{name}"; also {n} and {n:3}
    pub(super) start: u64,
    pub(super) find: String,
    pub(super) with: String,
    pub(super) match_case: bool,
    pub(super) case: Case,
    pub(super) ext: String, // "" = as it is, "." = none
    pub(super) ext_case: Case,
}

/// `name` without its extension, and the extension with its dot. A folder has none, nor has ".gitignore".
fn split(name: &str, is_dir: bool) -> (&str, &str) {
    match name.rfind('.') { Some(i) if !is_dir && i > 0 => name.split_at(i), _ => (name, "") }
}

/// Shortcuts stop working under another extension, and the list does not show theirs.
fn fixed_ext(ext: &str) -> bool { [".lnk", ".url", ".pif"].iter().any(|e| e.eq_ignore_ascii_case(ext)) }

/// Replaces each `find` in `s`.
fn replace(s: &str, find: &str, with: &str, match_case: bool) -> String {
    if find.is_empty() { return s.to_string(); }
    if match_case { return s.replace(find, with); }
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(c) = rest.chars().next() {
        match prefix(rest, find) {
            Some(n) => { out += with; rest = &rest[n..]; }
            None => { out.push(c); rest = &rest[c.len_utf8()..]; }
        }
    }
    out
}

/// The length of the start of `s` that is `find`, letter case aside.
fn prefix(s: &str, find: &str) -> Option<usize> {
    let mut it = s.char_indices();
    for f in find.chars() {
        let (_, c) = it.next()?;
        if c != f && !c.to_lowercase().eq(f.to_lowercase()) { return None; }
    }
    Some(it.next().map_or(s.len(), |(i, _)| i))
}

/// The pattern with {name}, {n} and {n:3} filled in. Other braces are text.
fn fill(pattern: &str, stem: &str, n: u64) -> String {
    if pattern.trim().is_empty() { return stem.to_string(); }
    let (mut out, mut rest) = (String::new(), pattern);
    while let Some(i) = rest.find('{') {
        out += &rest[..i];
        rest = &rest[i..];
        let field = rest.find('}').map(|e| (&rest[1..e], e + 1)).and_then(|(f, len)| {
            let text = match f {
                "name" => stem.to_string(),
                "n" => n.to_string(),
                _ => { let digits: usize = f.strip_prefix("n:")?.parse().ok()?; format!("{n:0w$}", w = digits.min(20)) }
            };
            Some((text, len))
        });
        match field {
            Some((text, len)) => { out += &text; rest = &rest[len..]; }
            None => { out.push('{'); rest = &rest[1..]; }
        }
    }
    out + rest
}

/// What item number `i` (from 0) of the selection will be called.
pub(super) fn new_name(r: &Rules, name: &str, is_dir: bool, i: usize) -> String {
    let (stem, ext) = split(name, is_dir);
    let stem = r.case.apply(&replace(&fill(&r.pattern, stem, r.start.saturating_add(i as u64)), &r.find, &r.with, r.match_case));
    let ext = if is_dir || fixed_ext(ext) { ext.to_string() } else {
        match r.ext.trim().trim_start_matches('.') {
            "" if r.ext.trim() == "." => String::new(),
            "" => r.ext_case.apply(ext),
            e => format!(".{e}"),
        }
    };
    let new = stem + &ext;
    // Windows drops these; a name that has them stays as it is unless something else changes
    if new == name { new } else { new.trim_start().trim_end_matches(['.', ' ']).to_string() }
}

/// What is wrong with a new name, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark { Same, New, Illegal, Taken }

fn illegal(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    name.is_empty() || name.encode_utf16().count() > 255 || crate::ui::has_invalid_name_chars(name) || winrust_common::files::is_device_name(stem)
}

/// One item: its folder, its name, and the name it gets.
pub(super) struct Item<'a> { pub(super) dir: &'a str, pub(super) old: &'a str, pub(super) new: &'a str }

/// Names are compared the way Windows does, letter case aside.
pub(super) fn key(dir: &str, name: &str) -> (String, String) { (dir.to_lowercase(), name.to_lowercase()) }

/// `taken`: the names there are in the folders now, as `key`s (empty while they are being read).
pub(super) fn check(items: &[Item], taken: &HashSet<(String, String)>) -> Vec<Mark> {
    let mut uses: HashMap<(String, String), u32> = HashMap::with_capacity(items.len());
    for i in items { *uses.entry(key(i.dir, i.new)).or_default() += 1; }
    let leaving: HashSet<(String, String)> = items.iter().map(|i| key(i.dir, i.old)).collect();
    items.iter().map(|i| {
        if i.new == i.old { return Mark::Same; }
        if illegal(i.new) { return Mark::Illegal; }
        let k = key(i.dir, i.new);
        // the name of another item of the batch is free once that one has its new name; one that keeps it counts in `uses`
        if uses[&k] > 1 || (taken.contains(&k) && !leaving.contains(&k)) { Mark::Taken } else { Mark::New }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(f: impl FnOnce(&mut Rules)) -> Rules { let mut r = Rules { start: 1, ..Default::default() }; f(&mut r); r }

    #[test]
    fn the_pattern_fills_in_name_and_counter() {
        let r = rules(|r| r.pattern = "Photo {n:3}".into());
        assert_eq!(new_name(&r, "IMG_1.JPG", false, 0), "Photo 001.JPG");
        assert_eq!(new_name(&r, "IMG_2.JPG", false, 1233), "Photo 1234.JPG");
        let r = rules(|r| { r.pattern = "{n} {name} {x} {n:z} {".into(); r.start = 9; });
        assert_eq!(new_name(&r, "a.b.txt", false, 1), "10 a.b {x} {n:z} {.txt");
        assert_eq!(new_name(&rules(|r| r.pattern = "{n:99999}".into()), "a", false, 0).len(), 20);
        assert_eq!(new_name(&rules(|_| ()), "a.txt", false, 5), "a.txt", "no pattern: the name");
        assert_eq!(new_name(&rules(|r| { r.pattern = "{n}".into(); r.start = u64::MAX; }), "a", false, 5), u64::MAX.to_string());
        assert_eq!(new_name(&rules(|r| r.pattern = "{name}".into()), "{n}.txt", false, 0), "{n}.txt", "a name is not read as a pattern");
    }

    #[test]
    fn find_and_replace_with_and_without_letter_case() {
        let r = rules(|r| { r.find = "img".into(); r.with = "Pic".into(); });
        assert_eq!(new_name(&r, "IMG_img.img", false, 0), "Pic_Pic.img", "the extension is not searched");
        let r = rules(|r| { r.find = "img".into(); r.match_case = true; });
        assert_eq!(new_name(&r, "IMG_img.png", false, 0), "IMG_.png");
        assert_eq!(replace("İstanbul ÇAY", "çay", "tea", false), "İstanbul tea");
        assert_eq!(replace("aaa", "aa", "b", false), "ba");
    }

    #[test]
    fn letter_case_and_extension() {
        assert_eq!(new_name(&rules(|r| r.case = Case::Title), "the OLD man's boat.TXT", false, 0), "The Old Man's Boat.TXT");
        assert_eq!(new_name(&rules(|r| { r.case = Case::Upper; r.ext_case = Case::Lower; }), "ab.JPG", false, 0), "AB.jpg");
        assert_eq!(new_name(&rules(|r| r.ext = ".md".into()), "a.txt", false, 0), "a.md");
        assert_eq!(new_name(&rules(|r| r.ext = "md".into()), "a", false, 0), "a.md");
        assert_eq!(new_name(&rules(|r| r.ext = ".".into()), "a.txt", false, 0), "a");
        assert_eq!(new_name(&rules(|r| r.ext = "md".into()), "v1.2", true, 0), "v1.2", "a folder has no extension");
        assert_eq!(new_name(&rules(|r| { r.ext = "md".into(); r.ext_case = Case::Upper; }), "App.lnk", false, 0), "App.lnk");
        assert_eq!(new_name(&rules(|r| r.case = Case::Upper), ".gitignore", false, 0), ".GITIGNORE");
        assert_eq!([Case::Keep, Case::Lower, Case::Upper, Case::Title].map(|c| c.next(true)), [Case::Lower, Case::Upper, Case::Title, Case::Keep]);
        assert_eq!(Case::Upper.next(false), Case::Keep);
    }

    #[test]
    fn what_windows_would_drop_is_dropped_first() {
        assert_eq!(new_name(&rules(|r| r.pattern = "  x. . ".into()), "a", false, 0), "x");
        assert_eq!(new_name(&rules(|_| ()), "odd.", true, 0), "odd.", "nothing changes: neither does this");
    }

    fn marks(items: &[(&str, &str, &str)], taken: &[(&str, &str)]) -> Vec<Mark> {
        let items: Vec<Item> = items.iter().map(|&(dir, old, new)| Item { dir, old, new }).collect();
        check(&items, &taken.iter().map(|(d, n)| key(d, n)).collect())
    }

    #[test]
    fn swaps_and_letter_case_are_fine_but_no_name_is_used_twice() {
        use Mark::*;
        let d = r"C:\d";
        let there = [(d, "a"), (d, "b"), (d, "c")];
        assert_eq!(marks(&[(d, "a", "b"), (d, "b", "a")], &there), [New, New], "a swap");
        assert_eq!(marks(&[(d, "a", "A")], &there), [New]);
        assert_eq!(marks(&[(d, "a", "C")], &there), [Taken], "another file has it");
        assert_eq!(marks(&[(d, "a", "x"), (d, "b", "X")], &there), [Taken, Taken]);
        assert_eq!(marks(&[(d, "a", "b"), (d, "b", "b")], &there), [Taken, Same], "b stays");
        assert_eq!(marks(&[(d, "a", "x"), (r"C:\e", "a", "x")], &there), [New, New], "other folders");
        assert_eq!(marks(&[(d, "a", "x"), (r"c:\D", "b", "x")], &there), [Taken, Taken], "the same folder");
    }

    #[test]
    fn names_windows_refuses_are_marked() {
        let long = "x".repeat(256);
        for bad in ["", "a/b", "a:b", "a\tb", "nul", "Com1.txt", "CON .x", &long] {
            assert_eq!(marks(&[("d", "a", bad)], &[]), [Mark::Illegal], "{bad:?}");
        }
        assert_eq!(marks(&[("d", "a", &long[..255])], &[]), [Mark::New]);
    }
}

//! Environment variables as values of a key, what changed between two sets of them, and PATH-like lists. Pure.

pub const SZ: u32 = 1;
pub const EXPAND_SZ: u32 = 2;
/// Characters Windows takes for one value.
pub const VALUE_MOST: usize = 32767;
pub const NAME_MOST: usize = 255;
/// Older programs (setx, system dialogs) cut off here.
pub const OLD_LIMIT: usize = 2047;
/// cmd.exe's longest line: a longer PATH is not usable there.
pub const CMD_LIMIT: usize = 8191;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Var {
    pub name: String,
    pub ty: u32,
    pub data: Vec<u8>,
}

impl Var {
    pub fn new(name: &str, value: &str, expand: bool) -> Var {
        let data = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        Var { name: name.into(), ty: if expand { EXPAND_SZ } else { SZ }, data }
    }

    /// The value as text; None for what this tool only shows: other types, data that is no clean string.
    pub fn text(&self) -> Option<String> {
        if !(self.ty == SZ || self.ty == EXPAND_SZ) || self.data.len() % 2 == 1 {
            return None;
        }
        let mut u: Vec<u16> = self.data.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
        while u.last() == Some(&0) {
            u.pop();
        }
        String::from_utf16(&u).ok().filter(|s| !s.contains('\0'))
    }

    /// One line for the list.
    pub fn shown(&self) -> String {
        self.text().unwrap_or_else(|| format!("(REG type {}, {} B)", self.ty, self.data.len())).chars().take(1000).map(|c| if c.is_control() { ' ' } else { c }).collect()
    }
}

pub fn same_name(a: &str, b: &str) -> bool {
    a.to_uppercase() == b.to_uppercase()
}

pub fn name_ok(n: &str) -> bool {
    !n.is_empty() && n.encode_utf16().count() <= NAME_MOST && !n.contains('=') && !n.chars().any(char::is_control) && n.trim() == n
}

pub fn value_ok(v: &str) -> bool {
    v.encode_utf16().count() < VALUE_MOST && !v.contains(['\0', '\r', '\n'])
}

/// Variables Windows does not do well without.
pub fn vital(n: &str) -> bool {
    ["Path", "PATHEXT", "ComSpec", "windir", "SystemRoot", "OS", "TEMP", "TMP"].iter().any(|v| same_name(v, n))
}

/// A value of one variable, before and after. None: not there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub old: Option<(u32, Vec<u8>)>,
    pub new: Option<(u32, Vec<u8>)>,
}

/// What turns `before` into `after`; removals come first.
pub fn diff(before: &[Var], after: &[Var]) -> Vec<Change> {
    let value = |v: &Var| (v.ty, v.data.clone());
    let find = |set: &[Var], name: &str| set.iter().find(|v| same_name(&v.name, name)).map(value);
    let gone = before.iter().filter(|v| find(after, &v.name).is_none()).map(|v| Change { name: v.name.clone(), old: Some(value(v)), new: None });
    let set = after.iter().filter_map(|v| {
        let old = find(before, &v.name);
        (old.as_ref() != Some(&value(v))).then(|| Change { name: v.name.clone(), old, new: Some(value(v)) })
    });
    gone.chain(set).collect()
}

/// `wanted`, except for what this tool does not write (other types, odd names): that stays as it is in `now`.
pub fn restorable(now: &[Var], wanted: Vec<Var>) -> Vec<Var> {
    let ours = |v: &Var| v.text().is_some() && name_ok(&v.name);
    let mut out: Vec<Var> = wanted.into_iter().filter(|v| ours(v) && now.iter().all(|n| ours(n) || !same_name(&n.name, &v.name))).collect();
    out.extend(now.iter().filter(|n| !ours(n)).cloned());
    out.sort_by_key(|v| v.name.to_uppercase());
    out
}

/// The variables these changes start from are still what they were.
pub fn untouched(now: &[Var], changes: &[Change]) -> bool {
    changes.iter().all(|c| now.iter().find(|v| same_name(&v.name, &c.name)).map(|v| (v.ty, v.data.clone())) == c.old)
}

/// Splits at ';' outside quotes; `join` gives the same string back.
pub fn split(value: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in value.chars() {
        quoted ^= c == '"';
        if c == ';' && !quoted {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

pub fn join(parts: &[String]) -> String {
    parts.join(";")
}

/// Edited as a list of folders.
pub fn is_list(name: &str, value: &str) -> bool {
    if same_name(name, "PATHEXT") {
        return false;
    }
    let known = ["PATH", "PSModulePath", "INCLUDE", "LIB", "LIBPATH", "CLASSPATH", "PYTHONPATH", "NODE_PATH", "GOPATH"];
    let parts: Vec<String> = split(value).into_iter().filter(|p| !p.is_empty()).collect();
    known.iter().any(|k| same_name(k, name)) || parts.len() > 1 && parts.iter().all(|p| p.starts_with('%') || p.get(1..3) == Some(":\\") || p.starts_with("\\\\") || p.starts_with("\":"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Fine,
    Missing,
    Duplicate,
    Empty,
}

/// For each entry: the folder is not there (`exists` says Some(false); None = not looked at), or an earlier one is the same.
pub fn marks(parts: &[String], expand: impl Fn(&str) -> String, exists: impl Fn(&str) -> Option<bool>) -> Vec<Mark> {
    let mut seen = std::collections::HashSet::new();
    parts.iter().map(|p| {
        let full = expand(p.trim().trim_matches('"'));
        if full.is_empty() {
            return Mark::Empty;
        }
        let key = full.replace('/', "\\").trim_end_matches('\\').to_lowercase();
        if !seen.insert(key) {
            Mark::Duplicate
        } else if exists(&full) == Some(false) {
            Mark::Missing
        } else {
            Mark::Fine
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_keep_their_type_and_other_types_are_left_alone() {
        let v = Var::new("A", "x%y%", true);
        assert_eq!((v.ty, v.text()), (EXPAND_SZ, Some("x%y%".into())));
        assert_eq!(Var { name: "D".into(), ty: 4, data: vec![1, 0, 0, 0] }.text(), None);
        assert_eq!(Var { name: "E".into(), ty: SZ, data: vec![b'a', 0, 0, 0, b'b', 0] }.text(), None);
        assert_eq!(Var { name: "F".into(), ty: SZ, data: vec![b'a'] }.text(), None);
    }

    #[test]
    fn a_diff_names_only_what_changed() {
        let before = [Var::new("Path", "a", true), Var::new("Gone", "1", false), Var::new("Same", "s", false)];
        let after = [Var::new("PATH", "a;b", true), Var::new("Same", "s", false), Var::new("New", "n", false)];
        let d = diff(&before, &after);
        assert_eq!(d.iter().map(|c| (c.name.as_str(), c.old.is_some(), c.new.is_some())).collect::<Vec<_>>(), [("Gone", true, false), ("PATH", true, true), ("New", false, true)]);
        assert!(untouched(&before, &d));
        assert!(!untouched(&after, &d));
        assert!(diff(&before, &before).is_empty());
        // only the type changed
        assert_eq!(diff(&[Var::new("x", "1", false)], &[Var::new("x", "1", true)]).len(), 1);
    }

    #[test]
    fn lists_round_trip_and_are_recognised() {
        for v in ["", "a", "a;b;", ";;", r#""C:\a;b";C:\c"#] {
            assert_eq!(join(&split(v)), v);
        }
        assert_eq!(split(r#""C:\a;b";C:\c"#).len(), 2);
        assert!(is_list("path", "x") && is_list("MY", r"C:\a;%B%\c") && !is_list("PATHEXT", ".COM;.EXE") && !is_list("X", "a;b") && !is_list("X", r"C:\a"));
        let p = split(r"C:\A;c:\a\;%W%;;C:\none;\\srv\x");
        let m = marks(&p, |s| s.replace("%W%", r"C:\Windows"), |s| (!s.starts_with(r"\\")).then_some(!s.ends_with("none")));
        assert_eq!(m, [Mark::Fine, Mark::Duplicate, Mark::Fine, Mark::Empty, Mark::Missing, Mark::Fine]);
    }

    #[test]
    fn restoring_leaves_other_types_as_they_are() {
        let odd = |n: u8| Var { name: "D".into(), ty: 4, data: vec![n, 0, 0, 0] };
        let now = [odd(2), Var::new("A", "new", false), Var::new("Extra", "x", false)];
        let back = restorable(&now, vec![Var::new("A", "old", false), odd(1)]);
        assert_eq!(back, [Var::new("A", "old", false), odd(2)]);
    }

    #[test]
    fn names_and_values() {
        assert!(name_ok("A_b(x86)") && !name_ok("") && !name_ok("a=b") && !name_ok(" a") && !name_ok(&"n".repeat(256)) && !name_ok("a\n"));
        assert!(value_ok("") && !value_ok("a\0b") && !value_ok(&"v".repeat(VALUE_MOST)) && vital("path"));
    }
}

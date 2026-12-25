//! Our firewall rules: their names, what may be blocked, and the command line of the elevated copy. Pure.

/// Every rule of ours starts with this, and nothing else tells them apart: they are found again in Windows itself.
pub const PREFIX: &str = "WinRust Network: ";
/// What Windows' own firewall window shows in the "Group" column.
pub const GROUP: &str = "WinRust Network";

/// Exit codes of the elevated copy. A failure inside Windows is its HRESULT, which is negative.
pub const OK: i32 = 0;
pub const BAD_ARGUMENT: i32 = 2;
pub const NOT_ADMIN: i32 = 3;
/// A part of Windows, and the caller did not say that the user agreed to block one.
pub const PART_OF_WINDOWS: i32 = 4;
/// Windows reported success, but the rules are not as they should be.
pub const NOT_DONE: i32 = 5;

/// "WinRust Network: C:\Apps\a.exe (out)". Removing works by name only, so the name holds the whole path.
pub fn rule_name(path: &str, out: bool) -> String {
    format!("{PREFIX}{path} ({})", if out { "out" } else { "in" })
}

/// The path in the name of one of our rules.
fn path_in_name(name: &str) -> Option<&str> {
    let path = name.strip_prefix(PREFIX)?;
    path.strip_suffix(" (out)").or_else(|| path.strip_suffix(" (in)"))
}

/// One rule of ours, as Windows returns it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub name: String,
    pub app: String,
    pub out: bool,
    /// Switched on and still a "block" rule: the user can change both in Windows' own window.
    pub works: bool,
}

impl Rule {
    /// None: not a rule of ours. `app` is what the rule applies to; Windows may give it back with `%ProgramFiles%` in it,
    /// so the path comes from the name, and a rule somebody aimed at another program does not count as working.
    pub fn new(name: String, app: &str, out: bool, works: bool) -> Option<Rule> {
        if !name.starts_with(PREFIX) {
            return None;
        }
        let path = path_in_name(&name).unwrap_or(app).to_string();
        let works = works && (app.contains('%') || same_path(app, &path));
        Some(Rule { name, app: path, out, works })
    }
}

/// A blocked program.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub path: String,
    pub out: bool,
    pub inbound: bool,
    /// The file is not there any more: the program was removed, or updated itself into another folder.
    pub gone: bool,
}

impl Block {
    pub fn whole(&self) -> bool {
        self.out && self.inbound
    }
}

pub fn same_path(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The rules put together by program, sorted by file name.
pub fn blocks(rules: &[Rule]) -> Vec<Block> {
    let mut all: Vec<Block> = vec![];
    for r in rules {
        let i = all.iter().position(|b| same_path(&b.path, &r.app)).unwrap_or_else(|| {
            all.push(Block { path: r.app.clone(), out: false, inbound: false, gone: false });
            all.len() - 1
        });
        if r.works {
            *(if r.out { &mut all[i].out } else { &mut all[i].inbound }) = true;
        }
    }
    all.sort_by_key(|b| (file_name(&b.path).to_lowercase(), b.path.to_lowercase()));
    all
}

pub fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// A plain absolute path on a drive letter: the only form that means one file, the same one to us, to an elevated
/// process and to the firewall. `%` goes too: the firewall would expand `%TEMP%` in a path.
pub fn valid_path(path: &str) -> bool {
    let b = path.as_bytes();
    if b.len() < 4 || path.encode_utf16().count() > 1024 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" {
        return false;
    }
    let bad = |c: char| c.is_control() || r#""|<>*?/:%"#.contains(c) || c == char::REPLACEMENT_CHARACTER;
    path[3..].split('\\').all(|part| !part.is_empty() && !part.ends_with(['.', ' ']) && !part.contains(bad))
}

/// Something in the Windows folder: svchost.exe, lsass.exe, explorer.exe and the rest. `windows` is that folder.
pub fn part_of_windows(path: &str, windows: &str) -> bool {
    let folder = format!("{}\\", windows.trim_end_matches('\\')).to_lowercase();
    path.to_lowercase().starts_with(&folder)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// `windows`: the user agreed to block a part of Windows.
    Block { path: String, windows: bool },
    Unblock(String),
    UnblockAll,
}

impl Action {
    /// The arguments for the elevated copy; `valid_path` left no quote and no closing backslash in the path.
    pub fn command_line(&self) -> String {
        match self {
            Action::Block { path, windows: false } => format!("--block \"{path}\""),
            Action::Block { path, windows: true } => format!("--block-windows \"{path}\""),
            Action::Unblock(path) => format!("--unblock \"{path}\""),
            Action::UnblockAll => "--unblock-all".into(),
        }
    }
}

/// The program's arguments as a firewall action. None: an ordinary start with a window. Err: half an action, which
/// must neither open a window nor be guessed at.
pub fn parse(args: &[String]) -> Option<Result<Action, i32>> {
    let first = args.first()?;
    if !first.starts_with("--block") && !first.starts_with("--unblock") {
        return None;
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let action = match args[..] {
        ["--unblock-all"] => Action::UnblockAll,
        ["--block", path] => Action::Block { path: path.into(), windows: false },
        ["--block-windows", path] => Action::Block { path: path.into(), windows: true },
        ["--unblock", path] => Action::Unblock(path.into()),
        _ => return Some(Err(BAD_ARGUMENT)),
    };
    Some(match &action {
        Action::Block { path, .. } | Action::Unblock(path) if !valid_path(path) => Err(BAD_ARGUMENT),
        _ => Ok(action),
    })
}

/// Whether a value under the firewall's FirewallRules key ("v2.32|Action=Block|...|Name=...|") is a rule of ours.
pub fn ours_in_registry(rule: &str) -> bool {
    rule.split('|').any(|field| field.strip_prefix("Name=").is_some_and(|name| name.starts_with(PREFIX)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn takes_only_plain_paths_on_a_drive() {
        for p in [r"C:\a.exe", r"c:\Program Files (x86)\Ünï côdé\app's & co.exe", r"D:\x\y.z\программа.exe", r"C:\a\...b\c"] {
            assert!(valid_path(p), "{p}");
        }
        for p in ["", "a.exe", r"C:", r"C:\", r"C:a.exe", r"\\server\share\a.exe", r"\\?\C:\a.exe", r"C:/a.exe", r"C:\a\..\b.exe", r"C:\a\.\b.exe", r"C:\a\\b.exe", r"C:\a\",
            r#"C:\a" --unblock-all"#, "C:\\a|b.exe", "C:\\a\nb.exe", "C:\\a\0b.exe", r"C:\a.exe:stream", r"C:\%TEMP%\a.exe", r"C:\a.exe ", r"C:\a.exe.", r"C:\*.exe", "é:\\a.exe", "C:\\a\u{FFFD}.exe"] {
            assert!(!valid_path(p), "{p}");
        }
        assert!(!valid_path(&format!("C:\\{}", "a".repeat(2000))));
    }

    #[test]
    fn a_command_line_is_read_back_as_the_same_action() {
        let path = r"C:\Program Files\App 1\app.exe".to_string();
        for a in [Action::Block { path: path.clone(), windows: false }, Action::Block { path: path.clone(), windows: true }, Action::Unblock(path), Action::UnblockAll] {
            let line = a.command_line();
            let split: Vec<String> = match line.split_once(" \"") {
                Some((verb, path)) => vec![verb.into(), path.trim_end_matches('"').into()],
                None => vec![line],
            };
            assert_eq!(parse(&split), Some(Ok(a)));
        }
    }

    #[test]
    fn half_an_action_is_refused_and_opens_no_window() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&args(&["--replace"])), None);
        for v in [&["--block"][..], &["--unblock"], &["--unblock-all", "x"], &["--block", "app.exe"], &["--block", r"C:\a.exe", r"C:\b.exe"], &["--unblock-everything"], &["--blocked", r"C:\a.exe"]] {
            assert_eq!(parse(&args(v)), Some(Err(BAD_ARGUMENT)), "{v:?}");
        }
    }

    #[test]
    fn knows_the_windows_folder() {
        assert!(part_of_windows(r"c:\windows\System32\svchost.exe", r"C:\Windows"));
        assert!(part_of_windows(r"C:\Windows\explorer.exe", r"C:\Windows\"));
        assert!(!part_of_windows(r"C:\Windows.old\a.exe", r"C:\Windows"));
        assert!(!part_of_windows(r"C:\Program Files\a.exe", r"C:\Windows"));
    }

    #[test]
    fn a_block_is_whole_only_with_both_rules_working() {
        let rule = |app: &str, out, works| Rule { name: rule_name(app, out), app: app.into(), out, works };
        let b = blocks(&[rule(r"C:\z\b.exe", true, true), rule(r"c:\Z\B.exe", false, true), rule(r"C:\a.exe", true, true), rule(r"C:\a.exe", false, false)]);
        assert_eq!(b.iter().map(|b| (b.path.as_str(), b.out, b.inbound)).collect::<Vec<_>>(), [(r"C:\a.exe", true, false), (r"C:\z\b.exe", true, true)]);
        assert!(!b[0].whole() && b[1].whole());
        assert!(blocks(&[]).is_empty());
    }

    #[test]
    fn a_rule_is_known_by_its_name_alone() {
        let (path, name) = (r"C:\Program Files\a (in) b.exe", rule_name(r"C:\Program Files\a (in) b.exe", false));
        for (app, works) in [(path, true), (r"c:\program files\A (in) B.EXE", true), (r"%ProgramFiles%\a (in) b.exe", true), (r"C:\other.exe", false)] {
            let r = Rule::new(name.clone(), app, false, true).unwrap();
            assert_eq!((r.app.as_str(), r.works), (path, works), "{app}");
        }
        assert_eq!(Rule::new("Chrome".into(), path, true, true), None);
        assert_eq!(Rule::new(format!("{PREFIX}by hand"), r"C:\x.exe", true, true).unwrap().app, r"C:\x.exe");
    }

    #[test]
    fn finds_our_rules_in_the_registry() {
        let line = |name: &str| format!(r"v2.32|Action=Block|Active=TRUE|Dir=Out|App=C:\a.exe|Name={name}|EmbedCtxt=WinRust Network|");
        assert!(ours_in_registry(&line(&rule_name(r"C:\a.exe", true))));
        assert!(!ours_in_registry(&line("Chrome")));
        assert!(!ours_in_registry(&line("My WinRust Network: x")));
        assert!(!ours_in_registry(""));
    }
}

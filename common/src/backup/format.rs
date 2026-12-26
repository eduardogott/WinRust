//! The backup file: text, so that its owner can read it and take lines out.
//!
//! ```text
//! WinRust settings 1
//! date = 2026-12-25
//! bar.side = top
//! bar.lock (default)
//! start-pins:
//! | %USERPROFILE%\Desktop\Notes.lnk
//! ```
//! `(default)` is a setting never changed: restoring brings the default back. Lines with `#` are notes.
use super::{FILE_MAX, Row, row};

/// Goes up when an older WinRust would misread the file, not when settings are added.
pub const VERSION: u32 = 1;
const HEAD: &str = "WinRust settings ";
/// The lines before a restore: what it changed, for undo.
const CHANGED: &str = "changed";
/// As many names of settings we do not know are shown.
const UNKNOWN_MAX: usize = 50;

pub type Values = Vec<(&'static Row, Option<String>)>;

#[derive(Debug, Default)]
pub struct Loaded {
    pub date: String,
    /// Checked: each is a row of the table with a value of its kind (None: the default).
    pub values: Values,
    /// Names no row has, from a newer WinRust or somebody's hand. Only names: nothing is done with them.
    pub unknown: Vec<String>,
    /// Rows whose value is not one.
    pub bad: Vec<&'static str>,
    pub(super) changed: Vec<&'static str>,
}

/// Why a file is not taken.
#[derive(Debug, PartialEq)]
pub enum Refused {
    /// Not a backup of ours.
    Foreign,
    /// Written by a newer WinRust.
    Newer,
    TooBig,
}

/// The file. `about`: note lines for people; `changed`: only for undo.
pub(super) fn text(date: &str, about: &[String], values: &Values, changed: &[&str]) -> String {
    let mut out = format!("{HEAD}{VERSION}\n");
    for l in about {
        out += &format!("# {}\n", l.replace(['\r', '\n'], " "));
    }
    out += &format!("date = {date}\n\n");
    if !changed.is_empty() {
        out += &format!("{CHANGED}:\n");
        changed.iter().for_each(|id| out += &format!("| {id}\n"));
    }
    for (r, value) in values {
        match value {
            None => out += &format!("{} (default)\n", r.id),
            Some(v) if v.is_empty() || v.contains('\n') || v.trim() != v => {
                out += &format!("{}:\n", r.id);
                v.lines().for_each(|l| out += &format!("| {l}\n"));
            }
            Some(v) => out += &format!("{} = {v}\n", r.id),
        }
    }
    out
}

/// What a line starts.
enum Line<'a> {
    Default(&'a str),
    One(&'a str, &'a str),
    Many(&'a str),
}

fn head(line: &str) -> Option<Line<'_>> {
    let (id, rest) = line.split_at(line.find(['=', ':', '('])?);
    let id = id.trim();
    let named = (1..=60).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    match (named, rest.trim_end()) {
        (false, _) => None,
        (_, "(default)") => Some(Line::Default(id)),
        (_, ":") => Some(Line::Many(id)),
        (_, r) => r.strip_prefix('=').map(|v| Line::One(id, v.trim())),
    }
}

/// Reads a file nobody vouches for. Only values that fit the table come out.
pub fn parse(bytes: &[u8]) -> Result<Loaded, Refused> {
    if bytes.len() as u64 > FILE_MAX {
        return Err(Refused::TooBig);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Refused::Foreign)?.trim_start_matches('\u{feff}');
    let mut lines = text.lines().peekable();
    let version = lines.next().and_then(|l| l.strip_prefix(HEAD)).map(str::trim).filter(|v| !v.is_empty() && v.len() < 10 && v.bytes().all(|b| b.is_ascii_digit()));
    match version.and_then(|v| v.parse::<u32>().ok()) {
        Some(VERSION) => {}
        Some(v) if v > VERSION => return Err(Refused::Newer),
        _ => return Err(Refused::Foreign),
    }
    let mut out = Loaded::default();
    while let Some(line) = lines.next() {
        let (id, value) = match head(line) {
            None => continue, // a note, an empty line, or a `|` line with nothing it belongs to
            Some(Line::Default(id)) => (id, None),
            Some(Line::One(id, v)) => (id, Some(v.to_string())),
            Some(Line::Many(id)) => {
                let mut v = vec![];
                while let Some(l) = lines.next_if(|l| l.starts_with('|')) {
                    v.push(l.strip_prefix("| ").unwrap_or(&l[1..]));
                }
                (id, Some(v.join("\n")))
            }
        };
        match (id, row(id)) {
            ("date", _) => out.date = value.filter(|v| v.len() <= 20 && v.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'-' | b' ' | b':'))).unwrap_or_default(),
            (CHANGED, _) => out.changed = value.unwrap_or_default().lines().filter_map(|id| row(id.trim()).map(|r| r.id)).collect(),
            (_, None) => {
                if out.unknown.len() < UNKNOWN_MAX && !out.unknown.iter().any(|u| u == id) {
                    out.unknown.push(id.to_string());
                }
            }
            // the first one counts: what a reader of the file sees first
            (_, Some(r)) if out.values.iter().any(|(had, _)| had.id == r.id) || out.bad.contains(&r.id) => {}
            (_, Some(r)) => match value {
                None => out.values.push((r, None)),
                Some(v) => match r.kind.clean(&v) {
                    Some(v) => out.values.push((r, Some(v))),
                    None => out.bad.push(r.id),
                },
            },
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(body: &str) -> Loaded {
        parse(format!("WinRust settings 1\n{body}").as_bytes()).unwrap()
    }

    #[test]
    fn what_is_written_is_read_again() {
        let v = |id: &str, v: Option<&str>| (row(id).unwrap(), v.map(str::to_string));
        let values = vec![
            v("bar.side", Some("top")), v("bar.lock", None), v("start-pins", Some("[A]\n  c:\\x.lnk\n\n| odd = 1\n# no note")), v("tray.shown", Some("")),
            v("start-program", Some("\"C:\\a b.exe\" /x:1 (default)")), v("shot.name", Some("name= x")),
        ];
        let text = text("2026-12-25", &["Notes\nbar.side = left".into()], &values, &["bar.side", "bar.lock"]);
        let got = parse(text.as_bytes()).unwrap();
        let plain = |v: &Values| v.iter().map(|(r, v)| (r.id, v.clone())).collect::<Vec<_>>();
        let mut want = plain(&values);
        want[5].1 = Some("name=x".into());
        assert_eq!((plain(&got.values), got.date.as_str(), got.changed), (want, "2026-12-25", vec!["bar.side", "bar.lock"]));
        assert!(got.unknown.is_empty() && got.bad.is_empty());
        let crlf = parse(format!("\u{feff}{}", text.replace('\n', "\r\n")).as_bytes()).unwrap();
        assert_eq!(plain(&crlf.values), plain(&parse(text.as_bytes()).unwrap().values), "saved again by Notepad");
    }

    #[test]
    fn files_that_are_none_of_ours_are_refused() {
        for bad in ["", "hello", "WinRust settings", "WinRust settings x\n", "WinRust settings -1\n", "WinRust settings 0\n", " WinRust settings 1\n", "WinRust settings 1 2\n"] {
            assert_eq!(parse(bad.as_bytes()).unwrap_err(), Refused::Foreign, "{bad:?}");
        }
        assert_eq!(parse(b"MZ\x90\0\xff\xff").unwrap_err(), Refused::Foreign);
        assert_eq!(parse(b"\xff\xfeW\0i\0").unwrap_err(), Refused::Foreign);
        assert_eq!(parse(b"WinRust settings 2\nanything").unwrap_err(), Refused::Newer);
        assert_eq!(parse(&vec![b'a'; FILE_MAX as usize + 1]).unwrap_err(), Refused::TooBig);
    }

    #[test]
    fn a_hostile_file_reaches_only_the_table() {
        let got = read("..\\..\\evil.txt = x\nC:\\Windows\\win.ini = x\nbar.size = 9999999999999\nbar.side = ../..\nbar.lock = 1\nbar.lock = 0\nnew.thing = 5\nmods.trust:\n| all\n= x\n:\n| x\ndate = <script>\nshot-folder = url=http://x\n");
        assert_eq!(got.values.iter().map(|(r, v)| (r.id, v.as_deref())).collect::<Vec<_>>(), [("bar.lock", Some("1"))]);
        assert_eq!(got.bad, ["bar.size", "bar.side", "shot-folder"]);
        assert_eq!(got.unknown, ["new.thing", "mods.trust"]);
        assert_eq!(got.date, "");
        let many: String = (0..5000).map(|i| format!("x{i} = 1\n")).collect();
        assert_eq!(read(&many).unknown.len(), UNKNOWN_MAX);
        assert_eq!(read(&format!("reminders:\n{}", "| a\n".repeat(5001))).bad, ["reminders"]);
        assert_eq!(read("bar.lock:\n|\n").bad, ["bar.lock"]);
        read(&"|".repeat(100_000));
        read(&"é=(:".repeat(10_000));
    }
}

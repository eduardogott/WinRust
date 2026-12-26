//! What a value of the table may look like. A backup may come from the internet, so everything that goes to a program's file or
//! into the backup passes `clean` first; what does not fit is left out, never repaired into something else.

/// How the value of a row is written. In the backup it is text without a final line end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A whole number between two bounds.
    Num(u32, u32),
    /// The file is there: on. What is in it does not matter.
    Mark,
    /// One of these words, in any case.
    Word(&'static [&'static str]),
    /// Text: at most so many lines of so many characters.
    Lines(usize, usize),
    /// The same with paths in it: the ones in the user's profile travel as %USERPROFILE%.
    Paths(usize, usize),
    /// The same for a list that is kept in lower case.
    LowPaths(usize, usize),
    /// `key=value` lines with these keys, out of a file that also holds other things: those stay as they are.
    Keys(&'static [&'static str]),
    /// The same with a path in the value.
    KeyPaths(&'static [&'static str]),
    /// The bar's clock: four bytes, as "1 24 2 31".
    Clock,
    /// A REG_DWORD between two bounds.
    Dword(u32, u32),
}

/// Lines of a file shared with other things: more of one key than this is no settings file.
const KEY_LINES: usize = 300;
const KEY_CHARS: usize = 2000;
/// The most one value may take.
pub(super) const VALUE_MAX: usize = 1 << 20;

/// Characters that hide or reorder what is shown: a command must read the way it runs.
fn hidden(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{00AD}' | '\u{061C}' | '\u{180E}')
}

impl Kind {
    fn paths(self) -> bool {
        matches!(self, Kind::Paths(..) | Kind::LowPaths(..) | Kind::KeyPaths(_))
    }

    pub(super) fn keys(self) -> Option<&'static [&'static str]> {
        match self {
            Kind::Keys(k) | Kind::KeyPaths(k) => Some(k),
            _ => None,
        }
    }

    /// `text` as the backup writes it; None when it is no value of this kind.
    pub fn clean(self, text: &str) -> Option<String> {
        let text = text.trim_start_matches('\u{feff}');
        if text.len() > VALUE_MAX || text.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) {
            return None;
        }
        if self.paths() && text.chars().any(hidden) {
            return None;
        }
        match self {
            Kind::Num(from, to) | Kind::Dword(from, to) => text.trim().parse::<u32>().ok().filter(|n| (from..=to).contains(n)).map(|n| n.to_string()),
            Kind::Mark => (text.trim() == "on").then(|| "on".into()),
            Kind::Word(words) => words.iter().find(|w| w.eq_ignore_ascii_case(text.trim())).map(|w| w.to_string()),
            Kind::Lines(most, long) | Kind::Paths(most, long) | Kind::LowPaths(most, long) => {
                let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
                let used = lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1); // empty lines at the end say nothing
                let lines = &lines[..used];
                // "\r" alone is a line end to some programs and not to others
                let fits = lines.len() <= most && lines.iter().all(|l| l.chars().count() <= long && !l.contains('\r'));
                fits.then(|| lines.join("\n"))
            }
            Kind::Keys(keys) | Kind::KeyPaths(keys) => {
                let mut out: Vec<String> = vec![];
                for line in text.lines() {
                    let Some((key, value)) = key_of(line, keys) else { continue };
                    if out.len() == KEY_LINES || value.chars().count() > KEY_CHARS || value.contains('\r') {
                        return None;
                    }
                    out.push(format!("{key}={value}"));
                }
                (!out.is_empty()).then(|| out.join("\n"))
            }
            Kind::Clock => {
                let n: Vec<u8> = text.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?;
                matches!(n[..], [1, 0 | 12 | 24, 0..=3, 0..=31]).then(|| n.iter().map(u8::to_string).collect::<Vec<_>>().join(" "))
            }
        }
    }

    /// A file's bytes as the backup writes them, with `%USERPROFILE%` for the user's profile folder.
    pub(super) fn read(self, bytes: &[u8], profile: &str) -> Option<String> {
        match self {
            Kind::Mark => Some("on".into()),
            Kind::Clock => self.clean(&bytes.iter().map(u8::to_string).collect::<Vec<_>>().join(" ")),
            _ => {
                let text = std::str::from_utf8(bytes).ok()?;
                if self.paths() { self.clean(&portable(text, profile)) } else { self.clean(text) }
            }
        }
    }

    /// The bytes of the file for a cleaned value. `old`: the text there now, of which other keys are kept.
    pub(super) fn write(self, value: Option<&str>, old: &str, profile: &str) -> Vec<u8> {
        let value = match (value, self.paths()) {
            (Some(v), true) => Some(expand(v, profile, matches!(self, Kind::LowPaths(..)))),
            (v, _) => v.map(str::to_string),
        };
        match (self, value) {
            (Kind::Mark, _) => b"1".to_vec(), // what a marker holds is not read
            (Kind::Clock, Some(v)) => v.split(' ').filter_map(|n| n.parse().ok()).collect(),
            (Kind::Keys(keys) | Kind::KeyPaths(keys), value) => {
                let mut lines: Vec<&str> = old.trim_start_matches('\u{feff}').lines().filter(|l| key_of(l, keys).is_none()).collect();
                lines.extend(value.as_deref().unwrap_or("").lines());
                lines.iter().map(|l| format!("{l}\n")).collect::<String>().into_bytes()
            }
            (Kind::Lines(..) | Kind::Paths(..) | Kind::LowPaths(..), Some(v)) if !v.is_empty() => (v + "\n").into_bytes(),
            (_, v) => v.unwrap_or_default().into_bytes(),
        }
    }
}

/// The key (of `keys`) and the value of a line.
fn key_of<'a>(line: &'a str, keys: &[&'static str]) -> Option<(&'static str, &'a str)> {
    let (k, v) = line.trim_start_matches('\u{feff}').split_once('=')?;
    keys.iter().find(|key| **key == k.trim()).map(|key| (*key, v.trim()))
}

const VAR: &str = "%USERPROFILE%";

fn same(a: char, b: char) -> bool {
    a == b || (matches!(a, '\\' | '/') && matches!(b, '\\' | '/')) || a.to_lowercase().eq(b.to_lowercase())
}

/// The user's profile folder in `text` replaced by %USERPROFILE%: another PC has another one, and it holds the user's name.
pub(super) fn portable(text: &str, profile: &str) -> String {
    let profile = profile.trim_end_matches(['\\', '/']);
    if profile.len() < 4 {
        return text.to_string();
    }
    let want: Vec<char> = profile.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let mut it = rest.char_indices();
        let hit = want.iter().all(|w| it.next().is_some_and(|(_, c)| same(c, *w)));
        // the whole name: "C:\Users\Ann" is not the start of "C:\Users\Anna"
        let end = it.next();
        if hit && end.is_none_or(|(_, c)| matches!(c, '\\' | '/' | '"' | '\'' | '|' | '\t' | '\r' | '\n' | ';' | ',')) {
            out.push_str(VAR);
            rest = end.map_or("", |(i, _)| &rest[i..]);
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    out
}

/// The other way round.
pub(super) fn expand(text: &str, profile: &str, lower: bool) -> String {
    let profile = profile.trim_end_matches(['\\', '/']);
    if profile.is_empty() {
        return text.to_string();
    }
    if lower { text.replace(VAR, &profile.to_lowercase()) } else { text.replace(VAR, profile) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = r"C:\Users\Анна";

    #[test]
    fn the_profile_folder_travels_as_a_variable() {
        assert_eq!(portable("C:\\Users\\Анна\\a.exe\nc:/users/анна/b.lnk\n\"C:\\USERS\\АННА\"", ME), "%USERPROFILE%\\a.exe\n%USERPROFILE%/b.lnk\n\"%USERPROFILE%\"");
        assert_eq!(portable(r"C:\Users\Аннабель\x", ME), r"C:\Users\Аннабель\x");
        assert_eq!(portable("abc", r"C:\"), "abc", "a drive is no profile");
        assert_eq!(expand(r"%USERPROFILE%\a", r"D:\Home\Bob\", false), r"D:\Home\Bob\a");
        assert_eq!(expand("%USERPROFILE%\\a\tFF", r"D:\Home\Bob", true), "d:\\home\\bob\\a\tFF");
    }

    #[test]
    fn values_that_do_not_fit_are_refused() {
        assert_eq!(Kind::Num(0, 5).clean(" 3\r\n").as_deref(), Some("3"));
        for bad in ["", "6", "-1", "3.5", "99999999999", "3 4", "٣"] {
            assert_eq!(Kind::Num(0, 5).clean(bad), None, "{bad:?}");
        }
        assert_eq!(Kind::Word(&["top", "zh-TW"]).clean("ZH-tw\n").as_deref(), Some("zh-TW"));
        assert_eq!(Kind::Word(&["top"]).clean("tops"), None);
        assert_eq!(Kind::Lines(2, 3).clean("\u{feff}abc\r\nd\r\n\r\n").as_deref(), Some("abc\nd"));
        assert_eq!((Kind::Lines(2, 3).clean("a\nb\nc"), Kind::Lines(2, 3).clean("abcd"), Kind::Lines(2, 9).clean("a\0b"), Kind::Lines(9, 9).clean("a\rb")), (None, None, None, None));
        assert_eq!(Kind::Paths(9, 99).clean("cmd\u{202e}exe.txt"), None, "the name must read the way it is");
        assert!(Kind::Lines(9, 99).clean("семья 👩\u{200d}👧").is_some(), "an emoji in a reminder is fine");
        assert_eq!(Kind::Clock.clean("1 24 3 31").as_deref(), Some("1 24 3 31"));
        assert_eq!((Kind::Clock.clean("1 13 0 0"), Kind::Clock.clean("1 24 0 32"), Kind::Clock.clean("1 24 0"), Kind::Clock.clean("1 24 0 256")), (None, None, None, None));
        assert_eq!(Kind::Lines(usize::MAX, usize::MAX).clean(&"a".repeat(VALUE_MAX + 1)), None);
    }

    #[test]
    fn keys_leave_the_rest_of_their_file_alone() {
        let k = Kind::Keys(&["volume", "speed"]);
        let old = "\u{feff}volume = 5\r\nvideo=C:\\a.mp4\r\n# mine\r\nspeed=100";
        assert_eq!(k.read(old.as_bytes(), ME).as_deref(), Some("volume=5\nspeed=100"));
        assert_eq!(k.clean("volume=1\nvideo=evil.mp4\nurl=x").as_deref(), Some("volume=1"), "only its own keys");
        assert_eq!(k.clean("video=x"), None);
        assert_eq!(String::from_utf8(k.write(Some("volume=9"), old, ME)).unwrap(), "video=C:\\a.mp4\n# mine\nvolume=9\n");
        assert_eq!(String::from_utf8(k.write(None, old, ME)).unwrap(), "video=C:\\a.mp4\n# mine\n");
    }
}

//! A mod's own memory (`save` / `load`): `data\<name>.txt`. What a mod remembers of the clipboard or of the searches is private:
//! its file is sealed for this Windows account (`winrust_common::protect`).
use super::*;
use std::path::Path;
use winrust_common::protect;

const SEALED: &[u8] = b"winrust-sealed 1\n";
/// `save` reads, changes and writes the file: two blocks at once must not lose each other's value.
static FILE: Mutex<()> = Mutex::new(());

fn text(f: &Path) -> String {
    let b = std::fs::read(f).unwrap_or_default();
    match b.strip_prefix(SEALED) {
        Some(sealed) => String::from_utf8(protect::open(sealed).unwrap_or_default()).unwrap_or_default(),
        None => String::from_utf8(b).unwrap_or_default(),
    }
}

/// False when nothing was written; a private file is never left in the clear.
fn write(f: &Path, text: &str, private: bool) -> bool {
    let bytes = if private {
        let Some(sealed) = protect::seal(text.as_bytes()) else { return false };
        [SEALED, &sealed].concat()
    } else {
        text.as_bytes().to_vec()
    };
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    winrust_common::style::write_atomic_bytes(f, &bytes).is_ok()
}

pub(super) fn get(f: &Path, key: &str) -> Option<String> {
    kv_parse(&text(f)).into_iter().find(|(k, _)| k == key).map(|(_, v)| unescape(&v))
}

pub(super) fn set(f: &Path, key: &str, value: &str, private: bool) -> bool {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut kv = kv_parse(&text(f));
    kv.retain(|(k, _)| k != key);
    kv.push((key.to_string(), escape(value)));
    write(f, &kv_text(&kv), private)
}

/// A private file from before 0.9 is plain text: sealed when its mod loads, not only at its next `save`.
pub(super) fn seal_old(f: &Path) {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if std::fs::read(f).is_ok_and(|b| !b.is_empty() && !b.starts_with(SEALED)) {
        let old = text(f);
        write(f, &old, true);
    }
}

/// `\` and newlines escaped, so that any text is one line, and `\|` (nothing) at an end that is blank, because reading the
/// file trims the value. A carriage return is `\|r`: files from before \ was escaped may hold C:\repos as it is.
fn escape(v: &str) -> String {
    let mark = |trimmed: &str| if trimmed.len() < v.len() { "\\|" } else { "" };
    let text = v.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\|r");
    format!("{}{text}{}", mark(v.trim_start()), mark(v.trim_end()))
}

fn unescape(v: &str) -> String {
    let (mut out, mut it) = (String::new(), v.chars().peekable());
    while let Some(c) = it.next() {
        match (c, it.peek()) {
            ('\\', Some('n')) => out.push('\n'),
            ('\\', Some('|')) => {
                it.next();
                if it.next_if_eq(&'r').is_some() {
                    out.push('\r');
                }
                continue;
            }
            ('\\', Some('\\')) => out.push('\\'),
            _ => {
                out.push(c);
                continue;
            }
        }
        it.next();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_keeps_backslashes() {
        for v in ["C:\\new", "a\nb", "\\\\server\\n"] {
            assert_eq!(unescape(&escape(v)), v);
        }
    }

    #[test]
    fn a_private_memory_is_sealed_also_an_old_one() {
        let d = crate::script::tests::dir().join("sealed");
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("data").join("m.txt");
        assert!(set(&f, "plain", "a = \\ b\nc", false));
        assert!(std::fs::read_to_string(&f).unwrap().starts_with("plain = "));
        seal_old(&f);
        let sealed = std::fs::read(&f).unwrap();
        assert!(sealed.starts_with(SEALED) && !sealed.windows(5).any(|w| w == b"plain"));
        assert_eq!(get(&f, "plain").as_deref(), Some("a = \\ b\nc"));
        assert!(set(&f, "two", "2", true));
        assert_eq!((get(&f, "plain").as_deref(), get(&f, "two").as_deref(), get(&f, "none")), (Some("a = \\ b\nc"), Some("2"), None));
        std::fs::write(&f, [SEALED, b"damaged"].concat()).unwrap();
        assert_eq!(get(&f, "plain"), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}

//! What an address in a page leads to.
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub enum To {
    /// `https:`, `http:` or `mailto:`.
    Web(String),
    /// A file, and the heading in it.
    File(PathBuf, Option<String>),
    /// A heading of this page.
    Here(String),
}

fn undo(s: &str) -> String {
    if !s.contains('%') { return s.into() }
    let (b, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        let hex = b.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| std::str::from_utf8(h).ok()).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| s.into())
}

fn scheme(u: &str) -> Option<&str> {
    let (a, _) = u.split_once(':')?;
    // one letter is a drive
    (a.len() > 1 && a.starts_with(|c: char| c.is_ascii_alphabetic()) && a.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))).then_some(a)
}

/// None: an address of a kind that is not opened (`javascript:`, `ms-settings:`...).
pub fn to(u: &str, base: Option<&Path>) -> Option<To> {
    let u = u.trim();
    if u.is_empty() || u.chars().any(char::is_control) { return None }
    if let Some(h) = u.strip_prefix('#') { return Some(To::Here(undo(h))) }
    match scheme(u).map(str::to_ascii_lowercase).as_deref() {
        Some("http" | "https" | "mailto") => return Some(To::Web(u.into())),
        Some("file") => {
            let p = undo(u[5..].trim_start_matches('/'));
            // `file:///C:/x`; with a computer's name it is `\\name\x`
            let p = if p.as_bytes().get(1) == Some(&b':') { p } else { format!("//{p}") };
            return Some(To::File(PathBuf::from(p.replace('/', std::path::MAIN_SEPARATOR_STR)), None));
        }
        Some(_) => return None,
        None => {}
    }
    if u.starts_with("www.") { return Some(To::Web(format!("https://{u}"))) }
    let (f, h) = match u.split_once('#') { Some((f, h)) => (f, Some(undo(h))), None => (u, None) };
    let f = undo(f).replace('/', std::path::MAIN_SEPARATOR_STR);
    let f = Path::new(&f);
    let f = if f.has_root() || f.components().next().is_some_and(|c| matches!(c, std::path::Component::Prefix(_))) { f.to_path_buf() } else { base?.join(f) };
    Some(To::File(f, h))
}

/// A picture that lies on this PC. One on another computer is not fetched: a page from somebody else could tell its
/// writer that it was opened, and Windows would sign in there.
pub fn local(u: &str, base: Option<&Path>) -> Option<PathBuf> {
    let Some(To::File(p, _)) = to(u, base) else { return None };
    let s = p.to_string_lossy();
    let away = |s: &str| s.starts_with("\\\\") || s.starts_with("//");
    // unless the page itself lies there
    (!away(&s) && !away(&undo(u.trim())) || base.is_some_and(|b| away(&b.to_string_lossy()) && p.starts_with(b))).then_some(p)
}

/// A file as an address in a page of `base`: relative where that is possible, spaces as `%20`.
pub fn from_file(p: &Path, base: Option<&Path>) -> String {
    let near = base.and_then(|b| {
        let same = b.components().zip(p.components()).take_while(|(a, b)| a == b).count();
        if same == 0 { return None }
        let up = b.components().count() - same;
        let mut s = "../".repeat(up);
        s += &p.components().skip(same).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        Some(s)
    });
    let s = near.unwrap_or_else(|| format!("file:///{}", p.to_string_lossy().replace('\\', "/").trim_start_matches('/')));
    let mut out = String::new();
    for c in s.chars() {
        match c {
            ' ' | '(' | ')' | '%' | '#' | '<' | '>' | '[' | ']' => out += &format!("%{:02X}", c as u32),
            c => out.push(c),
        }
    }
    out
}

/// The name a heading has in an address: small letters, `-` for spaces.
pub fn anchor(s: &str) -> String {
    s.trim().to_lowercase().chars().filter_map(|c| if c == ' ' { Some('-') } else { (c.is_alphanumeric() || c == '-' || c == '_').then_some(c) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_kinds_of_addresses() {
        let b = Path::new("/notes/a");
        assert_eq!(to("https://x.y/z", None), Some(To::Web("https://x.y/z".into())));
        assert_eq!(to("www.x.y", None), Some(To::Web("https://www.x.y".into())));
        assert_eq!(to("javascript:alert(1)", Some(b)), None);
        assert_eq!(to("ms-settings:x", Some(b)), None);
        assert_eq!(to("My%20page.md#To%20do", Some(b)), Some(To::File("/notes/a/My page.md".into(), Some("To do".into()))));
        assert_eq!(to("x.md", None), None);
        assert_eq!(to("#a", None), Some(To::Here("a".into())));
        assert_eq!(to("50%.md", Some(b)), Some(To::File("/notes/a/50%.md".into(), None)));
        assert_eq!(anchor(" To do, now "), "to-do-now");
    }

    #[test]
    fn a_picture_elsewhere_is_not_fetched() {
        let b = Path::new("/notes");
        assert_eq!(local("images/a%20b.png", Some(b)), Some("/notes/images/a b.png".into()));
        for u in ["https://x/a.png", "//host/share/a.png", "file://host/share/a.png", "\\\\host\\share\\a.png"] { assert_eq!(local(u, Some(b)), None, "{u}") }
    }

    #[test]
    fn a_file_becomes_an_address_that_leads_back() {
        let (b, p) = (Path::new("/n/one"), Path::new("/n/two/My (1) page#.md"));
        let u = from_file(p, Some(b));
        assert_eq!(u, "../two/My%20%281%29%20page%23.md");
        assert_eq!(to(&u, Some(b)), Some(To::File("/n/one/../two/My (1) page#.md".into(), None)));
        assert_eq!(to(&from_file(p, None), None), Some(To::File("//n/two/My (1) page#.md".into(), None)));
    }
}

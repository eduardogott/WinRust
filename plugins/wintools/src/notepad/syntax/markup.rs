//! The formats that are not made of words and strings: XML and HTML, Markdown, patches, and the keys of INI and YAML.
use super::{Kind, Lang, at, ident};

type Out<'a> = &'a mut dyn FnMut(usize, usize, Kind);

fn find(s: &[u16], from: usize, what: &str) -> Option<usize> {
    (from..s.len()).find(|&i| at(s, i, what, false))
}
fn is(c: Option<&u16>, b: u8) -> bool {
    c == Some(&(b as u16))
}
fn indent(s: &[u16]) -> usize {
    s.iter().take_while(|&&c| c == 32 || c == 9).count()
}

const IN_COMMENT: u8 = 1;
const IN_CDATA: u8 = 2;
const IN_TAG: u8 = 3;
/// A value in quotes that goes on: IN_TAG + 1 for ", + 2 for '
const QUOTES: [u8; 2] = *b"\"'";

pub(super) fn xml(s: &[u16], open: u8, out: Out) -> u8 {
    let (mut i, mut state) = (0, open);
    loop {
        match state {
            0 => {
                let Some(t) = find(s, i, "<") else { return 0 };
                if at(s, t, "<!--", false) {
                    (i, state) = (t, IN_COMMENT);
                } else if at(s, t, "<![CDATA[", false) {
                    (i, state) = (t, IN_CDATA);
                } else {
                    // the name of the tag, with the bracket
                    let mut e = t + 1;
                    while e < s.len() && (ident(s[e]) || matches!(s[e] as u8, b'/' | b'?' | b'!' | b':' | b'-' | b'.') && s[e] < 128) {
                        e += 1;
                    }
                    if e == t + 1 {
                        i = e; // a lonely <
                        continue;
                    }
                    out(t, e, Kind::Word);
                    (i, state) = (e, IN_TAG);
                }
            }
            IN_COMMENT | IN_CDATA => {
                let (end, kind) = if state == IN_COMMENT { ("-->", Kind::Comment) } else { ("]]>", Kind::Str) };
                let Some(e) = find(s, i, end) else {
                    out(i, s.len(), kind);
                    return state;
                };
                out(i, e + 3, kind);
                (i, state) = (e + 3, 0);
            }
            IN_TAG => {
                let Some(&c) = s.get(i) else { return IN_TAG };
                if c == b'>' as u16 || at(s, i, "/>", false) || at(s, i, "?>", false) {
                    let e = i + if c == b'>' as u16 { 1 } else { 2 };
                    out(i, e, Kind::Word);
                    (i, state) = (e, 0);
                } else if let Some(q) = QUOTES.iter().position(|&q| c == q as u16) {
                    let e = (i + 1..s.len()).find(|&k| s[k] == c);
                    out(i, e.map_or(s.len(), |e| e + 1), Kind::Str);
                    let Some(e) = e else { return IN_TAG + 1 + q as u8 };
                    i = e + 1;
                } else if ident(c) {
                    let e = (i..s.len()).find(|&k| !ident(s[k]) && !matches!(char::from_u32(s[k] as u32), Some(':' | '-' | '.'))).unwrap_or(s.len());
                    out(i, e, Kind::Key);
                    i = e;
                } else {
                    i += 1;
                }
            }
            _ => {
                let q = QUOTES[(state - IN_TAG - 1).min(1) as usize] as u16;
                let e = s.iter().position(|&c| c == q);
                out(0, e.map_or(s.len(), |e| e + 1), Kind::Str);
                let Some(e) = e else { return state };
                (i, state) = (e + 1, IN_TAG);
            }
        }
    }
}

/// `open`: 1 inside a block between ``` lines, 2 between ~~~ lines.
pub(super) fn markdown(s: &[u16], open: u8, out: Out) -> u8 {
    let i = indent(s);
    let fence = ["```", "~~~"].iter().position(|f| at(s, i, f, false)).map_or(0, |k| k as u8 + 1);
    if open > 0 || fence > 0 {
        out(0, s.len(), Kind::Str);
        return if open == 0 { fence } else if fence == open { 0 } else { open };
    }
    if is(s.get(i), b'#') {
        let n = s[i..].iter().take_while(|&&c| c == b'#' as u16).count();
        if n <= 6 && s.get(i + n).is_none_or(|&c| c == 32) {
            out(i, s.len(), Kind::Word);
            return 0;
        }
    }
    if is(s.get(i), b'>') {
        out(i, s.len(), Kind::Comment);
        return 0;
    }
    let mut k = i;
    let digits = s[i..].iter().take_while(|&&c| super::is_digit(c)).count();
    let mark = if digits > 0 && is(s.get(i + digits), b'.') { digits + 1 } else { usize::from(s.get(i).is_some_and(|&c| c < 128 && matches!(c as u8, b'-' | b'*' | b'+'))) };
    if mark > 0 && is(s.get(i + mark), b' ') {
        out(i, i + mark, Kind::Number);
        k = i + mark;
    }
    while k < s.len() {
        if s[k] == b'\\' as u16 {
            k += 2;
        } else if let Some(e) = is(s.get(k), b'`').then(|| find(s, k + 1, "`")).flatten() {
            out(k, e + 1, Kind::Str);
            k = e + 1;
        } else if let Some(e) = at(s, k, "**", false).then(|| find(s, k + 2, "**")).flatten() {
            out(k, e + 2, Kind::Type);
            k = e + 2;
        } else if let Some(m) = is(s.get(k), b'[').then(|| find(s, k + 1, "](")).flatten() {
            let Some(e) = find(s, m, ")") else { return 0 };
            out(k, m + 1, Kind::Key);
            out(m + 1, e + 1, Kind::Str);
            k = e + 1;
        } else {
            k += 1;
        }
    }
    0
}

pub(super) fn diff(s: &[u16], out: Out) -> u8 {
    let starts = |w: &str| at(s, 0, w, false);
    let kind = if starts("+++") || starts("---") || starts("diff ") || starts("index ") {
        Kind::Word
    } else if starts("@@") {
        Kind::Key
    } else if starts("+") {
        Kind::Comment
    } else if starts("-") {
        Kind::Str
    } else {
        return 0;
    };
    out(0, s.len(), kind);
    0
}

/// The section or the key at the beginning of the line. Where the value begins; MAX when there is none to read.
pub(super) fn ini_key(l: &Lang, s: &[u16], out: Out) -> usize {
    let i = indent(s);
    if l.line.iter().any(|c| at(s, i, c, false)) {
        return i;
    }
    if is(s.get(i), b'[') {
        // of the last bracket: [[table]] of TOML, [HKEY_…\{…}] of a registry file; a list has a comma or no end
        if let Some(e) = s.iter().rposition(|&c| c == b']' as u16).filter(|&e| !s[i..e].contains(&(b',' as u16))) {
            out(i, e + 1, Kind::Word);
            return e + 1;
        }
        return i;
    }
    let Some(eq) = s[i..].iter().position(|&c| c == b'=' as u16) else { return if l.words.is_empty() { usize::MAX } else { i } };
    // "Name"= of a registry file is a key too
    let end = i + s[i..i + eq].iter().rposition(|&c| c != 32 && c != 9).map_or(0, |e| e + 1);
    if end > i {
        out(i, end, Kind::Key);
    }
    i + eq + 1
}

pub(super) fn yaml_key(s: &[u16], out: Out) -> usize {
    let mut i = indent(s);
    while at(s, i, "- ", false) {
        i += 2 + indent(&s[i + 2..]);
    }
    if s.get(i).is_none_or(|&c| c < 128 && matches!(c as u8, b'#' | b'{' | b'[' | b'|' | b'>')) {
        return i;
    }
    // a colon belongs to a key when a space or nothing follows: not in http:// or 12:30
    let quote = s[i];
    let from = if quote == b'"' as u16 || quote == b'\'' as u16 { (i + 1..s.len()).find(|&k| s[k] == quote).unwrap_or(s.len()) } else { i };
    for k in from..s.len() {
        if s[k] == b'#' as u16 && k > 0 && s[k - 1] == 32 {
            break;
        }
        if s[k] == b':' as u16 && s.get(k + 1).is_none_or(|&c| c == 32) {
            out(i, k, Kind::Key);
            return k + 1;
        }
    }
    i
}

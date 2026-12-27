//! A saved mail message: who, what about, and its text parts (quoted-printable and base64 decoded, HTML without tags).
use super::{ansi, markup};

const MAX_DEPTH: usize = 8;
const MAX_PARTS: usize = 200;

pub(super) fn text(data: &[u8]) -> String {
    let mut out = String::new();
    let mut parts = MAX_PARTS;
    part(data, 0, &mut parts, &mut out);
    out
}

/// (headers unfolded, one to a line; body)
fn split(data: &[u8]) -> (String, &[u8]) {
    let mut at = 0;
    let mut head = String::new();
    for line in data.split_inclusive(|&b| b == b'\n') {
        at += line.len();
        let text = String::from_utf8_lossy(line);
        let text = text.trim_end_matches(['\r', '\n']);
        if text.is_empty() || head.len() > 1 << 16 {
            break;
        }
        if text.starts_with([' ', '\t']) && !head.is_empty() {
            head.pop(); // the line end before a folded line
            head.push(' ');
            head.push_str(text.trim_start());
        } else {
            head.push_str(text);
        }
        head.push('\n');
    }
    (head, &data[at..])
}

fn header<'a>(head: &'a str, name: &str) -> &'a str {
    head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|x| x.1.trim())).unwrap_or("")
}

/// `charset="utf-8"` of a header.
fn param<'a>(value: &'a str, name: &str) -> Option<&'a str> {
    value.split(';').skip(1).find_map(|p| p.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|x| x.1.trim().trim_matches('"')))
}

fn part(data: &[u8], depth: usize, parts: &mut usize, out: &mut String) {
    if depth > MAX_DEPTH || *parts == 0 {
        return;
    }
    *parts -= 1;
    let (head, body) = split(data);
    for name in ["Subject", "From", "To"] {
        let value = header(&head, name);
        if !value.is_empty() {
            out.push_str(&words(value));
            out.push('\n');
        }
    }
    let kind = header(&head, "Content-Type");
    let mime = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if mime.starts_with("multipart/") {
        let Some(boundary) = param(kind, "boundary").filter(|b| !b.is_empty()) else { return };
        for piece in pieces(body, format!("--{boundary}").as_bytes()) {
            part(piece, depth + 1, parts, out);
        }
    } else if mime == "message/rfc822" {
        part(body, depth + 1, parts, out);
    } else if mime.is_empty() || mime.starts_with("text/") {
        let bytes = match header(&head, "Content-Transfer-Encoding").to_ascii_lowercase().as_str() {
            "base64" => base64(body),
            "quoted-printable" => quoted(body, false),
            _ => body.to_vec(),
        };
        let text = charset(&bytes, param(kind, "charset").unwrap_or("utf-8"));
        out.push_str(&if mime == "text/html" { markup::html(&text) } else { text });
        out.push('\n');
    }
}

/// What lies between the boundary lines; the part before the first and after the closing one is not a part.
fn pieces<'a>(body: &'a [u8], mark: &[u8]) -> Vec<&'a [u8]> {
    let (mut out, mut from, mut at) = (vec![], None, 0);
    for line in body.split_inclusive(|&b| b == b'\n') {
        if line.starts_with(mark) {
            if let Some(from) = from {
                out.push(&body[from..at]);
            }
            let closing = line[mark.len()..].starts_with(b"--");
            from = (!closing && out.len() < MAX_PARTS).then_some(at + line.len());
        }
        at += line.len();
    }
    // a message cut short still has its last part
    if let Some(from) = from {
        out.push(&body[from.min(body.len())..]);
    }
    out
}

fn charset(bytes: &[u8], name: &str) -> String {
    let name = name.to_ascii_lowercase();
    let number = |prefix: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<u32>().ok());
    let page = match name.as_str() {
        "koi8-r" => Some(20866),
        "koi8-u" => Some(21866),
        "gb2312" | "gbk" => Some(936),
        "big5" => Some(950),
        "shift_jis" | "shift-jis" => Some(932),
        "euc-kr" => Some(949),
        "iso-2022-jp" => Some(50220),
        _ => number("windows-").or_else(|| number("cp")).or_else(|| number("iso-8859-").filter(|&n| n <= 16).map(|n| 28590 + n)),
    };
    match page {
        Some(page) => ansi(bytes, page),
        None => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `=?utf-8?B?...?=` in a header.
fn words(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    let mut after = false;
    while let Some(i) = rest.find("=?") {
        let word = (|| {
            let (name, tail) = rest[i + 2..].split_once('?')?;
            let (how, tail) = tail.split_once('?')?;
            let (coded, tail) = tail.split_once("?=")?;
            let bytes = match how {
                "B" | "b" => base64(coded.as_bytes()),
                "Q" | "q" => quoted(coded.as_bytes(), true),
                _ => return None,
            };
            Some((charset(&bytes, name.split('*').next().unwrap_or(name)), tail))
        })();
        let Some((text, tail)) = word else { break };
        // blanks between two such words are not part of the text
        if !(after && rest[..i].trim().is_empty()) {
            out.push_str(&rest[..i]);
        }
        out.push_str(&text);
        rest = tail;
        after = true;
    }
    out.push_str(rest);
    out
}

fn base64(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    let (mut bits, mut have) = (0u32, 0);
    for &b in data {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                (bits, have) = (0, 0);
                continue;
            }
            _ => continue,
        };
        bits = bits << 6 | v as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    out
}

/// `=C3=A9`; a `=` at the end of a line joins it to the next. `header`: `_` is a space.
fn quoted(data: &[u8], header: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        i += 1;
        if b == b'=' {
            let hex = data.get(i..i + 2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
            if let Some(x) = hex {
                out.push(x);
                i += 2;
            } else if data[i..].starts_with(b"\r\n") {
                i += 2;
            } else if data.get(i) == Some(&b'\n') {
                i += 1;
            } else {
                out.push(b);
            }
        } else {
            out.push(if header && b == b'_' { b' ' } else { b });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_and_coded_parts() {
        let mail = "Subject: =?utf-8?B?0J/RgNC40LLQtdGC?=\r\n =?utf-8?Q?_world?=\r\nFrom: a@b\r\nContent-Type: multipart/mixed;\r\n boundary=\"X\"\r\n\r\npreamble\r\n--X\r\nContent-Type: text/plain; charset=windows-1251\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n=CF=F0=E8 soft=\r\nwrap\r\n--X\r\nContent-Type: text/html\r\nContent-Transfer-Encoding: base64\r\n\r\nPHA+aGkgPGI+dGhlcmU8L2I+PC9wPg==\r\n--X\r\nContent-Type: image/png\r\n\r\nbinary-junk\r\n--X--\r\nepilogue\r\n";
        let got = text(mail.as_bytes());
        for part in ["Привет world", "a@b", "При softwrap", "hi there"] {
            assert!(got.contains(part), "{part}: {got}");
        }
        assert!(!got.contains("junk") && !got.contains("preamble") && !got.contains("epilogue"), "{got}");
    }

    #[test]
    fn hostile_messages() {
        // a boundary inside itself, over and over
        let nest = "Content-Type: multipart/mixed; boundary=X\n\n--X\n".repeat(10_000);
        text(nest.as_bytes());
        let cut = b"Subject: =?utf-8?B?xx?= =?\nContent-Type: multipart/x; boundary=b\n\n--b\n\n=\n--b";
        for n in 0..=cut.len() {
            text(&cut[..n]);
        }
        assert_eq!(quoted(b"a=ZZ b=", false), b"a=ZZ b=");
        assert_eq!(base64(b"aGk=aGk="), b"hihi");
    }
}

//! Rich Text Format: the words, without control words and the tables of fonts, colours and pictures.
use super::ansi;

/// Groups that hold no words of the document.
const SKIPPED: &[&str] = &["fonttbl", "colortbl", "stylesheet", "info", "pict", "object", "themedata", "colorschememapping", "latentstyles", "datastore", "listtable", "listoverridetable", "rsidtbl", "generator", "xmlnstbl", "fldinst", "filetbl", "revtbl"];

#[derive(Clone, Copy)]
struct Group {
    skip: bool,
    fallback: usize, // bytes that stand for a \u character for readers without Unicode
}

pub(super) fn text(data: &[u8]) -> String {
    let mut out = String::new();
    let mut bytes: Vec<u8> = vec![]; // text in the code page, not yet decoded
    let mut high: Option<u16> = None;
    let mut page = 1252;
    let mut group = Group { skip: false, fallback: 1 };
    let mut stack = vec![];
    let mut deeper = 0usize; // groups past what is kept
    let mut skip_bytes = 0usize;
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        i += 1;
        let literal = match b {
            b'{' => {
                if stack.len() < 256 { stack.push(group) } else { deeper += 1 }
                None
            }
            b'}' => {
                if deeper > 0 { deeper -= 1 } else if let Some(g) = stack.pop() { group = g }
                skip_bytes = 0;
                None
            }
            b'\r' | b'\n' => None,
            b'\\' => {
                let Some(&c) = data.get(i) else { break };
                if c.is_ascii_alphabetic() {
                    let start = i;
                    while i < data.len() && i - start < 32 && data[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&data[start..i]).unwrap_or("");
                    let digits = i;
                    i += usize::from(data.get(i) == Some(&b'-'));
                    while i < data.len() && i - digits < 11 && data[i].is_ascii_digit() {
                        i += 1;
                    }
                    let number: Option<i64> = std::str::from_utf8(&data[digits..i]).ok().and_then(|s| s.parse().ok());
                    i += usize::from(data.get(i) == Some(&b' '));
                    flush(&mut bytes, page, &mut out);
                    match word {
                        "par" | "line" | "row" | "sect" | "page" if !group.skip => out.push('\n'),
                        "tab" | "cell" if !group.skip => out.push('\t'),
                        "emdash" if !group.skip => out.push('\u{2014}'),
                        "endash" if !group.skip => out.push('\u{2013}'),
                        "lquote" | "rquote" if !group.skip => out.push('\''),
                        "ldblquote" | "rdblquote" if !group.skip => out.push('"'),
                        "ansicpg" => page = number.and_then(|n| u32::try_from(n).ok()).unwrap_or(1252),
                        "uc" => group.fallback = number.map_or(1, |n| n.clamp(0, 16) as usize),
                        "u" => {
                            let unit = number.unwrap_or(0) as u16; // negative above 32767
                            if !group.skip {
                                if (0xd800..0xdc00).contains(&unit) {
                                    high = Some(unit);
                                } else {
                                    let units = high.take().into_iter().chain([unit]);
                                    out.extend(char::decode_utf16(units).map(|c| c.unwrap_or('\u{fffd}')));
                                }
                            }
                            skip_bytes = group.fallback;
                        }
                        "bin" => i = i.saturating_add(number.map_or(0, |n| n.max(0) as usize)).min(data.len()),
                        w if SKIPPED.contains(&w) => group.skip = true,
                        _ => {}
                    }
                    None
                } else {
                    i += 1;
                    match c {
                        b'\'' => {
                            let hex = data.get(i..i + 2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
                            i = (i + 2).min(data.len());
                            hex
                        }
                        b'\\' | b'{' | b'}' => Some(c),
                        b'~' => Some(b' '),
                        b'*' => {
                            group.skip = true; // "a reader that does not know it leaves it out"
                            None
                        }
                        b'\r' | b'\n' => {
                            flush(&mut bytes, page, &mut out);
                            if !group.skip { out.push('\n') }
                            None
                        }
                        _ => None,
                    }
                }
            }
            _ => Some(b),
        };
        if let Some(x) = literal {
            if skip_bytes > 0 {
                skip_bytes -= 1;
            } else if !group.skip {
                bytes.push(x);
            }
        }
    }
    flush(&mut bytes, page, &mut out);
    out
}

/// Bytes of a double-byte code page come one `\'xx` at a time: they are decoded together.
fn flush(bytes: &mut Vec<u8>, page: u32, out: &mut String) {
    if bytes.is_empty() {
        return;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) if s.is_ascii() => out.push_str(s),
        _ => out.push_str(&ansi(bytes, page)),
    }
    bytes.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_without_the_markup() {
        let doc = br"{\rtf1\ansi\ansicpg1251\deff0{\fonttbl{\f0 Arial;}}{\*\generator X;}{\pict 0102aabb}\f0\fs20 Hel{\b lo}\par \'cf\'f0\'e8\'e2\'e5\'f2\tab \u1084?\u1080?\u1088?\par a\{b\}\\c}";
        assert_eq!(text(doc), "Hello\nПривет\tмир\na{b}\\c");
        assert_eq!(text(br"{\uc2 \u-10179 ??\u-8704 ??}"), "\u{1f600}");
    }

    #[test]
    fn broken_files_do_not_panic() {
        for doc in [&br"\"[..], br"\'", br"\'z", br"\bin999999999999 x", br"\u", br"}}}}", &b"{".repeat(100_000)] {
            text(doc);
        }
        let doc = br"{\rtf1 {\fonttbl x} \'e9 \u233? end}";
        for n in 0..doc.len() {
            text(&doc[..n]);
        }
    }
}

//! `.sha256`-like and `.sfv` files: writing them, and reading ones that may come from anywhere. No Windows calls.
use super::algo::Algo;

pub(crate) const MAX_BYTES: u64 = 16 << 20;
pub(crate) const MAX_LINES: usize = 100_000;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Line { pub(crate) name: String, pub(crate) algo: Algo, pub(crate) sum: String }

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Parsed { pub(crate) lines: Vec<Line>, pub(crate) bad: usize, pub(crate) cut: bool }

/// UTF-8 with or without its mark, or UTF-16 with one (PowerShell writes that).
pub(crate) fn decode(bytes: &[u8]) -> String {
    let wide = |b: &[u8], big: bool| {
        let units: Vec<u16> = b.chunks_exact(2).map(|p| if big { u16::from_be_bytes([p[0], p[1]]) } else { u16::from_le_bytes([p[0], p[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, false),
        [0xFE, 0xFF, rest @ ..] => wide(rest, true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// The parts of a name below the file's own folder. None for anything that could lead elsewhere: absolute, `..`, a drive or
/// stream (`:`), wildcards, control characters.
pub(crate) fn safe_parts(name: &str) -> Option<Vec<&str>> {
    if name.starts_with(['/', '\\']) || name.len() > 4096 || name.chars().any(|c| c.is_control() || ":*?\"<>|".contains(c)) { return None; }
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
    // Windows drops dots and spaces at the end: ".. " and "..." must not mean the folder above
    let up = |p: &&str| p.trim_end_matches([' ', '.']).is_empty();
    (!parts.is_empty() && !parts.iter().any(up)).then_some(parts)
}

fn hex(s: &str) -> Option<(Algo, String)> {
    let a = Algo::of_digits(s.len())?;
    s.bytes().all(|b| b.is_ascii_hexdigit()).then(|| (a, s.to_ascii_lowercase()))
}

fn line(text: &str, sfv: bool) -> Option<Line> {
    if sfv {
        let (name, sum) = text.trim_end().rsplit_once([' ', '\t'])?;
        let (algo, sum) = hex(sum).filter(|h| h.0 == Algo::Crc32)?;
        return Some(Line { name: name.trim_end().to_string(), algo, sum });
    }
    // BSD style: "SHA256 (name) = hash"
    if let Some((head, sum)) = text.trim_end().rsplit_once(") = ") {
        if let Some((tag, name)) = head.split_once(" (") {
            if tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                let (algo, sum) = hex(sum)?;
                return Some(Line { name: name.to_string(), algo, sum });
            }
        }
    }
    // GNU style: "hash *name" or "hash  name"; a leading \ says the name is escaped
    let (escaped, text) = match text.strip_prefix('\\') { Some(t) => (true, t), None => (false, text) };
    let (sum, rest) = text.split_once([' ', '\t'])?;
    let (algo, sum) = hex(sum)?;
    let name = rest.strip_prefix([' ', '*']).unwrap_or(rest);
    let name = if escaped { name.replace("\\\\", "\\") } else { name.to_string() };
    (!name.is_empty()).then_some(Line { name, algo, sum })
}

/// Lines that are no checksum of a file are counted, not guessed at.
pub(crate) fn parse(text: &str, sfv: bool) -> Parsed {
    let mut out = Parsed::default();
    for raw in text.lines() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') { continue; }
        if out.lines.len() + out.bad >= MAX_LINES { out.cut = true; break; }
        match line(t, sfv) { Some(l) => out.lines.push(l), None => out.bad += 1 }
    }
    out
}

/// The text of a new file. `rows`: the name relative to where the file goes, with `/`, and its value.
pub(crate) fn write(algo: Algo, rows: &[(String, String)]) -> String {
    rows.iter().map(|(name, sum)| if algo == Algo::Crc32 { format!("{} {}\r\n", name.replace('/', "\\"), sum.to_uppercase()) } else { format!("{sum} *{name}\n") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "900150983cd24fb0d6963f7d28e17f72";

    #[test]
    fn reads_the_common_shapes() {
        let text = format!("# c\n; c\n{A} *a b.iso\n{}  sub/c.txt\r\nMD5 (x (1).zip) = {A}\n\\{A} *d\\\\e\nnonsense\n{A}\n", A.to_uppercase());
        let p = parse(&text, false);
        let names: Vec<&str> = p.lines.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["a b.iso", "sub/c.txt", "x (1).zip", "d\\e"]);
        assert!(p.lines.iter().all(|l| l.sum == A && l.algo == Algo::Md5));
        assert_eq!(p.bad, 2);
        let p = parse("; made by x\r\nmy file.bin 352441C2\r\nbad.bin xyz\r\n", true);
        assert_eq!(p.lines, [Line { name: "my file.bin".into(), algo: Algo::Crc32, sum: "352441c2".into() }]);
        assert_eq!(p.bad, 1);
    }

    #[test]
    fn what_is_written_is_read_back() {
        let rows = vec![("a.txt".to_string(), A.to_string()), ("d/ü (2).txt".to_string(), A.to_string())];
        let back = parse(&write(Algo::Md5, &rows), false);
        assert_eq!(back.lines.iter().map(|l| (l.name.clone(), l.sum.clone())).collect::<Vec<_>>(), rows);
        let back = parse(&write(Algo::Crc32, &[("d/x y".into(), "352441c2".into())]), true);
        assert_eq!((back.lines[0].name.as_str(), back.lines[0].sum.as_str()), ("d\\x y", "352441c2"));
    }

    #[test]
    fn no_name_leads_out_of_the_folder() {
        for bad in [r"..\x", "a/../../x", r"C:\x", "c:x", r"\x", "/etc/x", r"\\server\share\x", "a.txt:stream", "a/.. /x", "a/.../x", "x*", "a?b", "a\0b", "", ".", "./"] {
            assert_eq!(safe_parts(bad), None, "{bad:?}");
        }
        assert_eq!(safe_parts(r"./a\b//c.txt"), Some(vec!["a", "b", "c.txt"]));
        assert_eq!(safe_parts("..a/b.."), Some(vec!["..a", "b.."]));
    }

    #[test]
    fn text_of_any_encoding() {
        assert_eq!(decode(b"\xEF\xBB\xBFab"), "ab");
        assert_eq!(decode(b"\xFF\xFEa\0b\0"), "ab");
        assert_eq!(decode(b"\xFE\xFF\0a\0b\x00"), "ab");
    }
}

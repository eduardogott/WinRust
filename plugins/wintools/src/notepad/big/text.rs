//! From the bytes of a row to what is painted, and back from a place in it.
use super::super::codec::{Enc, ansi_to_string};
use super::rows::unit;

/// The characters of a row as UTF-16. What cannot be read becomes U+FFFD; nothing is refused.
pub fn units(b: &[u8], enc: Enc) -> Vec<u16> {
    let pairs = |f: fn([u8; 2]) -> u16| b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect();
    match enc {
        Enc::Utf16Le => pairs(u16::from_le_bytes),
        Enc::Utf16Be => pairs(u16::from_be_bytes),
        Enc::Ansi => ansi_to_string(b).encode_utf16().collect(),
        _ => String::from_utf8_lossy(b).encode_utf16().collect(),
    }
}

const TAB: usize = 8;

/// The row as it is painted: tabs are spaces, control characters have a sign. The second list says where each character
/// begins in it (one more at the end).
pub fn shown(row: &[u16]) -> (Vec<u16>, Vec<u32>) {
    let (mut out, mut at) = (Vec::with_capacity(row.len()), Vec::with_capacity(row.len() + 1));
    for &c in row {
        at.push(out.len() as u32);
        match c {
            9 => out.resize((out.len() / TAB + 1) * TAB, 32),
            0..32 => out.push(0x2400 + c),
            _ => out.push(c),
        }
    }
    at.push(out.len() as u32);
    (out, at)
}

/// The byte of a row that its character `col` begins with.
pub fn byte_of(b: &[u8], enc: Enc, col: usize) -> usize {
    if unit(enc) == 2 {
        return (col * 2).min(b.len());
    }
    let (mut units_seen, mut at) = (0, 0);
    if enc == Enc::Ansi {
        // a code page may have characters of two bytes
        let text = ansi_to_string(b);
        let head: String = text.chars().take_while(|c| { units_seen += c.len_utf16(); units_seen <= col }).collect();
        return super::super::codec::string_to_ansi(&head).map_or(col, |v| v.len()).min(b.len());
    }
    for piece in b.utf8_chunks() {
        for c in piece.valid().chars() {
            if units_seen >= col {
                return at;
            }
            units_seen += c.len_utf16();
            at += c.len_utf8();
        }
        if !piece.invalid().is_empty() {
            if units_seen >= col {
                return at;
            }
            units_seen += 1;
            at += piece.invalid().len();
        }
    }
    at
}

/// The word around a character, for a double click.
pub fn word(row: &[u16], col: usize) -> (usize, usize) {
    let in_word = |c: u16| c == u16::from(b'_') || (0xD800..0xE000).contains(&c) || char::from_u32(c.into()).is_some_and(char::is_alphanumeric);
    if row.get(col).is_none_or(|&c| !in_word(c)) {
        return (col.min(row.len()), (col + 1).min(row.len()));
    }
    let from = row[..col].iter().rposition(|&c| !in_word(c)).map_or(0, |i| i + 1);
    (from, row[col..].iter().position(|&c| !in_word(c)).map_or(row.len(), |i| col + i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_and_control_characters_are_seen() {
        let row: Vec<u16> = "a\tb\0".encode_utf16().collect();
        let (s, at) = shown(&row);
        assert_eq!(String::from_utf16(&s).unwrap(), "a       b\u{2400}");
        assert_eq!(at, [0, 1, 8, 9, 10]);
    }

    #[test]
    fn a_column_has_its_byte() {
        let b = "aы🙂z".as_bytes();
        assert_eq!([0, 1, 2, 4, 5, 9].map(|c| byte_of(b, Enc::Utf8, c)), [0, 1, 3, 7, 8, 8]);
        assert_eq!(units(b"a\xFFb", Enc::Utf8).len(), 3);
        assert_eq!([1, 2].map(|c| byte_of(b"a\xFFb", Enc::Utf8, c)), [1, 2]);
        assert_eq!(byte_of(&[0; 6], Enc::Utf16Le, 2), 4);
    }

    #[test]
    fn a_double_click_takes_the_word() {
        let row: Vec<u16> = "не foo_1!".encode_utf16().collect();
        assert_eq!([word(&row, 4), word(&row, 0), word(&row, 2), word(&row, 99)], [(3, 8), (0, 2), (2, 3), (9, 9)]);
    }
}

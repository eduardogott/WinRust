use super::*;
use std::io::Cursor;

fn index(b: &[u8], enc: Enc, bom: usize) -> Index {
    let mut i = Index::default();
    Index::build(Cursor::new(b), enc, bom, |fresh, now| {
        i.add(fresh, now);
        true
    })
    .unwrap();
    i
}
fn all(b: &[u8], enc: Enc, bom: usize) -> Vec<(String, u64, bool)> {
    let i = index(b, enc, bom);
    let rows = i.rows_at(Cursor::new(b), enc, 0, 1_000_000).unwrap();
    assert_eq!(rows.len() as u64, i.rows);
    assert!(i.whole);
    rows.into_iter().map(|r| (String::from_utf8_lossy(&r.bytes).into_owned(), r.line, r.first)).collect()
}

#[test]
fn rows_are_the_lines_of_the_file() {
    let row = |s: &str, l| (s.to_string(), l, true);
    assert_eq!(all(b"a\r\nb\n\nc", Enc::Utf8, 0), [row("a", 0), row("b", 1), row("", 2), row("c", 3)]);
    assert_eq!(all(b"a\n", Enc::Utf8, 0), [row("a", 0), row("", 1)]);
    assert_eq!(all(b"", Enc::Utf8, 0), [row("", 0)]);
    assert_eq!(all(b"\xEF\xBB\xBFx", Enc::Utf8Bom, 3), [row("x", 0)]);
}

#[test]
fn utf16_has_its_own_line_ends() {
    // U+0A0D and U+0D0A hold the bytes of a line end but are none
    let text = "a\u{0A0D}\r\n\u{0D0A}b";
    for (enc, f) in [(Enc::Utf16Le, u16::to_le_bytes as fn(u16) -> [u8; 2]), (Enc::Utf16Be, u16::to_be_bytes)] {
        let b: Vec<u8> = text.encode_utf16().flat_map(f).chain([7]).collect();
        let i = index(&b, enc, 0);
        assert_eq!((i.rows, i.lines), (2, 2));
        let r = i.rows_at(Cursor::new(&b), enc, 1, 9).unwrap();
        assert_eq!((r.len(), r[0].at, r[0].bytes.len()), (1, 8, 4));
    }
}

#[test]
fn a_long_line_goes_on_without_cutting_a_character() {
    let long = "ы".repeat(ROW) + "\nend";
    let v = all(("x".to_string() + &long).as_bytes(), Enc::Utf8, 0);
    assert_eq!(v.iter().map(|r| (r.1, r.2)).collect::<Vec<_>>(), [(0, true), (0, false), (0, false), (1, true)]);
    assert!(v.iter().all(|r| !r.0.contains('\u{FFFD}')));
    // the line end right at the edge makes no empty row more
    let edge = "z".repeat(ROW - 1) + "\r\nq";
    assert_eq!(all(edge.as_bytes(), Enc::Utf8, 0).iter().map(|r| (r.0.len(), r.1, r.2)).collect::<Vec<_>>(), [(ROW - 1, 0, true), (0, 0, false), (1, 1, true)]);
}

#[test]
fn every_row_is_found_by_number_line_and_byte() {
    let mut text = String::new();
    for i in 0..9000 {
        text += &format!("line {i} {}\n", "w".repeat(if i % 1000 == 7 { 300_000 } else { i % 90 }));
    }
    let b = text.as_bytes();
    let i = index(b, Enc::Utf8, 0);
    assert_eq!(i.lines, 9001);
    assert!(i.marks.len() > 10);
    for line in [0u64, 6, 7, 8, 1023, 1024, 5007, 8999, 9000] {
        let row = i.row_of_line(Cursor::new(b), Enc::Utf8, line).unwrap().unwrap();
        let r = &i.rows_at(Cursor::new(b), Enc::Utf8, row, 1).unwrap()[0];
        assert!(r.first && r.line == line, "{line}");
        if line < 9000 {
            assert!(r.bytes.starts_with(format!("line {line} ").as_bytes()));
        }
        assert_eq!(i.row_of_byte(Cursor::new(b), Enc::Utf8, r.at).unwrap(), if line < 9000 { Some(row) } else { None });
    }
    let deep = i.row_of_line(Cursor::new(b), Enc::Utf8, 7).unwrap().unwrap();
    let r = &i.rows_at(Cursor::new(b), Enc::Utf8, deep + 50, 1).unwrap()[0];
    assert_eq!((r.line, r.first), (7, false));
    assert_eq!(i.row_of_byte(Cursor::new(b), Enc::Utf8, r.at + 9).unwrap(), Some(deep + 50));
    assert_eq!(i.row_of_line(Cursor::new(b), Enc::Utf8, 99_999).unwrap(), None);
}

#[test]
fn the_beginning_tells_the_encoding() {
    assert_eq!(sniff("текст\n".as_bytes()), Some((Enc::Utf8, 0)));
    assert_eq!(sniff(&"текст".as_bytes()[..5]), Some((Enc::Utf8, 0)));
    assert_eq!(sniff(b"\xF2\xE5\xEA\xF1\xF2\n"), Some((Enc::Ansi, 0)));
    assert_eq!(sniff(b"\xFF\xFEa\0"), Some((Enc::Utf16Le, 2)));
    assert_eq!(sniff(b"MZ\0\0\0\x04"), None);
}

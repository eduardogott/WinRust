use super::*;

const SAMPLE: &str = "# Copyright (c) Microsoft\r\n#\r\n#      102.54.94.97     rhino.acme.com          # source server\r\n\r\n127.0.0.1       localhost\r\n  ::1  localhost a.b   # both\r\n# >>> WinRust DNS block >>>\r\n0.0.0.0 ads.example\r\n# <<< WinRust DNS block <<<\r\nlast line is junk";

#[test]
fn a_file_comes_back_byte_for_byte() {
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("1.2.3.4 a\r\n# é\n".encode_utf16().flat_map(u16::to_le_bytes)).chain([7]).collect();
    let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain("1.2.3.4 a".encode_utf16().flat_map(u16::to_be_bytes)).collect();
    for bytes in [SAMPLE.as_bytes(), b"", b"\n\n", b"\r", b"a\rb\r\r\n", b"\xEF\xBB\xBF127.0.0.1 x\n", b"# \xcf\xf0\xe8\r\n1.1.1.1 x # \xff\xfe", &utf16, &be] {
        assert_eq!(Hosts::parse(bytes).bytes(), bytes);
    }
    assert_eq!(Hosts::parse(&utf16).entry_at(0).unwrap().address, "1.2.3.4");
}

#[test]
fn entries_are_found_and_comments_are_not() {
    let h = Hosts::parse(SAMPLE.as_bytes());
    let found: Vec<_> = h.entries().iter().map(|&i| (h.entry_at(i).unwrap(), h.lines[i].locked)).collect();
    assert_eq!(found.len(), 4);
    assert!(!found[0].0.on && found[0].0.comment == "source server");
    assert_eq!((found[2].0.names.len(), found[2].0.comment.as_str(), found[3].1), (2, "both", true));
    assert!(entry("# localhost name resolution is handled within DNS itself.").is_none());
    assert!(entry("1.2.3.4 a\rb").is_none());
}

#[test]
fn switching_touches_only_the_mark_and_locked_lines_stay() {
    let mut h = Hosts::parse(SAMPLE.as_bytes());
    let e = h.entries();
    h.toggle(e[2]);
    assert!(h.decode(&h.lines[e[2]].text).starts_with("  # ::1  localhost"));
    h.toggle(e[2]);
    assert_eq!(h.bytes(), SAMPLE.as_bytes());
    h.toggle(e[3]);
    h.remove(&[e[3]]);
    let mut same = h.entry_at(e[3]).unwrap();
    same.on = false;
    h.change(e[3], &same).unwrap();
    assert_eq!(h.bytes(), SAMPLE.as_bytes());
    h.toggle(e[0]);
    assert!(h.decode(&h.lines[e[0]].text).starts_with("102.54.94.97     rhino"));
}

#[test]
fn adding_goes_before_the_block_and_changing_keeps_an_old_comment() {
    let mut h = Hosts::parse(SAMPLE.as_bytes());
    let at = h.add(&typed(true, " 10.0.0.1 ", "nas, nas.local", "box").unwrap()).unwrap();
    let text = String::from_utf8(h.bytes()).unwrap();
    assert!(text.contains("# both\r\n10.0.0.1\tnas nas.local\t# box\r\n# >>> WinRust"), "{text}");
    h.remove(&[at]);
    assert_eq!(h.bytes(), SAMPLE.as_bytes());

    let mut ansi = Hosts::parse(b"1.1.1.1 x   # \xcf\xf0\n");
    let mut e = ansi.entry_at(0).unwrap();
    e.address = "2.2.2.2".into();
    ansi.change(0, &e).unwrap();
    assert_eq!(ansi.bytes(), b"2.2.2.2\tx   # \xcf\xf0\n");
    e.comment = "пр".into();
    assert_eq!(ansi.change(0, &e), Err(Invalid::Comment));

    let mut no_end = Hosts::parse(b"1.1.1.1 x");
    no_end.add(&e_of("2.2.2.2", "y")).unwrap();
    assert_eq!(no_end.bytes(), b"1.1.1.1 x\r\n2.2.2.2\ty\r\n");
}

fn e_of(a: &str, n: &str) -> Entry {
    typed(true, a, n, "").unwrap()
}

#[test]
fn what_is_typed_is_checked() {
    assert!(valid_address("fe80::1%12") && valid_address("::") && !valid_address("1.2.3.4%1") && !valid_address("1.2.3") && !valid_address("example.com"));
    assert!(valid_name("a-b_c.example.") && !valid_name("-a") && !valid_name("a..b") && !valid_name("a b") && !valid_name("é.com") && !valid_name(&"a".repeat(64)));
    assert_eq!(typed(true, "x", "a", ""), Err(Invalid::Address));
    assert_eq!(typed(true, "1.1.1.1", "a#", ""), Err(Invalid::Name));
    assert_eq!(typed(true, "1.1.1.1", "a b c d e f g h i j", ""), Err(Invalid::TooManyNames));
    assert_eq!(typed(true, "1.1.1.1", "a", "x\ny"), Err(Invalid::Comment));
}

#[test]
fn the_elevated_step_takes_only_entries_and_comments_and_keeps_the_block() {
    let old = SAMPLE.as_bytes();
    let good = SAMPLE.replace("127.0.0.1       localhost", "# note\r\n10.0.0.2 pc");
    assert!(Hosts::acceptable(old, old) && Hosts::acceptable(old, good.as_bytes()));
    for bad in [SAMPLE.replace("127.0.0.1       localhost", "evil stuff"), SAMPLE.replace("0.0.0.0 ads.example\r\n", ""), format!("\u{feff}{SAMPLE}")] {
        assert!(!Hosts::acceptable(old, bad.as_bytes()), "{bad}");
    }
}

#[test]
fn a_huge_file_is_quick() {
    let big = "0.0.0.0 ads.example.com\r\n".repeat(150_000);
    let t = std::time::Instant::now();
    let mut h = Hosts::parse(big.as_bytes());
    assert_eq!(h.entries().len(), 150_000);
    h.toggle(5);
    assert!(Hosts::acceptable(big.as_bytes(), &h.bytes()));
    assert!(t.elapsed().as_secs() < 10);
}

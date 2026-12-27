use super::*;

const RE: Opts = Opts { case: false, word: false, regex: true };
const PLAIN: Opts = Opts { case: false, word: false, regex: false };

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn find(text: &str, pattern: &str, o: Opts) -> Vec<(u32, u32)> {
    scan(&haystack(&u(text)), &build(pattern, o).unwrap(), || true).unwrap()
}

fn replaced(text: &str, pattern: &str, with: &str, o: Opts) -> (String, usize) {
    let units = u(text);
    let change = replace_all(&units, &haystack(&units), &build(pattern, o).unwrap(), with, o.regex, || true).unwrap();
    let Some(c) = change else { return (text.into(), 0) };
    let all = [&units[..c.from as usize], &c.text, &units[c.to as usize..]].concat();
    (String::from_utf16(&all).unwrap(), c.count)
}

#[test]
fn lines_are_the_lines_of_the_screen() {
    assert_eq!(find("ab\rab\r\rab", "^ab$", RE), [(0, 2), (3, 5), (7, 9)]);
    assert_eq!(find("ab\rab", r"b\na", RE), [(1, 4)]);
    assert_eq!(find("a\rb", "a.b", RE), [], "a dot is no line end");
    assert_eq!(find("a\r\rb", "^$", RE), [(2, 2)]);
}

#[test]
fn places_count_utf16_units() {
    assert_eq!(find("🙂🙂x🙂", "x", PLAIN), [(4, 5)]);
    assert_eq!(find("a🙂b", ".", RE), [(0, 1), (1, 3), (3, 4)]);
    assert_eq!(replaced("🙂-🙂", "(🙂)-", "$1$1+", RE), ("🙂🙂+🙂".into(), 1));
    let hay = haystack(&u("🙂x"));
    assert_eq!([0, 1, 2, 3, 9].map(|n| byte_of(&hay, n)), [0, 4, 4, 5, 5]);
    // half a pair keeps its place, and stays as it is outside the matches
    let odd = [0xD800, u16::from(b'a')];
    let c = replace_all(&odd, &haystack(&odd), &build("a", RE).unwrap(), "b", true, || true).unwrap().unwrap();
    assert_eq!((c.from, c.to, c.text), (1, 2, u("b")));
}

#[test]
fn empty_matches_end() {
    assert_eq!(find("aaa", "x*", RE).len(), 4);
    assert_eq!(replaced("ab\rc", "^", "> ", RE), ("> ab\r> c".into(), 2));
    assert_eq!(replaced("abc", "x*", "-", RE), ("-a-b-c-".into(), 4));
    let found = find("ab", "x*", RE);
    let mut at = (0, 0);
    let seen: Vec<_> = (0..4).map(|_| { at = found[step(&found, at, false).unwrap()]; at.0 }).collect();
    assert_eq!(seen, [1, 2, 0, 1]);
}

#[test]
fn next_and_previous_go_round() {
    let f = [(1, 3), (5, 7)];
    assert_eq!([(0, 0), (1, 1), (1, 3), (5, 7), (8, 8), (4, 4)].map(|s| step(&f, s, false).unwrap()), [0, 0, 1, 0, 0, 1]);
    assert_eq!([(0, 0), (1, 3), (5, 7), (8, 8), (4, 4), (2, 2)].map(|s| step(&f, s, true).unwrap()), [1, 1, 0, 1, 0, 1]);
    assert_eq!(step(&[], (0, 0), false), None);
}

#[test]
fn replacements_take_groups_and_escapes() {
    assert_eq!(replaced("k=v", r"(\w)=(\w)", r"$2:${1}\t\$1 $$\n$1st", RE).0, "v:k\t$1 $\rkst");
    assert_eq!(replaced("k=v", r"(?P<key>\w)=", "${key}>", RE).0, "k>v");
    assert_eq!(replaced("a.b", ".", r"$1\n", PLAIN), (r"a$1\nb".into(), 1), "plain text is taken as typed");
    assert_eq!(template(r"a\\n\q\"), "a\\n\\q\\");
}

#[test]
fn case_and_whole_words() {
    assert_eq!(find("Да ДА да", "да", PLAIN).len(), 3);
    assert_eq!(find("Да ДА да", "да", Opts { case: true, ..PLAIN }), [(6, 8)]);
    let word = Opts { word: true, ..PLAIN };
    assert_eq!(find("cat concat cat_ cat.", "cat", word), [(0, 3), (16, 19)]);
    assert_eq!(find("x.foo() .foo", ".foo", word), [(8, 12)]);
    assert_eq!(find("ab abc", "a.", Opts { word: true, ..RE }), [(0, 2)]);
    assert_eq!(find("ab abc", "(?x) a b # both", Opts { word: true, ..RE }), [(0, 2)]);
    assert!(build("a)(b", Opts { word: true, ..RE }).is_err());
}

#[test]
fn bad_patterns_are_said_shortly() {
    assert_eq!(build("(", RE).unwrap_err(), "unclosed group");
    assert!(!build(r"\1", RE).unwrap_err().is_empty());
    assert_eq!(build(r"(?:\w{1000}){1000}", RE).unwrap_err(), "", "too large");
    assert_eq!(build(&"a".repeat(20_000), PLAIN).unwrap_err(), "");
    assert!(build("(", PLAIN).is_ok());
}

#[test]
fn only_an_exact_match_is_replaced_alone() {
    let (hay, re) = (haystack(&u("foo1 foo2")), build(r"foo(\d)", RE).unwrap());
    assert_eq!(replacement_at(&hay, &re, 5, 9, "$1", true), Some(u("2")));
    assert_eq!(replacement_at(&hay, &re, 5, 8, "$1", true), None);
    assert_eq!(replacement_at(&hay, &re, 6, 9, "$1", true), None);
}

#[test]
fn a_search_can_be_stopped() {
    let re = build("a", RE).unwrap();
    assert_eq!(scan("aaa", &re, || false), None);
    assert_eq!(replace_all(&u("aaa"), "aaa", &re, "b", true, || false), Err(Trouble::Stopped));
}

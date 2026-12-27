use super::super::words::{add_next, all, word_at};
use super::*;

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn set(list: &[(u32, u32)]) -> Set {
    Set::new(list.iter().map(|&(a, b)| Cursor::new(a, b)).collect(), 0)
}

fn pairs(s: &Set) -> Vec<(u32, u32)> {
    s.list.iter().map(|c| (c.anchor, c.caret)).collect()
}

/// What the text is after the edit, with `|` at the carets.
fn done(text: &str, at: &[(u32, u32)], edit: Edit) -> String {
    let t = u(text);
    let Some(c) = apply(&t, &set(at), &edit) else { return "unchanged".into() };
    let mut all = [&t[..c.from as usize], &c.text, &t[c.to as usize..]].concat();
    for k in c.after.list.iter().rev() {
        all.insert(k.caret as usize, u16::from(b'|'));
    }
    String::from_utf16(&all).unwrap()
}

struct Plain(Vec<u16>);

impl Lines for Plain {
    fn count(&self) -> u32 {
        self.0.iter().filter(|&&c| c == 13).count() as u32 + 1
    }
    fn of(&self, at: u32) -> u32 {
        self.0[..at as usize].iter().filter(|&&c| c == 13).count() as u32
    }
    fn span(&self, line: u32) -> (u32, u32) {
        let mut all = self.0.split(|&c| c == 13).scan(0, |at, l| { let a = *at; *at += l.len() as u32 + 1; Some((a, a + l.len() as u32)) });
        all.nth(line as usize).unwrap()
    }
}

#[test]
fn cursors_that_meet_become_one() {
    assert_eq!(pairs(&set(&[(5, 5), (1, 3), (2, 4), (5, 5)])), [(1, 4), (5, 5)]);
    assert_eq!(pairs(&set(&[(1, 3), (3, 5)])), [(1, 3), (3, 5)], "touching selections stay two");
    assert_eq!(pairs(&set(&[(1, 3), (3, 3)])), [(1, 3)]);
    assert_eq!(pairs(&set(&[(4, 1), (2, 6)])), [(6, 1)], "the way of the first is kept");
    let s = Set::new(vec![Cursor::new(9, 9), Cursor::new(0, 4), Cursor::new(2, 2)], 2);
    assert_eq!((pairs(&s), s.main), (vec![(0, 4), (9, 9)], 0));
}

#[test]
fn typing_and_deleting_happen_at_every_cursor() {
    assert_eq!(done("ab\rcd", &[(1, 1), (4, 4)], Edit::Type(u("X"))), "aX|b\rcX|d");
    assert_eq!(done("aaa bbb", &[(0, 3), (4, 7)], Edit::Type(u("z"))), "z| z|");
    assert_eq!(done("ab\rcd", &[(0, 0), (3, 3)], Edit::Backspace { word: false }), "|ab|cd", "a line end is one unit");
    assert_eq!(done("ab", &[(0, 0)], Edit::Backspace { word: false }), "unchanged");
    assert_eq!(done("a🙂b🙂", &[(3, 3), (6, 6)], Edit::Backspace { word: false }), "a|b|", "both halves of a pair go");
    assert_eq!(done("🙂x🙂", &[(0, 0), (3, 3)], Edit::Delete { word: false }), "|x|");
    assert_eq!(done("one two", &[(3, 3), (7, 7)], Edit::Backspace { word: true }), "| |");
    assert_eq!(done("abcdef", &[(5, 5), (6, 6)], Edit::Backspace { word: true }), "|", "overlapping words are removed once");
    assert_eq!(done("abc", &[(1, 1), (2, 2)], Edit::Delete { word: false }), "a|");
    assert_eq!(done("xy", &[(0, 0), (2, 2)], Edit::Each(vec![u("1"), u("22")])), "1|xy22|");
}

#[test]
fn carets_move_by_characters_words_and_lines() {
    let t = u("ab 🙂cd\ref\rlonger line");
    let lines = Plain(t.clone());
    let go = |at: &[(u32, u32)], m, word, extend| pairs(&motion(&t, &set(at), &lines, m, word, extend));
    assert_eq!(go(&[(3, 3), (10, 10)], Motion::Right, false, false), [(5, 5), (11, 11)]);
    assert_eq!(go(&[(5, 5)], Motion::Left, false, true), [(5, 3)]);
    assert_eq!(go(&[(0, 3), (8, 10)], Motion::Left, false, false), [(0, 0), (8, 8)], "a selection collapses");
    assert_eq!(go(&[(0, 0), (8, 8)], Motion::Right, true, false), [(3, 3), (10, 10)]);
    assert_eq!(go(&[(2, 2), (9, 9)], Motion::Home, false, false), [(0, 0), (8, 8)]);
    assert_eq!(go(&[(2, 2)], Motion::End, false, true), [(2, 7)]);
    // the column is held over a short line
    let down = motion(&t, &set(&[(6, 6)]), &lines, Motion::Down, false, false);
    assert_eq!(pairs(&down), [(10, 10)]);
    assert_eq!(pairs(&motion(&t, &down, &lines, Motion::Down, false, false)), [(17, 17)]);
    assert_eq!(go(&[(0, 0), (1, 1)], Motion::Up, false, false), [(0, 0), (1, 1)]);
    // never inside a pair
    assert_eq!(go(&[(12, 12)], Motion::Up, false, false), [(9, 9)]);
    assert_eq!(go(&[(15, 15)], Motion::Up, false, false), [(10, 10)]);
}

#[test]
fn carets_are_added_above_and_below() {
    let t = u("abcd\rx\rabcd");
    let lines = Plain(t.clone());
    let down = add_vertical(&t, &set(&[(3, 3)]), &lines, false);
    assert_eq!((pairs(&down), down.main), (vec![(3, 3), (6, 6)], 1));
    let more = add_vertical(&t, &down, &lines, false);
    assert_eq!(pairs(&more), [(3, 3), (6, 6), (10, 10)]);
    let up = add_vertical(&t, &set(&[(10, 10)]), &lines, true);
    assert_eq!((pairs(&up), up.main), (vec![(6, 6), (10, 10)], 0));
}

#[test]
fn the_same_word_is_taken_again_and_again() {
    let t = u("cat concat cat Cat cat");
    assert_eq!(word_at(&t, 0), Some((0, 3)));
    assert_eq!(word_at(&t, 3), Some((0, 3)));
    assert_eq!(word_at(&u("a  b"), 2), None);
    assert_eq!(word_at(&u("uno🙂"), 1), Some((0, 3)), "a picture is no letter");
    assert_eq!(word_at(&u("a𝕏b c"), 0), Some((0, 4)), "a letter beyond the basic plane is one");
    let one = set(&[(0, 3)]);
    let two = add_next(&t, &one, true).unwrap();
    assert_eq!((pairs(&two), two.main), (vec![(0, 3), (11, 14)], 1));
    let three = add_next(&t, &two, true).unwrap();
    assert_eq!(pairs(&three), [(0, 3), (11, 14), (19, 22)]);
    assert_eq!(add_next(&t, &three, true), None, "all have one");
    assert_eq!(pairs(&add_next(&t, &one, false).unwrap()), [(0, 3), (7, 10)]);
    assert_eq!(pairs(&add_next(&t, &set(&[(19, 22)]), true).unwrap()), [(0, 3), (19, 22)], "round the end");
    assert_eq!(all(&t, &one, true).unwrap().list.len(), 3);
    assert_eq!(all(&u("aaaa"), &set(&[(0, 2)]), false).unwrap().list.len(), 2);
    assert_eq!(all(&t, &set(&[(1, 1)]), false), None);
}

#[test]
fn the_clipboard_has_a_line_for_each() {
    let t = u("ab\rcd\ref");
    assert_eq!(String::from_utf16(&copied(&t, &set(&[(0, 2), (3, 7), (8, 8)]))).unwrap(), "ab\r\ncd\r\ne");
    assert!(copied(&t, &set(&[(1, 1)])).is_empty());
    assert!(matches!(pasted(&u("1\r\n2\r\n"), 2), Edit::Each(v) if v == [u("1"), u("2")]));
    assert!(matches!(pasted(&u("1\n2\0junk"), 3), Edit::Type(v) if v == u("1\r2")));
}

use super::blocks::List;
use super::*;
use crate::lines::Side;

/// `|` is the caret, `[..]`-free: `^` the other end of the selection.
fn doc(s: &str) -> Doc {
    let caret = s.find('¦').unwrap();
    let t = s.replacen('¦', "", 1);
    let (t, caret, anchor) = match t.find('^') {
        Some(a) => (t.replacen('^', "", 1), if a < caret { caret - 1 } else { caret }, a),
        None => (t, caret, caret),
    };
    let mut d = Doc::new(&t);
    (d.caret, d.anchor) = (caret, anchor);
    d
}

fn see(d: &Doc) -> String {
    let mut s = d.text().to_string();
    s.insert(d.caret, '¦');
    if d.anchor != d.caret { s.insert(if d.anchor > d.caret { d.anchor + 2 } else { d.anchor }, '^') }
    s
}

/// What `f` makes of a text, and that undo and redo bring back both states.
fn does(from: &str, f: impl FnOnce(&mut Doc)) -> String {
    let mut d = doc(from);
    let old = d.text().to_string();
    f(&mut d);
    let new = see(&d);
    let text = d.text().to_string();
    while d.undo() {}
    assert_eq!(d.text(), old);
    assert!(!d.changed());
    while d.redo() {}
    assert_eq!(d.text(), text);
    new
}

#[test]
fn typing_is_undone_word_by_word() {
    let mut d = Doc::new("");
    "one two".chars().for_each(|c| d.type_text(&c.to_string()));
    d.undo();
    assert_eq!(d.text(), "one ");
    d.undo();
    assert_eq!((d.text(), d.changed()), ("", false));
    d.redo();
    assert!(d.changed());
    d.is_saved(d.rev());
    d.type_text("x");
    d.undo();
    assert!(!d.changed());
    let mut d = doc("a^bc¦d");
    d.type_text("X");
    assert_eq!(see(&d), "aX¦d");
}

#[test]
fn enter_goes_on_with_what_the_line_is() {
    let e = |s: &str| does(s, |d| d.enter(false));
    assert_eq!(e("one¦ two"), "one\n\n¦two");
    assert_eq!(does("one¦ two", |d| d.enter(true)), "one\n¦two");
    assert_eq!(e("- a¦"), "- a\n- ¦");
    assert_eq!(e("* [x] a¦"), "* [x] a\n* [ ] ¦");
    assert_eq!(e("1. a¦\n2. b"), "1. a\n2. ¦\n3. b");
    assert_eq!(e("9) a¦"), "9) a\n10) ¦");
    assert_eq!(does("- a¦", |d| d.enter(true)), "- a\n  ¦");
    assert_eq!(e("- a\n- ¦"), "- a\n¦");
    assert_eq!(e("- a\n  - ¦"), "- a\n- ¦");
    assert_eq!(e("> a¦"), "> a\n>\n> ¦");
    assert_eq!(e("> a\n> ¦"), "> a\n¦");
    assert_eq!(e("# T¦"), "# T\n\n¦");
    assert_eq!(e("¦\n\na"), "\n¦\n\na");
    assert_eq!(e("```rust¦"), "```rust\n¦\n```");
    assert_eq!(e("```\n    a¦\n```"), "```\n    a\n    ¦\n```");
}

#[test]
fn backspace_takes_the_marks_first() {
    let b = |s: &str| does(s, |d| d.backspace(false));
    assert_eq!(b("## ¦T"), "¦T");
    assert_eq!(b("- ¦a"), "¦a");
    assert_eq!(b("- [ ] ¦a"), "¦a");
    assert_eq!(b("> ¦a"), "¦a");
    assert_eq!(b("> - ¦a"), "> ¦a");
    assert_eq!(b("one\n\n¦two"), "one¦two");
    assert_eq!(b("one\n¦"), "one¦");
    assert_eq!(b("a👨‍👩‍👧¦"), "a¦");
    assert_eq!(does("one two¦", |d| d.backspace(true)), "one ¦");
    assert_eq!(b("1. a\n2. ¦b\n3. c"), "1. a\n¦b\n2. c");
    assert_eq!(b("¦a"), "¦a");
    assert_eq!(does("one¦\n\ntwo", |d| d.delete(false)), "one¦two");
    assert_eq!(does("- a¦\n- b", |d| d.delete(false)), "- a¦b");
    assert_eq!(does("a¦", |d| d.delete(false)), "a¦");
}

#[test]
fn bold_and_the_like_come_and_go() {
    assert_eq!(does("a ^bc¦ d", |d| d.toggle("**")), "a **^bc¦** d");
    assert_eq!(does("a **^bc¦** d", |d| d.toggle("**")), "a ^bc¦ d");
    assert_eq!(does("a b¦c d", |d| d.toggle("*")), "a *^bc¦* d");
    assert_eq!(does("a ¦", |d| d.toggle("**")), "a **¦**");
    assert_eq!(does("- ^a\n- b ¦", |d| d.toggle("~~")), "- ~~^a~~\n- ~~b¦~~ ");
    assert_eq!(does("^a **b** *c* [d](e)¦", |d| d.clear_marks()), "^a b c d¦");
    assert_eq!(does("see ^here¦", |d| d.set_link("http://x")), "see [here](http://x)¦");
    assert_eq!(does("[he¦re](http://x)", |d| d.set_link("")), "here¦");
    assert_eq!(does("[he¦re](x)", |d| d.set_link("a b")), "[here](<a b>)¦");
}

#[test]
fn whole_lines_change_their_kind() {
    assert_eq!(does("a¦b", |d| d.heading(2)), "## a¦b");
    assert_eq!(does("## a¦b ##", |d| d.heading(0)), "a¦b");
    assert_eq!(does("a¦b\n===\nc", |d| d.heading(3)), "### a¦b\nc");
    assert_eq!(does("^a\n\nb¦", |d| d.list(List::Number)), "1. ^a\n\n2. b¦");
    assert_eq!(does("- ^a\n- b¦", |d| d.list(List::Bullet)), "^a\nb¦");
    assert_eq!(does("- ^a\n- b¦", |d| d.list(List::Task)), "- [ ] ^a\n- [ ] b¦");
    assert_eq!(does("¦", |d| d.list(List::Bullet)), "- ¦");
    assert_eq!(does("^a\nb¦", |d| d.quote()), "> ^a\n> b¦");
    assert_eq!(does("> ^a\n> b¦", |d| d.quote()), "^a\nb¦");
    assert_eq!(does("- [ ] a\n¦b", |d| d.tick(0)), "- [x] a\n¦b");
    assert_eq!(does("a¦", |d| d.rule()), "a\n\n---\n¦\n");
    assert_eq!(does("^a\nb¦", |d| d.code_block()), "```\n¦a\nb\n```\n");
    assert_eq!(does("```\na¦\n```\nz", |d| d.code_block()), "a¦\nz");
    assert_eq!(does("a\nb¦\nc", |d| d.shift(false)), "b¦\na\nc");
    assert_eq!(does("1. a¦\n2. b", |d| d.shift(true)), "1. b\n2. a¦");
}

#[test]
fn items_go_in_and_out() {
    assert_eq!(does("- a\n- b¦", |d| d.tab(false)), "- a\n  - b¦");
    assert_eq!(does("1. a\n2. b¦\n3. c", |d| d.tab(false)), "1. a\n   2. b¦\n2. c");
    assert_eq!(does("- a\n  - b¦\n    - c", |d| d.tab(true)), "- a\n- b¦\n  - c");
    assert_eq!(does("- b¦", |d| d.tab(true)), "b¦");
    assert_eq!(does("```\na¦\n```", |d| d.tab(false)), "```\na    ¦\n```");
}

const T: &str = "| a   | b   |\n| --- | --- |\n| 1   | 2   |";

#[test]
fn tables_are_walked_and_grown() {
    let mut d = doc("| ¦a   | b   |\n| --- | --- |\n| 1   | 2   |");
    d.tab(false);
    assert_eq!(d.selected(), "b");
    d.tab(false);
    assert_eq!(d.selected(), "1");
    d.tab(false);
    d.tab(false);
    assert_eq!(see(&d), format!("{T}\n| ¦    |     |"));
    d.tab(true);
    assert_eq!(d.selected(), "2");
    d.type_text("|");
    assert_eq!(d.selection().0, d.text().find("\\|").unwrap() + 2);
    assert_eq!(does("| ¦a   | b   |\n| --- | --- |\n| 1   | 2   |", |d| d.edit_table(|t, at| t.add_column(at.1 + 1))), "| a¦   |     | b   |\n| --- | --- | --- |\n| 1   |     | 2   |");
    assert_eq!(does("a|b\n-|-\n1|2¦", |d| d.column_side(Side::Right)), "| a   |   b |\n| --- | --: |\n| 1   |   2¦ |");
    // the bars stay when the cell is empty
    assert_eq!(does("|a|¦b|\n|-|-|", |d| d.backspace(false)), "|a¦|b|\n|-|-|");
    assert_eq!(does("x¦", |d| d.table(2, 1)), "x\n\n| ¦    |     |\n| --- | --- |\n|     |     |\n");
}

#[test]
fn the_caret_never_stands_in_hidden_marks() {
    let mut d = Doc::new("# A\n- b\nc\n---\n|x|y|\n|-|-|\n|1|2|");
    let mut seen = vec![d.caret];
    loop {
        let n = d.beside(true);
        if n == d.caret { break }
        d.put(n, false);
        seen.push(n);
    }
    let mut back = vec![d.caret];
    loop {
        let n = d.beside(false);
        if n == d.caret { break }
        d.put(n, false);
        back.push(n);
    }
    back.reverse();
    assert_eq!(seen, back);
    assert_eq!(seen[..5], [2, 3, 6, 7, 8]);
    d.put(0, false);
    assert_eq!(d.caret, 2);
}

#[test]
fn words() {
    let mut d = Doc::new("one, two  three\n中文");
    let mut at = vec![];
    for _ in 0..6 { let n = d.word_beside(true); d.put(n, false); at.push(n) }
    assert_eq!(at, [3, 5, 10, 15, 16, 19]);
    assert_eq!(d.word_at(6), (5, 8));
    assert_eq!(d.count(), (5, 17));
}

/// Any keys on any text: nothing breaks, and undo leads back to the start.
#[test]
fn a_monkey_at_the_keyboard() {
    let texts = ["", "# a\n\n- b\n  1. c\n> - [ ] d\n\n```\nx\n```\n| a | b |\n|--|:-:|\n| 1 |\n\nT\n===\n<b>\n", "- a\n\n      code\n- 中文 **é** `x`\n***\n---"];
    for (k, t) in texts.iter().enumerate() {
        for run in 0..60u32 {
            let mut seed = run * 7919 + k as u32 + 1;
            let mut r = |n: usize| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 16) as usize % n };
            let mut d = Doc::new(t);
            for _ in 0..80 {
                match r(26) {
                    0 | 1 => d.enter(false),
                    2 => d.enter(true),
                    3 | 4 => d.backspace(false),
                    5 => d.backspace(true),
                    6 => d.delete(r(2) == 0),
                    7 => d.tab(false),
                    8 => d.tab(true),
                    9 => d.toggle(["**", "*", "`", "~~", "=="][r(5)]),
                    10 => d.heading(r(7) as u8),
                    11 => d.list([List::Bullet, List::Number, List::Task][r(3)]),
                    12 => d.quote(),
                    13 => d.code_block(),
                    14 => d.shift(r(2) == 0),
                    15 => d.edit_table(|t, at| if at.1 + 1 < t.sides.len() { t.remove_column(at.1); } else { t.add_column(at.1) }),
                    16 => d.set_link(["", "x"][r(2)]),
                    17 => d.clear_marks(),
                    18 => d.table(1 + r(3), 1),
                    19 | 20 => { let n = r(d.text().len() + 1); let keep = r(2) == 0; d.put(n, keep) }
                    21 => { let n = if r(2) == 0 { d.word_beside(r(2) == 0) } else { d.beside(r(2) == 0) }; d.put(n, false) }
                    22 => d.tick(0),
                    23 => d.rule(),
                    _ => d.type_text(["a", " ", "#", "- ", "|", "é", "`", "1. "][r(8)]),
                }
                assert!(d.text().is_char_boundary(d.caret) && d.text().is_char_boundary(d.anchor));
                assert_eq!(d.lines(), crate::lines::scan(d.text()));
            }
            while d.undo() {}
            assert_eq!(&d.text(), t);
        }
    }
}

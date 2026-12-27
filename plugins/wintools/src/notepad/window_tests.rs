//! The real window, off the screen's sight: colours, numbers, lines, and a file that is only shown.
use super::state::*;
use super::syntax::Kind;
use super::view::{self, View};
use super::{actions::proc, big, look, tabs, tom::Text};
use crate::{gui::*, richedit::*, testing::{alone, pump, shot}};
use std::path::PathBuf;
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use winrust_common::style::{pal, style};

fn start(v: View) -> HWND {
    unsafe { LoadLibraryW(w("Msftedit.dll").as_ptr()) };
    view::set_for_test(v);
    let h = window("wintools-notepad-test", "", 860, 600, proc, MAIN, 0);
    tabs::new_tab();
    crate::theme::attach(h);
    unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    h
}

fn file(name: &str, text: &[u8]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("winrust-notepad-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

fn caret(e: HWND, at: i32) {
    send(e, EM_EXSETSEL, 0, &CHARRANGE { cpMin: at, cpMax: at } as *const _ as isize);
}

#[test]
fn colours_and_numbers_follow_the_text() {
    let _one = alone();
    let h = start(View { wrap: true, numbers: true, colours: true });
    let long = format!("\"b\": \"{}\"", "word ".repeat(80));
    let text = format!("{{\r\n\"a\": 1,\r\n{long},\r\n/* x\r\ny */ \"c\": true\r\n}}\r\n{}", "\"n\": 5,\r\n".repeat(300));
    tabs::open(file("a.json", text.as_bytes()));
    pump(|| true);
    let e = edit();
    let light = style().light();
    let at = |what: &str| text.replace("\r\n", "\r").find(what).unwrap() as u32;
    let colour = |at: u32| Text::of(e).unwrap().colour_at(at);
    assert_eq!([at("\"a\""), at("1,"), at("\"word") + 3, at("y */"), at("true"), 0].map(colour), [Kind::Key.colour(light), Kind::Number.colour(light), Kind::Str.colour(light), Kind::Comment.colour(light), Kind::Word.colour(light), pal().text]);
    assert!(!modified(e) && send(e, EM_CANUNDO, 0, 0) == 0, "colours are no change");
    assert_eq!(look::count(e), 307);
    // the long line is broken by the window and still one line
    caret(e, at("y */") as i32 + 2);
    assert_eq!(look::place_of(e, at("y */") as i32 + 2), (4, 2));
    assert!(send(e, EM_GETLINECOUNT, 0, 0) > 307);
    shot(h, "notepad-json.bmp");

    // typed into a comment that then is one no more
    send(e, EM_EXSETSEL, 0, &CHARRANGE { cpMin: at("/*") as i32, cpMax: at("/*") as i32 + 2 } as *const _ as isize);
    send(e, EM_REPLACESEL, 1, w("9 ").as_ptr() as isize);
    pump(|| true);
    assert_eq!(colour(at("/*")), Kind::Number.colour(light));
    assert_eq!(colour(at("y */")), pal().text);
    assert!(modified(e));
    send(e, EM_UNDO, 0, 0);
    pump(|| true);
    assert_eq!(super::state::edit(), e);
    assert_eq!(crate::gui::text(e).replace("\r\n", "\n").replace('\r', "\n"), text.replace("\r\n", "\n"), "one step back is the whole change");
    assert_eq!(colour(at("y */")), Kind::Comment.colour(light));

    look::go_to(e, 299);
    pump(|| true);
    let mut sel = CHARRANGE { cpMin: 0, cpMax: 0 };
    send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    assert_eq!(look::place_of(e, sel.cpMax), (299, 0));
    assert_eq!(colour(sel.cpMax as u32), Kind::Key.colour(light), "what came into sight has its colours");
    view::toggle(view::WRAP);
    pump(|| true);
    assert_eq!(send(e, EM_GETLINECOUNT, 0, 0), 307);
    shot(h, "notepad-long-lines.bmp");
    view::toggle(view::COLOURS);
    pump(|| true);
    assert_eq!(colour(sel.cpMax as u32), pal().text);
    unsafe { DestroyWindow(h) };
    DOCS.with_borrow_mut(Vec::clear);
}

#[test]
fn a_file_too_large_to_edit_is_shown_from_the_disk() {
    let _one = alone();
    let h = start(View { wrap: true, numbers: true, colours: true });
    let mut text = String::new();
    for i in 1..=200_000 {
        text += &format!("{i}\tstring number {i} {}\r\n", if i == 150_000 { "Иголка" } else { "" });
    }
    assert!(tabs::open_big(file("big.log", text.as_bytes())));
    let e = edit();
    pump(|| big::lines(e) == 200_001);
    assert!(doc().big && !modified(e));
    shot(h, "notepad-big.bmp");
    big::go_to(e, 99_999);
    pump(|| true);
    assert!(big::status(e).unwrap()[0].contains("100000"), "{:?}", big::status(e));
    big::find(e, regex::RegexBuilder::new("иголка").case_insensitive(true).build().unwrap(), Some("иголка"), false);
    pump(|| big::status(e).unwrap()[0].contains("150000"));
    assert_eq!(big::selected_for_test(e), "Иголка");
    shot(h, "notepad-big-found.bmp");
    // from here on round the end to the same place
    big::go_to(e, 5);
    big::find(e, regex::Regex::new("(?i)NUMBER 3 ").unwrap(), None, false);
    pump(|| big::status(e).unwrap()[0].contains(" 3,"));
    big::select_all(e);
    assert_eq!(big::selected_for_test(e), text);
    unsafe { DestroyWindow(h) };
    DOCS.with_borrow_mut(Vec::clear);
}

fn item(h: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(h, id) }
}

/// Presses a button of the find bar.
fn press(h: HWND, id: i32) {
    send(h, WM_COMMAND, id as usize, item(h, id) as isize);
}

fn selection() -> (u32, u32) {
    super::find::selection(edit())
}

fn now() -> String {
    crate::gui::text(edit()).replace("\r\n", "\n").replace('\r', "\n")
}

#[test]
fn the_find_bar_finds_and_replaces_with_regular_expressions() {
    let _one = alone();
    let h = start(View { wrap: true, numbers: true, colours: true });
    let (find, with, note) = (0xE000, 0xE007, 0xE00A);
    let text = "🙂 one=1\ntwo=2\n\nthree=3 (";
    tabs::open(file("find.txt", text.replace('\n', "\r\n").as_bytes()));
    pump(|| true);
    let e = edit();
    caret(e, 0);
    send(h, WM_COMMAND, 13, 0); // Ctrl+H
    press(h, 0xE003); // .*
    set_text(item(h, find), r"(\w+)=(\d)$");
    super::find::count_again(true);
    assert!(crate::gui::text(item(h, note)).ends_with('2'), "{}", crate::gui::text(item(h, note)));
    press(h, 0xE005);
    assert_eq!(selection(), (3, 8), "UTF-16 units: the smiling face takes two");
    assert!(crate::gui::text(item(h, note)).starts_with("1 / 2"));
    set_text(item(h, with), r"$2:${1}\t$0");
    shot(h, "notepad-find.bmp");
    press(h, 0xE008); // Replace
    pump(|| true);
    assert_eq!(now(), "🙂 1:one\tone=1\ntwo=2\n\nthree=3 (");
    send(edit(), EM_UNDO, 0, 0);
    pump(|| true);
    assert_eq!(now(), text);
    set_text(item(h, find), r"(\w)=(\d)");
    press(h, 0xE009); // Replace all
    pump(|| true);
    assert_eq!(now(), "🙂 on1:e\te=1\ntw2:o\to=2\n\nthre3:e\te=3 (");
    assert!(modified(e));
    send(edit(), EM_UNDO, 0, 0);
    pump(|| true);
    assert_eq!(now(), text, "one step takes back all of them");
    // empty matches go on, round the end
    set_text(item(h, find), "^");
    caret(e, 0);
    let mut seen = vec![];
    for _ in 0..5 {
        press(h, 0xE005);
        seen.push(selection().0);
    }
    assert_eq!(seen, [9, 15, 16, 0, 9]);
    press(h, 0xE004);
    assert_eq!(selection(), (0, 0));
    // a half typed pattern is only said
    set_text(item(h, find), "(");
    super::find::count_again(true);
    assert!(crate::gui::text(item(h, note)).contains("unclosed group"), "{}", crate::gui::text(item(h, note)));
    shot(h, "notepad-find-bad.bmp");
    press(h, 0xE003);
    super::find::count_again(true);
    assert!(crate::gui::text(item(h, note)).ends_with('1'));
    // a long text is searched by a thread
    set_text(e, &format!("abc def {}\r\n", "-".repeat(1000)).repeat(600));
    pump(|| true);
    set_text(item(h, find), "def");
    caret(e, 0);
    press(h, 0xE005);
    pump(|| selection() == (4, 7));
    set_text(item(h, with), "x");
    press(h, 0xE009);
    pump(|| crate::gui::text(item(h, note)).ends_with("600"));
    assert!(now().starts_with("abc x -") && !now().contains("def"));
    press(h, 0xE006); // close
    assert!(!super::find::is_open());
    shot(h, "notepad-find-closed.bmp");
    unsafe { DestroyWindow(h) };
    DOCS.with_borrow_mut(Vec::clear);
}

/// Holds keys down for this thread, and lets them go.
fn holding(keys: &[u16], f: impl FnOnce()) {
    let mut all = [0u8; 256];
    for &k in keys {
        all[k as usize] = 0x80;
    }
    unsafe { SetKeyboardState(all.as_ptr()) };
    f();
    unsafe { SetKeyboardState([0u8; 256].as_ptr()) };
}

fn key(k: u16) {
    send(edit(), WM_KEYDOWN, k as usize, 0);
}

/// As the keyboard would: Backspace, Tab and Enter are a key first and then a character.
fn type_in(s: &str) {
    for c in s.encode_utf16() {
        if matches!(c, 8 | 9 | 13) {
            key(c);
        }
        send(edit(), WM_CHAR, c as usize, 0);
    }
}

fn cursors() -> Vec<(u32, u32)> {
    super::multi::pairs_for_test(edit())
}

#[test]
fn several_cursors_work_as_one_step() {
    let _one = alone();
    let h = start(View { wrap: true, numbers: true, colours: true });
    let text = "one = 1;\n🙂 one two\nnone one\nlast";
    tabs::open(file("multi.rs", text.replace('\n', "\r\n").as_bytes()));
    pump(|| true);
    let e = edit();
    let undo = || {
        send(edit(), EM_UNDO, 0, 0);
        pump(|| true);
    };
    caret(e, 1);
    send(h, WM_COMMAND, 25, 0); // the word
    assert_eq!(cursors(), [(0, 3)]);
    send(h, WM_COMMAND, 25, 0);
    send(h, WM_COMMAND, 25, 0);
    assert_eq!(cursors(), [(0, 3), (12, 15), (25, 28)], "whole words only: not 'none'");
    assert!(crate::gui::text(h).contains("multi"));
    pump(|| true);
    shot(h, "notepad-multi-selected.bmp");
    type_in("uno🙂");
    pump(|| true);
    assert_eq!(now(), "uno🙂 = 1;\n🙂 uno🙂 two\nnone uno🙂\nlast");
    assert_eq!(cursors().len(), 3);
    shot(h, "notepad-multi-typed.bmp");
    // Backspace takes the whole pair, at each
    type_in("\u{8}");
    assert_eq!(now(), "uno = 1;\n🙂 uno two\nnone uno\nlast");
    undo();
    assert_eq!(now(), "uno🙂 = 1;\n🙂 uno🙂 two\nnone uno🙂\nlast", "one step for all of them");
    assert_eq!(cursors().len(), 1, "after Undo there is one caret again");

    // Tab, and Ctrl+Z which goes to the control
    send(h, WM_COMMAND, 25, 0);
    caret(e, 0);
    send(h, WM_COMMAND, 28, 0);
    type_in("\t");
    assert!(now().starts_with("\tuno🙂 = 1;\n\t🙂"), "{}", now());
    holding(&[VK_CONTROL], || key(VK_Z));
    pump(|| true);
    assert_eq!(now(), "uno🙂 = 1;\n🙂 uno🙂 two\nnone uno🙂\nlast");
    // carets down, then arrows with Shift, copy and paste a line each
    caret(e, 0);
    send(h, WM_COMMAND, 28, 0);
    send(h, WM_COMMAND, 28, 0);
    assert_eq!(cursors().len(), 3);
    holding(&[VK_SHIFT], || (0..2).for_each(|_| key(VK_RIGHT)));
    pump(|| true);
    shot(h, "notepad-multi-columns.bmp");
    send(edit(), WM_COPY, 0, 0);
    key(VK_END);
    type_in(" ");
    send(edit(), WM_PASTE, 0, 0);
    let lines: Vec<String> = now().split('\n').map(Into::into).collect();
    assert_eq!(lines, ["uno🙂 = 1; un", "🙂 uno🙂 two 🙂 ", "none uno🙂 no", "last"]);
    send(edit(), WM_CUT, 0, 0);
    assert_eq!(now().split('\n').next(), Some("uno🙂 = 1; un"), "nothing selected, nothing cut");
    type_in("\r");
    assert_eq!(now(), "uno🙂 = 1; un\n\n🙂 uno🙂 two 🙂 \n\nnone uno🙂 no\n\nlast");
    undo();
    // all occurrences, delete, Esc
    caret(e, 0);
    send(h, WM_COMMAND, 26, 0);
    assert_eq!(cursors().len(), 3);
    key(VK_DELETE);
    assert!(now().starts_with("🙂 = 1; un\n"), "{}", now());
    key(VK_ESCAPE);
    assert_eq!(cursors().len(), 1);
    type_in("q");
    assert_eq!(now().matches('q').count(), 1, "one caret types once");
    // Alt+click adds a caret and takes it away again
    caret(e, 0);
    let mut p = POINT { x: 0, y: 0 };
    send(e, EM_POSFROMCHAR, &mut p as *mut _ as usize, 14);
    let at = (p.y << 16 | (p.x + 1)) as isize;
    holding(&[VK_MENU], || {
        send(edit(), WM_LBUTTONDOWN, 1, at);
    });
    assert_eq!(cursors().len(), 2);
    holding(&[VK_MENU], || {
        send(edit(), WM_LBUTTONDOWN, 1, at);
    });
    assert_eq!(cursors().len(), 1);
    // a click without Alt goes back to one
    send(h, WM_COMMAND, 27, 0);
    send(h, WM_COMMAND, 28, 0);
    send(edit(), WM_LBUTTONDOWN, 1, at);
    send(edit(), WM_LBUTTONUP, 0, at);
    assert_eq!(cursors().len(), 1);
    unsafe { DestroyWindow(h) };
    DOCS.with_borrow_mut(Vec::clear);
}

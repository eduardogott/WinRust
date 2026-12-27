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
    let (find, with, note) = (301, 308, 311);
    let text = "🙂 one=1\ntwo=2\n\nthree=3 (";
    tabs::open(file("find.txt", text.replace('\n', "\r\n").as_bytes()));
    pump(|| true);
    let e = edit();
    caret(e, 0);
    send(h, WM_COMMAND, 13, 0); // Ctrl+H
    press(h, 304); // .*
    set_text(item(h, find), r"(\w+)=(\d)$");
    super::find::count_again(true);
    assert!(crate::gui::text(item(h, note)).ends_with('2'), "{}", crate::gui::text(item(h, note)));
    press(h, 306);
    assert_eq!(selection(), (3, 8), "UTF-16 units: the smiling face takes two");
    assert!(crate::gui::text(item(h, note)).starts_with("1 / 2"));
    set_text(item(h, with), r"$2:${1}\t$0");
    shot(h, "notepad-find.bmp");
    press(h, 309); // Replace
    pump(|| true);
    assert_eq!(now(), "🙂 1:one\tone=1\ntwo=2\n\nthree=3 (");
    send(edit(), EM_UNDO, 0, 0);
    pump(|| true);
    assert_eq!(now(), text);
    set_text(item(h, find), r"(\w)=(\d)");
    press(h, 310); // Replace all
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
        press(h, 306);
        seen.push(selection().0);
    }
    assert_eq!(seen, [9, 15, 16, 0, 9]);
    press(h, 305);
    assert_eq!(selection(), (0, 0));
    // a half typed pattern is only said
    set_text(item(h, find), "(");
    super::find::count_again(true);
    assert!(crate::gui::text(item(h, note)).contains("unclosed group"), "{}", crate::gui::text(item(h, note)));
    shot(h, "notepad-find-bad.bmp");
    press(h, 304);
    super::find::count_again(true);
    assert!(crate::gui::text(item(h, note)).ends_with('1'));
    // a long text is searched by a thread
    set_text(e, &format!("abc def {}\r\n", "-".repeat(1000)).repeat(600));
    pump(|| true);
    set_text(item(h, find), "def");
    caret(e, 0);
    press(h, 306);
    pump(|| selection() == (4, 7));
    set_text(item(h, with), "x");
    press(h, 310);
    pump(|| crate::gui::text(item(h, note)).ends_with("600"));
    assert!(now().starts_with("abc x -") && !now().contains("def"));
    press(h, 307); // close
    assert!(!super::find::is_open());
    shot(h, "notepad-find-closed.bmp");
    unsafe { DestroyWindow(h) };
    DOCS.with_borrow_mut(Vec::clear);
}

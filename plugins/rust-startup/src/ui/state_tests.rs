use super::*;
use crate::entry::{Target, trust::Sign};
use winrust_common::autostart::Item;

fn e(source: Source, name: &str, command: &str) -> Entry {
    Entry {
        item: Item { name: name.into(), command: command.into(), source, enabled: true },
        title: name.into(), command: command.into(), target: Target::File(command.into()),
        ours: false, inside_windows: false, microsoft_app: false, locked: false, info: Info::default(),
    }
}

fn signed(mut e: Entry, by: &str) -> Entry {
    e.info.sign = Sign::By(by.into());
    e
}

fn names(s: &mut State) -> Vec<String> {
    s.arrange();
    (0..s.count()).map(|i| s.row(i).unwrap().entry.title.clone()).collect()
}

fn state(entries: Vec<Entry>) -> State {
    let mut s = State::new();
    s.take(entries);
    s
}

#[test]
fn the_filter_looks_at_every_word_anywhere() {
    let mut s = state(vec![e(Source::HkcuRun, "Steam", r"c:\games\steam.exe"), signed(e(Source::HklmRun, "Updater", r"c:\u.exe"), "Valve Corp."), e(Source::Task, "Other", "o.exe")]);
    let mut find = |needle: &str| {
        s.needle = needle.into();
        names(&mut s)
    };
    assert_eq!(find("GAMES steam"), ["Steam"]);
    assert_eq!(find("valve"), ["Updater"]);
    // the label of the place counts too, in whatever language the system speaks
    assert_eq!(find(&Source::Task.label().to_uppercase()), ["Other"]);
    assert_eq!(find("steam valve"), [""; 0]);
    assert_eq!(find("  "), ["Other", "Steam", "Updater"]);
}

#[test]
fn microsoft_is_hidden_when_asked_but_not_a_new_one() {
    let mut s = state(vec![signed(e(Source::HkcuRun, "OneDrive", "o.exe"), "Microsoft Corporation"), signed(e(Source::HkcuRun, "ps", r"c:\w\powershell.exe"), "Microsoft Windows"), e(Source::HkcuRun, "A", "a.exe")]);
    assert_eq!(names(&mut s).len(), 3);
    s.hide_microsoft = true;
    assert_eq!(names(&mut s), ["A", "ps"], "powershell runs anything");
    s.mark_fresh(vec![(Source::HkcuRun, "OneDrive".into())]);
    assert_eq!(names(&mut s), ["A", "OneDrive", "ps"]);
}

#[test]
fn a_service_in_the_windows_folder_waits_for_its_signature() {
    let inside = |name: &str, file: &str| Entry { inside_windows: true, ..e(Source::Service, name, file) };
    let mut s = state(vec![inside("Driver helper", r"c:\w\d.exe"), inside("Spooler", r"c:\w\s.exe")]);
    assert_eq!(names(&mut s), [""; 0]);
    s.learn(r"C:\w\D.exe", &Info { sign: Sign::By("Somebody".into()), ..Info::default() }, Some(3));
    s.learn(r"c:\w\s.exe", &Info { sign: Sign::By("Microsoft Windows".into()), ..Info::default() }, None);
    assert_eq!(names(&mut s), ["Driver helper"]);
    assert_eq!(s.row(0).unwrap().image, Some(3));
}

#[test]
fn sorting_turns_round_and_keeps_empty_cells_last() {
    let mut s = state(vec![e(Source::HkcuRun, "b", "x"), signed(e(Source::HkcuRun, "a", "y"), "Zed"), signed(e(Source::HkcuRun, "c", "z"), "Abc")]);
    s.sort_by(Col::Publisher);
    assert_eq!(names(&mut s), ["c", "a", "b"]);
    s.sort_by(Col::Publisher);
    assert_eq!(names(&mut s), ["a", "c", "b"]);
    s.sort_by(Col::Name);
    assert_eq!((s.sort, names(&mut s)), ((Col::Name, false), vec!["a".to_string(), "b".into(), "c".into()]));
}

#[test]
fn a_new_reading_keeps_the_choice_and_what_is_known() {
    let mut s = state(vec![e(Source::HkcuRun, "a", "a.exe"), e(Source::HkcuRun, "b", "b.exe")]);
    s.learn("b.exe", &Info { company: "B".into(), ..Info::default() }, Some(7));
    s.mark_fresh(vec![(Source::HkcuRun, "b".into())]);
    s.arrange();
    s.chosen = Some(s.row(1).unwrap().id.clone());
    let mut off = e(Source::HkcuRun, "b", "b.exe");
    off.item.enabled = false;
    s.take(vec![off, e(Source::HkcuRun, "0", "0.exe")]);
    s.arrange();
    let row = s.chosen().unwrap();
    assert_eq!((row.entry.info.company.as_str(), row.image, row.fresh, row.entry.item.enabled), ("B", Some(7), true, false));
    assert_eq!(s.chosen_at(), Some(1));
    s.take(vec![e(Source::HkcuRun, "b", "other.exe")]);
    assert!(s.chosen().is_some_and(|r| r.entry.command == "other.exe" && !r.fresh && r.image.is_none()), "changed by somebody else meanwhile");
    s.take(vec![]);
    s.arrange();
    assert!(s.chosen().is_none() && s.chosen_at().is_none() && s.first_fresh().is_none());
}

#[test]
fn groups_hold_their_places() {
    let mut s = state(Source::ALL.into_iter().map(|x| e(x, x.id(), "x")).collect());
    let mut total = 0;
    for g in Group::ALL.into_iter().skip(3) {
        s.group = g;
        total += names(&mut s).len();
    }
    assert_eq!(total, Source::ALL.len(), "each place is in one group");
    s.group = Group::New;
    assert!(names(&mut s).is_empty());
}

#[test]
fn typing_finds_the_next_name() {
    let mut s = state(vec![e(Source::HkcuRun, "Alpha", "x"), e(Source::HkcuRun, "Beta", "y"), e(Source::HkcuRun, "Бета", "z")]);
    s.arrange();
    assert_eq!((s.starting_with("b", 0), s.starting_with("a", 1), s.starting_with("бе", 0), s.starting_with("x", 0)), (Some(1), Some(0), Some(2), None));
    assert_eq!(State::new().starting_with("a", 0), None);
}

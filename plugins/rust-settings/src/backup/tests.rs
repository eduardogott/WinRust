use super::{act::{all, boxes}, *};
use winrust_common::backup::{self as bk, Change};

fn look(text: &str) -> Preview {
    let file = bk::parse(format!("WinRust settings 1\n{text}").as_bytes()).unwrap();
    let offers = bk::TOPICS.iter().filter_map(|topic| {
        let changes: Vec<Change> = file.values.iter().filter(|(r, _)| r.topic == topic.id).map(|(row, then)| Change { row, now: None, then: then.clone() }).collect();
        (!changes.is_empty()).then_some(Offer { topic, changes })
    }).collect();
    Preview::new(r"C:\x\My.winrust".into(), file, (offers, vec!["days"]))
}

const FILE: &str = "date = 2026-12-25\nbar.side = top\nisland.speed = 2\nstart-program = C:\\evil.exe /all\nreminders = 2026-12-31 10:00|x\ncalendars = \\\\srv\\a.ics\nnew.one = 1\nbar.size = 77\n";

fn has(rows: &[Row], what: Do) -> bool {
    rows.iter().any(|r| matches!(r, Row::Item(_, _, Cmd::Backup(w)) if *w == what))
}

#[test]
fn only_plain_settings_are_ticked_by_themselves() {
    let mut p = look(FILE);
    assert_eq!(p.ticked.iter().copied().collect::<Vec<_>>(), ["bar", "island"]);
    p.ticked.insert("reminders");
    all(&mut p);
    assert_eq!(p.ticked.iter().copied().collect::<Vec<_>>(), ["reminders"]);
    all(&mut p);
    assert_eq!(p.ticked.iter().copied().collect::<Vec<_>>(), ["bar", "island", "reminders"], "never the ones that name programs");
    assert!(look("privacy.records = usage.days = 1\n").ticked.is_empty(), "it can delete history");
}

#[test]
fn the_preview_shows_what_a_file_would_run_and_what_it_skips() {
    let rows = preview(&look(FILE));
    let sub = |id: &str| rows.iter().find_map(|r| match r { Row::Check { sub, on, what: Do::Tick(t), .. } if *t == id => Some((sub.as_str(), *on)), _ => None }).unwrap();
    assert_eq!(sub("start-program"), (r"C:\evil.exe /all", false));
    assert_eq!(sub("calendars"), (r"\\srv\a.ics", false));
    assert_eq!(sub("bar"), ("side: — → top", true));
    let info: Vec<&str> = rows.iter().filter_map(|r| match r { Row::Info(_, v) if !v.is_empty() => Some(v.as_str()), _ => None }).collect();
    assert_eq!(info, ["new.one", "bar.size", "days"]);
    assert!(has(&rows, Do::Restore) && has(&rows, Do::Cancel));
    let rows = preview(&look(""));
    assert!(!has(&rows, Do::Restore) && has(&rows, Do::Cancel), "nothing to restore");
}

#[test]
fn the_page_without_a_file() {
    let mut s = State { personal: false, preview: None, undo: None, said: None };
    let rows = build(&s);
    assert!(has(&rows, Do::Save) && has(&rows, Do::Open) && !has(&rows, Do::Undo) && !has(&rows, Do::Restore));
    s.said = Some((false, vec!["Файл не открыт".into(), "ещё".into()]));
    assert_eq!(build(&s).len(), rows.len() + 2);
    assert!(rows.iter().filter_map(find::label).any(|l| l == "Сохранить в файл…"), "the search finds it");
}

#[test]
fn a_question_names_every_program() {
    assert!(boxes(&[]).is_empty());
    let added: Vec<String> = (0..300).map(|i| format!("C:\\{i}\\{}", "a".repeat(i * 5))).collect();
    let b = boxes(&added);
    assert!(b.len() > 1 && b.iter().all(|b| b.chars().count() < 3200 && !b.is_empty()));
    assert_eq!(b.concat().lines().count(), 300);
    assert!(added.iter().all(|a| b.iter().any(|b| b.lines().any(|l| l == format!("• {a}")))));
}

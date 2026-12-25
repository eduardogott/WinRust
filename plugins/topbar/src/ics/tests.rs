use super::{expand::{Item, items}, lex::{MAX_EVENTS, parse}, rule::rule, time::{DAY, Zone}, zones::{Clock, windows_name}};
use crate::civil::{Date, date, month_len, serial};

/// A PC in Brazil (UTC-3 all year) that knows Berlin's clock, with its summer time.
struct Pc;

impl Clock for Pc {
    fn utc(&self, zone: &str, wall: i64) -> Option<i64> {
        if zone != "W. Europe Standard Time" { return None; }
        let day = wall.div_euclid(DAY) as i32;
        let (y, ..) = date(day);
        let sunday = |m| { let last = serial((y, m, 31)); last - crate::civil::weekday(last + 1) };
        let summer = wall >= sunday(3) as i64 * DAY + 2 * 3600 && wall < sunday(10) as i64 * DAY + 3 * 3600;
        Some(wall - if summer { 7200 } else { 3600 })
    }
    fn local(&self, utc: i64) -> i64 { utc - 3 * 3600 }
}

fn month(text: &str, y: i32, m: i32) -> Vec<Item> {
    items(&parse(text), &Pc, serial((y, m, 1)), serial((y, m, month_len(y, m))))
}

fn event(body: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:x\r\n{body}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
}

fn days(body: &str, y: i32, m: i32) -> Vec<i32> {
    month(&event(body), y, m).iter().map(|i| i.day.2).collect()
}

fn at(day: Date, h: i32, m: i32, title: &str) -> Item { Item { day, from: Some((h, m)), title: title.into() } }

#[test]
fn a_real_file_with_folds_escapes_and_an_alarm() {
    let text = "\u{feff}BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261224T213000Z\r\nDTEND:20261224T223000Z\r\nSUMMARY;LANGUAGE=\"pt:BR;x\":Ceia\\, em ca\r\n sa\\; 20\\n30 \\\\o/\r\n\tfim\r\nBEGIN:VALARM\r\nTRIGGER:-PT15M\r\nDURATION:P20D\r\nSUMMARY:no\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(month(text, 2026, 12), [at((2026, 12, 24), 18, 30, "Ceia, em casa; 20 30 \\o/fim")]);
    assert_eq!(month(&text.replace("\r\n", "\n"), 2026, 12).len(), 1); // saved with Unix line ends
}

#[test]
fn whole_days_end_before_their_end_and_nights_are_two_days() {
    assert_eq!(days("DTSTART;VALUE=DATE:20261230\r\nDTEND;VALUE=DATE:20270102", 2026, 12), [30, 31]);
    assert_eq!(days("DTSTART;VALUE=DATE:20261230\r\nDTEND;VALUE=DATE:20270102", 2027, 1), [1]);
    assert_eq!(days("DTSTART;VALUE=DATE:20261230", 2026, 12), [30]);
    assert_eq!(days("DTSTART;VALUE=DATE:20261230\r\nDURATION:P2D", 2026, 12), [30, 31]);
    let night = month(&event("DTSTART:20261210T220000\r\nDTEND:20261211T020000"), 2026, 12);
    assert_eq!(night, [at((2026, 12, 10), 22, 0, "x"), Item { day: (2026, 12, 11), from: None, title: "x".into() }]);
    assert_eq!(days("DTSTART:20261210T220000\r\nDURATION:PT2H", 2026, 12), [10]); // until midnight is not the next day
    assert_eq!(days("DTSTART:20261210T220000\r\nDTEND:20261209T220000", 2026, 12), [10]); // ends before it starts
}

#[test]
fn times_come_to_the_local_clock() {
    let clock = |s: &str, m| month(&event(s), 2026, m).iter().map(|i| (i.day.2, i.from.unwrap())).collect::<Vec<_>>();
    assert_eq!(clock("DTSTART:20260701T010000Z", 6), [(30, (22, 0))]); // the evening before
    assert_eq!(clock("DTSTART:20260701T010000Z", 7), []);
    assert_eq!(clock("DTSTART;TZID=Europe/Berlin:20260101T100000", 1), [(1, (6, 0))]);
    assert_eq!(clock("DTSTART;TZID=\"/mozilla.org/20050126_1/Europe/Berlin\":20260701T100000", 7), [(1, (5, 0))]);
    assert_eq!(clock("DTSTART;TZID=W. Europe Standard Time:20260701T100000", 7), [(1, (5, 0))]);
    assert_eq!(clock("DTSTART;TZID=Mars/Olympus:20260701T100000", 7), [(1, (10, 0))]); // nobody knows it: the local clock
    // a weekly call in Berlin moves here when Berlin's clocks change
    assert_eq!(clock("DTSTART;TZID=Europe/Berlin:20260322T100000\r\nRRULE:FREQ=WEEKLY", 3), [(22, (6, 0)), (29, (5, 0))]);
}

#[test]
fn a_zone_the_file_defines_itself() {
    let zone = "BEGIN:VTIMEZONE\r\nTZID:Custom\r\nBEGIN:DAYLIGHT\r\nDTSTART:19810329T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nDTSTART:19961027T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
    let clock = |s: &str, zone_last: bool| {
        let (a, b) = (event(s), zone.to_string());
        month(&if zone_last { a + &b } else { b + &a }, 2026, 7).iter().map(|i| i.from.unwrap()).collect::<Vec<_>>()
    };
    for last in [false, true] {
        assert_eq!(clock("DTSTART;TZID=Custom:20260701T100000", last), [(5, 0)]);
        assert_eq!(clock("DTSTART;TZID=Custom:20260101T100000\r\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1", last), [(5, 0)]);
    }
    let winter = month(&format!("{zone}{}", event("DTSTART;TZID=Custom:20261224T100000")), 2026, 12);
    assert_eq!(winter[0].from, Some((6, 0)));
}

#[test]
fn rules() {
    let r = |rule: &str, y, m| days(&format!("DTSTART:20260105T090000\r\nRRULE:{rule}"), y, m); // a Monday
    assert_eq!(r("FREQ=DAILY;INTERVAL=10", 2026, 1), [5, 15, 25]);
    assert_eq!(r("FREQ=DAILY;INTERVAL=10", 2026, 2), [4, 14, 24]);
    assert_eq!(r("FREQ=DAILY;COUNT=3", 2026, 1), [5, 6, 7]);
    assert_eq!(r("FREQ=DAILY;COUNT=30", 2026, 2), [1, 2, 3]); // counted from the start, not from this month
    assert_eq!(r("FREQ=DAILY;UNTIL=20260107", 2026, 1), [5, 6, 7]);
    assert_eq!(r("FREQ=DAILY;UNTIL=20260107T085959", 2026, 1), [5, 6]);
    assert_eq!(r("FREQ=DAILY;UNTIL=20260107T120000Z", 2026, 1), [5, 6, 7]); // 9:00 here
    assert_eq!(r("FREQ=DAILY;UNTIL=20260107T115959Z", 2026, 1), [5, 6]);
    assert_eq!(r("FREQ=DAILY;BYDAY=SA,SU;BYMONTH=2", 2026, 2), [1, 7, 8, 14, 15, 21, 22, 28]);
    assert_eq!(r("FREQ=WEEKLY;BYDAY=WE,MO", 2026, 1), [5, 7, 12, 14, 19, 21, 26, 28]);
    assert_eq!(r("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,SU;WKST=MO", 2026, 1), [5, 11, 19, 25]);
    assert_eq!(r("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,SU;WKST=SU", 2026, 1), [5, 18, 19]);
    assert_eq!(r("FREQ=MONTHLY;BYDAY=2TU", 2026, 3), [10]);
    assert_eq!(r("FREQ=MONTHLY;BYDAY=-1FR", 2026, 5), [29]);
    assert_eq!(r("FREQ=MONTHLY;BYDAY=5MO", 2026, 4), []); // no fifth Monday
    assert_eq!(r("FREQ=MONTHLY;BYMONTHDAY=-1,15", 2028, 2), [15, 29]);
    assert_eq!(r("FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13", 2026, 11), [13]);
    assert_eq!(r("FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13", 2026, 12), []);
    assert_eq!(r("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", 2026, 5), [29]); // the last working day
    assert_eq!(r("FREQ=YEARLY", 2031, 1), [5]);
    assert_eq!(r("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", 2026, 11), [26]);
    assert_eq!(r("FREQ=YEARLY;BYDAY=20MO", 2026, 5), [18]);
    assert_eq!(r("FREQ=YEARLY;INTERVAL=2;BYMONTHDAY=7", 2027, 3), []);
    assert_eq!(r("FREQ=YEARLY;INTERVAL=2;BYMONTHDAY=7", 2028, 3), [7]);
    assert_eq!(days("DTSTART;VALUE=DATE:20260131\r\nRRULE:FREQ=MONTHLY", 2026, 4), []); // a month without a 31st has none
    assert_eq!(days("DTSTART;VALUE=DATE:20240229\r\nRRULE:FREQ=YEARLY", 2028, 2), [29]);
    assert_eq!(days("DTSTART;VALUE=DATE:20240229\r\nRRULE:FREQ=YEARLY", 2027, 2), []);
}

#[test]
fn a_rule_that_cannot_be_followed_leaves_the_first_day() {
    for bad in ["FREQ=HOURLY", "FREQ=WEEKLY;BYWEEKNO=3", "INTERVAL=2", "FREQ=DAILY;INTERVAL=0", "FREQ=DAILY;INTERVAL=-1", "FREQ=WEEKLY;BYDAY=XX", "FREQ=WEEKLY;BYDAY=é", "FREQ=MONTHLY;BYMONTHDAY=0", "FREQ=DAILY;UNTIL=soon", "FREQ", ""] {
        assert_eq!(rule(bad, Zone::Local), None, "{bad}");
        assert_eq!(days(&format!("DTSTART:20260105T090000\r\nRRULE:{bad}"), 2026, 1), [5], "{bad}");
    }
}

#[test]
fn exceptions_extras_and_moved_times() {
    let weekly = "DTSTART:20260105T090000\r\nRRULE:FREQ=WEEKLY";
    assert_eq!(days(&format!("{weekly}\r\nEXDATE:20260112T090000,20260119T120000Z"), 2026, 1), [5, 26]);
    assert_eq!(days(&format!("{weekly}\r\nEXDATE;VALUE=DATE:20260112"), 2026, 1), [5, 19, 26]);
    assert_eq!(days(&format!("{weekly}\r\nRDATE:20260108T090000,20260112T090000"), 2026, 1), [5, 8, 12, 19, 26]);
    let moved = |body: &str| format!("{}BEGIN:VEVENT\r\nUID:1\r\nSUMMARY:moved\r\nRECURRENCE-ID:20260112T090000\r\n{body}\r\nEND:VEVENT\r\n", event(weekly));
    let shown = |t: &str| month(t, 2026, 1).iter().map(|i| (i.day.2, i.title.clone())).collect::<Vec<_>>();
    let x = |d| (d, "x".to_string());
    assert_eq!(shown(&moved("DTSTART:20260113T150000")), [x(5), (13, "moved".into()), x(19), x(26)]);
    assert_eq!(shown(&moved("DTSTART:20260112T090000\r\nSTATUS:CANCELLED")), [x(5), x(19), x(26)]);
    assert_eq!(shown(&moved("DTSTART:20260301T090000")), [x(5), x(19), x(26)]); // to another month
    assert_eq!(days(&format!("{weekly}\r\nSTATUS:CANCELLED"), 2026, 1), []);
}

#[test]
fn whole_days_come_first_then_by_time() {
    let text = ["DTSTART:20260105T150000\r\nSUMMARY:c", "DTSTART:20260105T090000\r\nSUMMARY:b", "DTSTART;VALUE=DATE:20260105\r\nSUMMARY:a"].map(event).concat();
    assert_eq!(month(&text, 2026, 1).iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
}

#[test]
fn damaged_and_hostile_files_stay_harmless() {
    for junk in ["", ":", "BEGIN:VEVENT", "END:VEVENT\nEND:VEVENT", "BEGIN:VEVENT\nEND:VEVENT", "\0\u{1}\u{ffff}", " folded\n first", "BEGIN:VEVENT\nDTSTART:20260105\nBEGIN:VEVENT\nEND:VEVENT", "DTSTART;TZID=\"a:20260105T090000"] {
        assert_eq!(month(junk, 2026, 1), [], "{junk:?}");
    }
    // a colon in quotes that never close, a line without an end
    assert_eq!(days(&format!("DTSTART:20260105\r\nX:{}", "y".repeat(300_000)), 2026, 1), [5]);
    let long = event(&format!("DTSTART:20260105\r\nSUMMARY:{}", "é\r\n ".repeat(100_000)));
    assert_eq!(month(&long, 2026, 1)[0].title.chars().count(), 200);
}

#[test]
fn work_and_memory_have_an_end() {
    let start = std::time::Instant::now();
    // counts that walk from the year 1601, rules that never match, events without end
    let one = |i: usize, rule: &str| format!("BEGIN:VEVENT\nUID:{i}\nDTSTART:16010101T090000\nDURATION:P99999D\nRRULE:{rule}\nEND:VEVENT\n");
    let text: String = (0..MAX_EVENTS + 50).map(|i| one(i, ["FREQ=DAILY;COUNT=4000000000", "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=31;COUNT=9", "FREQ=YEARLY;INTERVAL=10000", "FREQ=YEARLY;BYDAY=MO,TU,WE,TH,FR,SA,SU;COUNT=999999"][i % 4])).collect();
    let f = parse(&text);
    assert_eq!((f.events.len(), f.cut), (MAX_EVENTS, true));
    assert!(items(&f, &Pc, serial((2026, 1, 1)), serial((2026, 1, 31))).len() <= 2_000);
    assert!(items(&f, &Pc, serial((9999, 12, 1)), serial((9999, 12, 31))).len() <= 2_000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn long_lists_in_rules_cost_their_length() {
    let start = std::time::Instant::now();
    let days: Vec<String> = (1..=53).flat_map(|n| ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].map(|d| format!("{n}{d}"))).collect();
    let numbers = |n: i32| (-n..=n).filter(|i| *i != 0).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let one = format!("DTSTART:16010101T090000\r\nRRULE:FREQ=YEARLY;COUNT=99999999;BYMONTH={};BYMONTHDAY={};BYSETPOS={};BYDAY={}", numbers(12), numbers(31), numbers(199), days.join(","));
    items(&parse(&event(&one).repeat(5_000)), &Pc, serial((9998, 1, 1)), serial((9998, 1, 31)));
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn a_zone_whose_last_rule_has_ended_keeps_that_offset() {
    let zone = "BEGIN:VTIMEZONE\nTZID:Old\nBEGIN:STANDARD\nDTSTART:19700101T000000\nRRULE:FREQ=YEARLY;UNTIL=19900101T000000Z\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\nEND:STANDARD\nEND:VTIMEZONE\n";
    assert_eq!(month(&format!("{zone}{}", event("DTSTART;TZID=Old:20260701T100000")), 2026, 7)[0].from, Some((6, 0)));
}

#[test]
fn the_list_of_files_has_no_empty_lines_or_doubles() {
    assert_eq!(super::list("\u{feff}C:\\a.ics\r\n\r\n  c:\\A.ICS \nD:\\é.ics"), ["C:\\a.ics", "D:\\é.ics"]);
}

#[test]
fn zone_names() {
    assert_eq!(windows_name("America/Sao_Paulo"), "E. South America Standard Time");
    assert_eq!(windows_name("/freeassociation.sourceforge.net/America/Argentina/Buenos_Aires"), "Argentina Standard Time");
    assert_eq!(windows_name("Romance Standard Time"), "Romance Standard Time");
    assert_eq!(windows_name(""), "");
}

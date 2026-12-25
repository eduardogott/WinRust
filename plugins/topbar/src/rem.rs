//! Reminders of the calendar flyout: added for a day with "HH:MM text", kept in `%APPDATA%\topbar-reminders.txt`
//! (one `yyyy-mm-dd hh:mm|text` per line, `|weekly` and the like after the text of one that repeats, see `rem/repeat.rs`).
//! One that fell due is asked about: done, or remind again later.
//! One that fell due hours ago, while the PC was off or asleep, was missed: it stays in the calendar until it is deleted.
//! A repeating one is told once however many times it was missed, and waits for its next time.

mod due;
mod repeat;
pub use due::missed;
use due::*;
pub use repeat::{CHOICES, Repeat};

use std::sync::{LazyLock, Mutex};

type When = (i32, i32, i32, i32, i32); // y, m, d, hh, mm

#[derive(Clone, Debug, PartialEq)]
pub struct Rem {
    pub at: When,
    pub text: String,
    pub repeat: Repeat,
}

impl Rem {
    fn day(&self) -> (i32, i32, i32) { (self.at.0, self.at.1, self.at.2) }

    /// The one of a repeating reminder that comes on `d`.
    fn on(&self, d: (i32, i32, i32)) -> Option<Rem> {
        self.repeat.falls(self.day(), d).then(|| Rem { at: (d.0, d.1, d.2, self.at.3, self.at.4), ..self.clone() })
    }
}

static LIST: LazyLock<Mutex<Vec<Rem>>> = LazyLock::new(|| Mutex::new(load()));
static ASKED: Mutex<Vec<Rem>> = Mutex::new(Vec::new()); // the due ones a dialog is open for; they stay in LIST until it is answered

fn file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("topbar-reminders.txt")
}

fn load() -> Vec<Rem> {
    let mut v: Vec<Rem> = std::fs::read_to_string(file()).unwrap_or_default().trim_start_matches('\u{feff}').lines().filter_map(line).collect(); // Notepad may add a BOM
    v.sort_by_key(|r| r.at);
    v
}

fn line(l: &str) -> Option<Rem> {
    let (when, text) = l.split_once('|')?;
    let (date, time) = when.split_once(' ')?;
    let mut d = date.split('-').map(|x| x.parse::<i32>());
    let mut t = time.split(':').map(|x| x.parse::<i32>());
    let at = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?, t.next()?.ok()?, t.next()?.ok()?);
    let repeat = text.rsplit_once('|').and_then(|(text, r)| Some((text, Repeat::read(r, (at.0, at.1, at.2))?)));
    let (text, repeat) = repeat.unwrap_or((text, Repeat::Never)); // anything else after a '|' was typed into the file by hand
    Some(Rem { at, text: text.to_string(), repeat })
}

fn write_line(r: &Rem) -> String {
    let (at, word) = (r.at, r.repeat.word());
    format!("{:04}-{:02}-{:02} {:02}:{:02}|{}{}{word}\n", at.0, at.1, at.2, at.3, at.4, r.text, if word.is_empty() { "" } else { "|" })
}

fn save(v: &[Rem]) {
    let s: String = v.iter().map(write_line).collect();
    let _ = std::fs::write(file(), s);
}

fn clock(first: &str) -> Option<(i32, i32)> {
    first.split_once(':').and_then(|(h, m)| Some((h.parse::<i32>().ok()?, m.parse::<i32>().ok()?))).filter(|&(h, m)| (0..24).contains(&h) && (0..60).contains(&m))
}

/// Starts like a time that no clock shows, `25:00`: a slip, not a text for nine o'clock.
pub(crate) fn bad_time(input: &str) -> bool {
    let first = input.split_whitespace().next().unwrap_or_default();
    let digits = |s: &str| (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    clock(first).is_none() && first.split_once(':').is_some_and(|(h, m)| digits(h) && digits(m))
}

/// Only replace a prefix the reminder parser would read as a time.
pub(crate) fn without_time(draft: &str) -> &str {
    let s = draft.trim_start();
    let (first, rest) = s.split_once(' ').unwrap_or((s, ""));
    if clock(first).is_some() { rest.trim_start() } else { draft }
}

/// "15:30 call mum" → 15:30 on `day`; without a time: 09:00, or an hour from now when the day is today. None: nothing, or a `bad_time`.
pub fn parse(input: &str, day: (i32, i32, i32), now: (i32, i32, i32, i32, i32)) -> Option<Rem> {
    let s: String = input.chars().map(|c| if c == '|' || c.is_control() { ' ' } else { c }).collect();
    let s = s.trim();
    if s.is_empty() || bad_time(s) {
        return None;
    }
    let (first, rest) = s.split_once(' ').unwrap_or((s, ""));
    let timed = clock(first);
    let ((h, m), text) = match timed {
        Some(hm) => (hm, if rest.trim().is_empty() { "Reminder" } else { rest.trim() }),
        None => {
            let later = (now.3 * 60 + now.4 + 60).min(23 * 60 + 59);
            (if day == (now.0, now.1, now.2) { (later / 60, later % 60) } else { (9, 0) }, s)
        }
    };
    Some(Rem { at: (day.0, day.1, day.2, h, m), text: text.to_string(), repeat: Repeat::Never })
}

pub fn now() -> (i32, i32, i32, i32, i32) {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (t.wYear as i32, t.wMonth as i32, t.wDay as i32, t.wHour as i32, t.wMinute as i32)
}

pub fn add(r: Rem) {
    let mut v = LIST.lock().unwrap();
    v.push(r);
    v.sort_by_key(|r| r.at);
    save(&v);
}

pub fn remove(r: &Rem) {
    let mut v = LIST.lock().unwrap();
    if let Some(i) = stored(&v, r) {
        v.remove(i);
        save(&v);
    }
}

/// The row that `on_day` made `r` of: a repeating one is kept with its next time only.
fn stored(rows: &[Rem], r: &Rem) -> Option<usize> {
    rows.iter().position(|x| x == r).or_else(|| rows.iter().position(|x| x.on(r.day()).as_ref() == Some(r)))
}

/// `r` with another repetition, moved to its first time to come. One that is no longer to come and repeats no more keeps
/// its time.
pub fn repeated(r: &Rem, repeat: Repeat, now: When) -> Rem {
    let repeat = repeat.from(r.at.2);
    Rem { at: if repeat == Repeat::Never { r.at } else { repeat.next(r.at, now) }, text: r.text.clone(), repeat }
}

pub fn set_repeat(r: &Rem, repeat: Repeat) {
    let mut v = LIST.lock().unwrap();
    if let Some(i) = stored(&v, r) {
        v[i] = repeated(r, repeat, now());
        v.sort_by_key(|r| r.at);
        save(&v);
    }
}

fn day_mask(rows: &[Rem], (y, m): (i32, i32)) -> u32 {
    (1..=crate::civil::month_len(y, m)).filter(|&d| rows.iter().any(|r| r.repeat.falls(r.day(), (y, m, d)))).fold(0, |bits, d| bits | (1 << d))
}

pub fn marked_days(month: (i32, i32)) -> u32 {
    day_mask(&LIST.lock().unwrap(), month)
}
/// The reminders of one day, in time order.
pub fn on_day(d: (i32, i32, i32)) -> Vec<Rem> {
    let mut v: Vec<Rem> = LIST.lock().unwrap().iter().filter_map(|r| r.on(d)).collect();
    v.sort_by_key(|r| r.at);
    v
}

/// Shows the due ones in one dialog and waits. Only its Done button ends them: Enter or Space from somebody who was typing,
/// and Esc, put them off for five minutes.
fn ask(due: &[Rem]) -> Option<Snooze> {
    use crate::{Button, on_accent, pal};
    const SHOWN: usize = 5;
    let mut lines: Vec<String> = due.iter().take(SHOWN).map(|r| format!("{:02}:{:02}  {}", r.at.3, r.at.4, r.text)).collect();
    if due.len() > SHOWN {
        lines.push(format!("+{}", due.len() - SHOWN));
    }
    let buttons = [
        Button { id: 101, label: t!("Через 5 мин", "In 5 min", ja: "5分後", pt: "Em 5 min", zh: "5 分钟后", es: "En 5 min", de: "In 5 Min.", fr: "Dans 5 min", tr: "5 dk sonra", tw: "5 分鐘後", ko: "5분 후", uk: "Через 5 хв"), color: None },
        Button { id: 102, label: t!("Через 1 час", "In 1 hour", ja: "1時間後", pt: "Em 1 hora", zh: "1 小时后", es: "En 1 hora", de: "In 1 Std.", fr: "Dans 1 h", tr: "1 saat sonra", tw: "1 小時後", ko: "1시간 후", uk: "Через 1 годину"), color: None },
        Button { id: 103, label: t!("Завтра", "Tomorrow", ja: "明日", pt: "Amanhã", zh: "明天", es: "Mañana", de: "Morgen", fr: "Demain", tr: "Yarın", tw: "明天", ko: "내일", uk: "Завтра"), color: None },
        Button { id: 104, label: t!("Готово", "Done", ja: "完了", pt: "Concluído", zh: "完成", es: "Listo", de: "Erledigt", fr: "Terminé", tr: "Tamam", tw: "完成", ko: "완료", uk: "Готово"), color: Some((pal().accent, on_accent())) },
    ];
    let title = t!("Напоминание", "Reminder", ja: "リマインダー", pt: "Lembrete", zh: "提醒", es: "Recordatorio", de: "Erinnerung", fr: "Rappel", tr: "Anımsatıcı", tw: "提醒", ko: "알림", uk: "Нагадування");
    match unsafe { crate::ask_choice(std::ptr::null_mut(), ("\u{EA8F}", pal().accent), title, &lines.join("\n"), &buttons) } {
        104 => None,
        103 => Some(Snooze::Tomorrow),
        102 => Some(Snooze::Minutes(60)),
        _ => Some(Snooze::Minutes(5)),
    }
}

/// Says by the clock, for a few seconds and without taking the keyboard, which reminders were missed: after the start of the
/// bar and after a long sleep. False: there are some, but nobody would see it now.
fn tell_missed(n: When) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    thread_local! { static TOLD: std::cell::Cell<When> = const { std::cell::Cell::new((0, 0, 0, 0, 0)) }; }
    let mut lines = missed_since(&LIST.lock().unwrap(), TOLD.get(), n);
    if !lines.is_empty() {
        // not while nobody would see it: the bar is starting, a panel is open, the screen is locked or a program fills it
        let mut quns = 0;
        let away = unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut quns) } >= 0 && matches!(quns, 1..=4); // QUNS_NOT_PRESENT..=QUNS_PRESENTATION_MODE
        if away || crate::BAR.load(Relaxed) == 0 || crate::FULLSCREEN.load(Relaxed) || crate::fly::any_open() {
            return false; // asked again the next second
        }
    }
    TOLD.set(n);
    if lines.is_empty() {
        return true;
    }
    let more = lines.len().saturating_sub(5);
    if more > 0 {
        lines.drain(..more); // the latest ones
        lines.push(format!("+{more}"));
    }
    let title = t!("Пропущенные напоминания", "Missed reminders", ja: "見逃したリマインダー", pt: "Lembretes perdidos", zh: "错过的提醒", es: "Recordatorios perdidos", de: "Verpasste Erinnerungen", fr: "Rappels manqués", tr: "Kaçırılan anımsatıcılar", tw: "錯過的提醒", ko: "놓친 알림", uk: "Пропущені нагадування");
    crate::notif::FRESH.lock().unwrap().push(crate::notif::Note { id: 0, aumid: String::new(), app: title.into(), text: lines.join("\n") });
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(crate::BAR.load(Relaxed) as _, crate::TOAST, 0, 0) };
    true
}

/// Called every second: the ones that fell due are asked about, one dialog for all; the missed ones stay. A full-screen
/// program is not interrupted: they wait until it is left, however long that takes, only the island may show them.
pub fn check() {
    thread_local! {
        static TOLD: std::cell::Cell<When> = const { std::cell::Cell::new((0, 0, 0, 0, 0)) };
        static WAITING: std::cell::RefCell<Vec<Rem>> = const { std::cell::RefCell::new(Vec::new()) }; // for the full-screen program to be left
    }
    let n = now();
    let waited = |r: &Rem| WAITING.with_borrow(|w| w.contains(r));
    let busy = |r: &Rem| waited(r) || ASKED.lock().unwrap().contains(r);
    {
        let mut v = LIST.lock().unwrap();
        if catch_up(&mut v, n, busy) {
            v.sort_by_key(|r| r.at);
            save(&v);
        }
    }
    if tell_missed(n) {
        let mut v = LIST.lock().unwrap();
        if go_on(&mut v, n, busy) {
            v.sort_by_key(|r| r.at);
            save(&v);
        }
    }
    let due: Vec<Rem> = {
        let asked = ASKED.lock().unwrap();
        LIST.lock().unwrap().iter().filter(|r| (is_due(r.at, n) || waited(r)) && !asked.contains(r)).cloned().collect()
    };
    if due.is_empty() {
        return;
    }
    let told = TOLD.replace(n);
    for r in due.iter().filter(|r| r.at > told) {
        crate::island::remind(&r.text); // the island shows it too, without taking the keyboard
    }
    if unsafe { crate::tip_suppressed() } {
        WAITING.set(due);
        return;
    }
    WAITING.take();
    ASKED.lock().unwrap().extend(due.iter().cloned());
    let asked = due.clone();
    let started = crate::shared::spawn(move || {
        let by = ask(&due);
        {
            let mut v = LIST.lock().unwrap();
            settle(&mut v, &due, by, now());
            save(&v);
        }
        ASKED.lock().unwrap().retain(|r| !due.contains(r));
    });
    if !started {
        ASKED.lock().unwrap().retain(|r| !asked.contains(r)); // no memory for a thread: tried again the next second
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: (i32, i32, i32, i32, i32) = (2026, 12, 9, 14, 30);

    #[test]
    fn timed_untimed_and_junk() {
        assert_eq!(parse("15:30 call mum", (2026, 12, 10), NOW).unwrap().at, (2026, 12, 10, 15, 30));
        assert_eq!(parse("buy milk", (2026, 12, 10), NOW).unwrap().at, (2026, 12, 10, 9, 0)); // other day: 09:00
        assert_eq!(parse("buy milk", (2026, 12, 9), NOW).unwrap().at, (2026, 12, 9, 15, 30)); // today: in an hour
        assert!(["25:00 x", "9:75", "24:00 x"].iter().all(|s| parse(s, (2026, 12, 10), NOW).is_none() && bad_time(s))); // never quietly another time
        assert_eq!(parse("http://x y", (2026, 12, 10), NOW).unwrap().text, "http://x y"); // not a time: all text
        assert!(parse("   ", (2026, 12, 10), NOW).is_none());
        assert_eq!(parse("9:05 a|b", (2026, 12, 10), NOW).unwrap().text, "a b");
    }

    #[test]
    fn file_line_round_trip() {
        let r = Rem { at: (2026, 1, 2, 3, 4), text: "x y".into(), repeat: Repeat::Never };
        assert_eq!(line("2026-01-02 03:04|x y"), Some(r.clone()));
        assert_eq!(write_line(&r), "2026-01-02 03:04|x y\n"); // as versions without repetition wrote it
        let weekly = Rem { repeat: Repeat::Weekly, ..r.clone() };
        assert_eq!(write_line(&weekly), "2026-01-02 03:04|x y|weekly\n");
        assert_eq!(line(write_line(&weekly).trim_end()), Some(weekly));
        assert_eq!(line("2026-01-02 03:04|x|y"), Some(Rem { text: "x|y".into(), ..r })); // typed by hand: still the text
    }

    #[test]
    fn a_repeating_reminder_goes_on_and_only_this_time_is_put_off() {
        let daily = Rem { at: (2026, 12, 9, 14, 0), text: "pills".into(), repeat: Repeat::Daily };
        let next = Rem { at: (2026, 12, 10, 14, 0), ..daily.clone() };
        let mut rows = vec![daily.clone()];
        settle(&mut rows, std::slice::from_ref(&daily), None, NOW);
        assert_eq!(rows, std::slice::from_ref(&next));
        let mut rows = vec![daily.clone()];
        settle(&mut rows, &[daily], Some(Snooze::Minutes(5)), NOW);
        assert_eq!(rows, [Rem { at: (2026, 12, 9, 14, 35), text: "pills".into(), repeat: Repeat::Never }, next]);
    }

    #[test]
    fn a_week_off_is_told_once() {
        let mut rows = [
            Rem { at: (2026, 12, 2, 9, 0), text: "a".into(), repeat: Repeat::Daily },
            Rem { at: (2026, 12, 2, 14, 0), text: "b".into(), repeat: Repeat::Daily },
            Rem { at: (2026, 12, 2, 9, 0), text: "c".into(), repeat: Repeat::Never },
        ];
        assert!(catch_up(&mut rows, NOW, |_| false));
        assert!(!catch_up(&mut rows, NOW, |_| false));
        assert_eq!(rows.iter().map(|r| (r.at.2, missed(r.at, NOW))).collect::<Vec<_>>(), [(9, true), (9, false), (2, true)]);
        assert_eq!(missed_since(&rows, (0, 0, 0, 0, 0), NOW), ["2026-12-09 09:00  a", "2026-12-02 09:00  c"]); // "b" is due: the dialog asks
        assert!(go_on(&mut rows, NOW, |_| false));
        assert_eq!(rows.iter().map(|r| r.at.2).collect::<Vec<_>>(), [10, 9, 2]);
        assert!(!go_on(&mut rows, NOW, |_| false));
        let mut held = [Rem { at: (2026, 12, 2, 9, 0), text: "a".into(), repeat: Repeat::Daily }];
        assert!(!catch_up(&mut held, NOW, |_| true) && !go_on(&mut held, NOW, |_| true)); // a dialog is open for it
    }

    #[test]
    fn a_later_day_shows_and_finds_the_repeating_reminder() {
        let r = Rem { at: (2026, 12, 9, 9, 0), text: "a".into(), repeat: Repeat::Weekly };
        assert_eq!(r.on((2026, 12, 2)), None); // before it was set
        assert_eq!(r.on((2026, 12, 17)), None);
        let later = r.on((2026, 12, 16)).unwrap();
        assert_eq!(later.at, (2026, 12, 16, 9, 0));
        assert_eq!(stored(std::slice::from_ref(&r), &later), Some(0));
        assert_eq!(stored(std::slice::from_ref(&r), &Rem { text: "b".into(), ..later.clone() }), None);
        assert_eq!(day_mask(std::slice::from_ref(&r), (2026, 12)), 1 << 9 | 1 << 16 | 1 << 23 | 1 << 30);
        assert_eq!(repeated(&r, Repeat::Monthly(0), NOW), Rem { at: (2027, 1, 9, 9, 0), text: "a".into(), repeat: Repeat::Monthly(9) });
        assert_eq!(repeated(&later, Repeat::Never, NOW), Rem { repeat: Repeat::Never, ..later }); // the day it was shown on
    }

    #[test]
    fn snoozing_crosses_midnight_months_and_years() {
        let at = (2026, 12, 9, 14, 0);
        assert_eq!(snoozed(at, Snooze::Minutes(5), NOW), (2026, 12, 9, 14, 35)); // from the answer, not from the reminder
        assert_eq!(snoozed(at, Snooze::Minutes(60), (2026, 12, 31, 23, 30)), (2027, 1, 1, 0, 30));
        assert_eq!(snoozed(at, Snooze::Minutes(5), (2026, 4, 30, 23, 55)), (2026, 5, 1, 0, 0));
        assert_eq!(snoozed(at, Snooze::Tomorrow, NOW), (2026, 12, 10, 14, 0)); // its own time of day
        assert_eq!(snoozed(at, Snooze::Tomorrow, (2028, 2, 28, 18, 0)), (2028, 2, 29, 14, 0));
        assert_eq!(snoozed(at, Snooze::Tomorrow, (2026, 2, 28, 18, 0)), (2026, 3, 1, 14, 0));
    }

    #[test]
    fn an_answer_moves_or_drops_only_the_due_ones() {
        let at = |d, text: &str| Rem { at: (2026, 12, d, 14, 0), text: text.into(), repeat: Repeat::Never };
        let all = [at(9, "a"), at(9, "b"), at(10, "c")];
        let mut rows = all.to_vec();
        settle(&mut rows, &all[..2], None, NOW);
        assert_eq!(rows, [at(10, "c")]);
        let mut rows = all[1..].to_vec(); // "a" was deleted in the calendar while the dialog was open
        settle(&mut rows, &all[..2], Some(Snooze::Minutes(5)), NOW);
        assert_eq!(rows, [Rem { at: (2026, 12, 9, 14, 35), text: "b".into(), repeat: Repeat::Never }, at(10, "c")]);
    }

    #[test]
    fn hours_late_is_missed_and_a_little_late_is_due() {
        assert!(is_due((2026, 12, 9, 14, 30), NOW)); // this very minute
        assert!(is_due((2026, 12, 9, 10, 30), NOW)); // the last minute of the grace period
        assert!(missed((2026, 12, 9, 10, 29), NOW) && !is_due((2026, 12, 9, 10, 29), NOW));
        assert!(!missed((2026, 12, 9, 14, 31), NOW) && !is_due((2026, 12, 9, 14, 31), NOW)); // still to come
        assert!(is_due((2025, 12, 31, 23, 0), (2026, 1, 1, 1, 0))); // over the new year
        assert!(missed((2024, 2, 28, 23, 0), (2024, 3, 1, 1, 0))); // February 29 lies between
        assert!(is_due((2026, 2, 28, 23, 0), (2026, 3, 1, 1, 0)));
    }

    #[test]
    fn missed_reminders_are_told_once() {
        let at = |d, h, text: &str| Rem { at: (2026, 12, d, h, 0), text: text.into(), repeat: Repeat::Never };
        let rows = [at(7, 9, "a"), at(8, 9, "b"), at(9, 14, "due"), at(10, 9, "later")];
        assert_eq!(missed_since(&rows, (0, 0, 0, 0, 0), NOW), ["2026-12-07 09:00  a", "2026-12-08 09:00  b"]); // at the start
        assert_eq!(missed_since(&rows, (2026, 12, 7, 20, 0), NOW), ["2026-12-08 09:00  b"]); // asleep since the 7th
        assert!(missed_since(&rows, NOW, NOW).is_empty());
    }
}

#[test]
fn month_marks_ignore_other_months_and_combine_duplicates() {
    let at = |y, m, d| Rem { at: (y, m, d, 8, 30), text: String::new(), repeat: Repeat::Never };
    let rows = [at(2026, 1, 1), at(2026, 1, 31), at(2026, 1, 1), at(2026, 2, 9), at(2025, 1, 2)];
    assert_eq!(day_mask(&rows, (2026, 1)), 2 | (1 << 31));
    assert_eq!(day_mask(&rows, (2026, 3)), 0);
}

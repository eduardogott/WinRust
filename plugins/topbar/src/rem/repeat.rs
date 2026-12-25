//! When a repeating reminder comes again. By the clock on the wall, never in elapsed seconds: 09:00 stays 09:00 when the
//! clocks change. Pure.

use super::When;
use crate::civil::{Date, date, month_len, serial, valid, weekday};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    Weekdays, // Monday to Friday
    Weekly,
    Monthly(i32), // the day it was set for: the 31st is the 30th in April and the 31st again in May
    Yearly(i32),  // the same for February 29
}

/// What the menus offer; the day of `Monthly` and `Yearly` comes from the reminder (`Repeat::from`).
pub const CHOICES: [Repeat; 6] = [Repeat::Never, Repeat::Daily, Repeat::Weekdays, Repeat::Weekly, Repeat::Monthly(0), Repeat::Yearly(0)];

impl Repeat {
    /// This choice for a reminder of day `day` of a month.
    pub fn from(self, day: i32) -> Repeat {
        match self {
            Repeat::Monthly(_) => Repeat::Monthly(day),
            Repeat::Yearly(_) => Repeat::Yearly(day),
            r => r,
        }
    }

    /// The same choice in the menu, whatever its day.
    pub fn is(self, other: Repeat) -> bool {
        self.from(0) == other.from(0)
    }

    pub(super) fn word(self) -> String {
        match self {
            Repeat::Never => String::new(),
            Repeat::Daily => "daily".into(),
            Repeat::Weekdays => "weekdays".into(),
            Repeat::Weekly => "weekly".into(),
            Repeat::Monthly(d) => format!("monthly {d}"),
            Repeat::Yearly(d) => format!("yearly {d}"),
        }
    }

    /// `word` read back for a reminder of `on`; None: not one of ours, the text goes on. The day may be left out.
    pub(super) fn read(s: &str, on: Date) -> Option<Repeat> {
        let mut w = s.split_whitespace();
        let kind = w.next()?;
        let day = w.next().map(|d| d.parse::<i32>());
        if w.next().is_some() || !valid(on) {
            return None;
        }
        let day = match day {
            None => on.2,
            Some(Ok(d)) if (on.2..=31).contains(&d) => d,
            _ => return None,
        };
        Some(match kind {
            "daily" => Repeat::Daily,
            "weekdays" => Repeat::Weekdays,
            "weekly" => Repeat::Weekly,
            "monthly" => Repeat::Monthly(day),
            "yearly" => Repeat::Yearly(day),
            _ => return None,
        })
    }

    /// Whether a reminder last set for `from` also comes on day `on`, that day itself included.
    pub(super) fn falls(self, from: Date, on: Date) -> bool {
        if on < from {
            return false;
        }
        match self {
            Repeat::Never => on == from,
            Repeat::Daily => true,
            Repeat::Weekdays => weekday(serial(on)) < 5,
            Repeat::Weekly => (serial(on) - serial(from)) % 7 == 0,
            Repeat::Monthly(d) => on.2 == d.min(month_len(on.0, on.1)),
            Repeat::Yearly(d) => on.1 == from.1 && on.2 == d.min(month_len(on.0, on.1)),
        }
    }

    /// The first time after `now`; the one `at` itself if that is still to come and one of its days (a "weekday" reminder
    /// may be set on a Sunday).
    pub(super) fn next(self, at: When, now: When) -> When {
        let from = day(at);
        let start = serial(from.max(day(now)));
        (start..=start + 366).map(|s| when(date(s), at)).find(|&w| w > now && self.falls(from, day(w))).unwrap_or(at)
    }

    /// The last time that is not after `now`, for a reminder that has been due since `at`: what the PC slept through is
    /// told once, not once a day.
    pub(super) fn latest(self, at: When, now: When) -> When {
        let from = day(at);
        let today = serial(day(now));
        (serial(from).max(today - 366)..=today).rev().map(|s| when(date(s), at)).find(|&w| w <= now && self.falls(from, day(w))).unwrap_or(at)
    }
}

fn day(w: When) -> Date { (w.0, w.1, w.2) }

fn when(d: Date, clock: When) -> When { (d.0, d.1, d.2, clock.3, clock.4) }

#[cfg(test)]
mod tests {
    use super::{*, Repeat::*};

    fn run(r: Repeat, at: When, n: usize) -> Vec<Date> {
        let mut v = vec![];
        let mut w = at;
        for _ in 0..n {
            w = r.next(w, w);
            v.push(day(w));
        }
        v
    }

    #[test]
    fn the_31st_and_february_29_come_back_to_their_day() {
        assert_eq!(run(Monthly(31), (2027, 12, 31, 9, 0), 5), [(2028, 1, 31), (2028, 2, 29), (2028, 3, 31), (2028, 4, 30), (2028, 5, 31)]);
        assert_eq!(run(Monthly(30), (2027, 1, 30, 9, 0), 2), [(2027, 2, 28), (2027, 3, 30)]);
        assert_eq!(run(Yearly(29), (2024, 2, 29, 9, 0), 4), [(2025, 2, 28), (2026, 2, 28), (2027, 2, 28), (2028, 2, 29)]);
        assert_eq!(run(Yearly(31), (2026, 12, 31, 9, 0), 2), [(2027, 12, 31), (2028, 12, 31)]);
    }

    #[test]
    fn days_and_weeks_cross_months_and_years() {
        assert_eq!(run(Daily, (2028, 2, 28, 9, 0), 2), [(2028, 2, 29), (2028, 3, 1)]);
        assert_eq!(run(Weekly, (2026, 12, 25, 9, 0), 2), [(2027, 1, 1), (2027, 1, 8)]);
        assert_eq!(run(Weekdays, (2026, 12, 24, 9, 0), 3), [(2026, 12, 25), (2026, 12, 28), (2026, 12, 29)]); // over a weekend
    }

    #[test]
    fn the_time_of_day_never_moves() {
        // the days the clocks change in Europe and the USA, at an hour one of them skips and the other repeats
        for d in [(2026, 3, 28), (2026, 10, 24), (2026, 3, 7), (2026, 10, 31)] {
            let at = (d.0, d.1, d.2, 2, 30);
            let next = Daily.next(at, at);
            assert_eq!((serial(day(next)) - serial(d), next.3, next.4), (1, 2, 30));
        }
    }

    #[test]
    fn a_time_to_come_stays_and_a_weekday_reminder_leaves_the_weekend() {
        let now = (2026, 12, 26, 10, 0); // Saturday
        assert_eq!(Daily.next((2026, 12, 26, 11, 0), now), (2026, 12, 26, 11, 0));
        assert_eq!(Daily.next((2026, 12, 26, 10, 0), now), (2026, 12, 27, 10, 0));
        assert_eq!(Weekdays.next((2026, 12, 26, 11, 0), now), (2026, 12, 28, 11, 0));
        assert_eq!(Weekly.next((2027, 5, 1, 9, 0), now), (2027, 5, 1, 9, 0));
    }

    #[test]
    fn after_a_long_pause_the_last_time_counts_and_the_next_is_ahead() {
        let at = (2026, 1, 31, 9, 0);
        let now = (2026, 12, 9, 14, 30); // Wednesday
        assert_eq!(Daily.latest(at, now), (2026, 12, 9, 9, 0));
        assert_eq!(Daily.latest((2026, 1, 31, 18, 0), now), (2026, 12, 8, 18, 0)); // today's is still to come
        assert_eq!(Monthly(31).latest(at, now), (2026, 11, 30, 9, 0));
        assert_eq!(Monthly(31).next(at, now), (2026, 12, 31, 9, 0));
        assert_eq!(Weekly.latest(at, now), (2026, 12, 5, 9, 0));
        assert_eq!(Weekdays.latest(at, (2026, 12, 13, 8, 0)), (2026, 12, 11, 9, 0));
        assert_eq!(Yearly(31).latest(at, now), at);
        assert_eq!(Yearly(29).latest((1999, 2, 28, 9, 0), now), (2026, 2, 28, 9, 0)); // decades: still one step
        assert_eq!(Yearly(29).next((1999, 2, 28, 9, 0), now), (2027, 2, 28, 9, 0));
    }

    #[test]
    fn words_come_back_and_anything_else_is_text() {
        let on = (2026, 2, 28);
        for r in [Daily, Weekdays, Weekly, Monthly(31), Yearly(29)] {
            assert_eq!(Repeat::read(&r.word(), on), Some(r));
        }
        assert_eq!(Repeat::read("monthly", on), Some(Monthly(28)));
        for s in ["", "often", "Daily", "daily x y", "monthly 40", "monthly 3", "monthly x", "monthly -1"] {
            assert_eq!(Repeat::read(s, on), None, "{s}");
        }
        assert_eq!(Repeat::read("daily", (2026, 13, 40)), None); // no such day: nothing to count from
    }

    #[test]
    fn a_choice_takes_the_reminders_day() {
        assert_eq!(CHOICES.map(|c| c.from(31))[4], Monthly(31));
        assert!(Monthly(31).is(CHOICES[4]) && !Monthly(31).is(CHOICES[5]) && Daily.is(Daily));
    }
}

//! Repeating events: `FREQ=MONTHLY;BYDAY=2TU;UNTIL=20271231` into days. Pure, and bounded: every rule draws its steps from a
//! budget the whole file shares, so a hostile one cannot keep the worker busy.

use super::time::{Stamp, Zone, stamp};
use crate::civil::{date, month_len, serial, weekday};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Freq { Daily, Weekly, Monthly, Yearly }

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rule {
    freq: Freq,
    every: i64,
    pub(super) count: Option<u32>,
    pub(super) until: Option<Stamp>,
    days: Vec<(i32, i32)>, // BYDAY: which one of the month or year (0: each), weekday (0 Monday)
    month_days: Vec<i32>,  // BYMONTHDAY, negative from the end
    months: Vec<i32>,
    places: Vec<i32>, // BYSETPOS
    week_start: i32,
}

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
const MAX_STEPS: u32 = 40_000; // periods of one rule: over a century of days

/// None for what cannot be followed (by the hour, by week number): such an event shows on its first day only.
pub(super) fn rule(s: &str, zone: Zone) -> Option<Rule> {
    let mut freq = None;
    let mut r = Rule { freq: Freq::Daily, every: 1, count: None, until: None, days: vec![], month_days: vec![], months: vec![], places: vec![], week_start: 0 };
    let numbers = |v: &str, max: i32| -> Option<Vec<i32>> {
        v.split(',').take(400).map(|n| n.trim().parse::<i32>().ok().filter(|n| *n != 0 && n.unsigned_abs() <= max as u32)).collect()
    };
    for part in s.trim().split(';').filter(|p| !p.is_empty()) {
        let (name, v) = part.split_once('=')?;
        let v = v.trim();
        match name.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = Some(match v.to_ascii_uppercase().as_str() { "DAILY" => Freq::Daily, "WEEKLY" => Freq::Weekly, "MONTHLY" => Freq::Monthly, "YEARLY" => Freq::Yearly, _ => return None }),
            "INTERVAL" => r.every = v.parse::<u32>().ok().filter(|n| (1..=10_000).contains(n))? as i64,
            "COUNT" => r.count = Some(v.parse().ok()?),
            "UNTIL" => r.until = Some(stamp(v, zone)?),
            "BYDAY" => r.days = v.split(',').take(400).map(|d| {
                let d = d.trim();
                let (n, name) = d.split_at_checked(d.len().checked_sub(2)?)?;
                let n = if n.is_empty() { 0 } else { n.parse::<i32>().ok().filter(|n| *n != 0 && n.unsigned_abs() <= 53)? };
                Some((n, WEEKDAYS.iter().position(|w| w.eq_ignore_ascii_case(name))? as i32))
            }).collect::<Option<_>>()?,
            "BYMONTHDAY" => r.month_days = numbers(v, 31)?,
            "BYMONTH" => r.months = numbers(v, 12)?.into_iter().map(i32::abs).collect(),
            "BYSETPOS" => r.places = numbers(v, 366)?,
            "WKST" => r.week_start = WEEKDAYS.iter().position(|w| w.eq_ignore_ascii_case(v))? as i32,
            name if name.starts_with("BY") => return None, // BYHOUR, BYWEEKNO, BYYEARDAY...
            _ => {}
        }
    }
    r.freq = freq?;
    for list in [&mut r.month_days, &mut r.months, &mut r.places] {
        list.sort_unstable();
        list.dedup();
    }
    r.days.sort_unstable();
    r.days.dedup();
    Some(r)
}

impl Rule {
    /// The days from `a` to `b` the event starts on, if it first starts on day `start`; that day always is the first. Whether
    /// the last ones are past UNTIL is only told by the day: the caller compares the time.
    pub(super) fn days(&self, start: i32, a: i32, b: i32, budget: &mut u32) -> Vec<i32> {
        let end = self.until.map_or(b, |u| b.min(u.day + 1)); // + 1: UNTIL is in UTC, the day in the event's zone
        let mut out = vec![];
        let mut left = self.count.unwrap_or(u32::MAX);
        let mut take = |d: i32| {
            if left == 0 || d > end { return false; }
            left -= 1;
            if d >= a { out.push(d) }
            true
        };
        if !take(start) {
            return out;
        }
        // without a COUNT there is no need to walk through the years before `a`
        let first = if self.count.is_some() { 0 } else { (self.periods(start, a) - 1).max(0) };
        // a period costs what its lists make it try
        let cost = 1 + (self.months.len().max(1) * self.month_days.len().max(1) * self.days.len().max(1) + self.places.len()) as u32 / 8;
        for k in first..first + MAX_STEPS as i64 {
            if *budget == 0 {
                break;
            }
            *budget = budget.saturating_sub(cost);
            let Some((from, days)) = self.period(start, k) else { break };
            if from > end || !days.into_iter().filter(|&d| d > start).all(&mut take) {
                break;
            }
        }
        out
    }

    /// How many whole periods lie between `start` and `a`, about.
    fn periods(&self, start: i32, a: i32) -> i64 {
        let days = (a - start).max(0) as i64;
        let (s, t) = (date(start), date(a.max(start)));
        let months = ((t.0 - s.0) * 12 + t.1 - s.1) as i64;
        match self.freq { Freq::Daily => days / self.every, Freq::Weekly => days / 7 / self.every, Freq::Monthly => months / self.every, Freq::Yearly => months / 12 / self.every }
    }

    /// The first day of period `k` and the days in it, in order. None past the year 9999.
    fn period(&self, start: i32, k: i64) -> Option<(i32, Vec<i32>)> {
        let (y, m, d) = date(start);
        let limit = serial((9999, 12, 31)) as i64;
        let near = |n: i64| (n <= limit).then_some(n as i32);
        let step = k * self.every;
        let month_ok = |day: i32| self.months.is_empty() || self.months.contains(&date(day).1);
        let (from, mut v): (i32, Vec<i32>) = match self.freq {
            Freq::Daily => {
                let day = near(start as i64 + step)?;
                let (y, m, d) = date(day);
                let fits = month_ok(day)
                    && (self.days.is_empty() || self.days.iter().any(|x| x.1 == weekday(day)))
                    && (self.month_days.is_empty() || self.month_days.iter().any(|&n| from_end(n, month_len(y, m)) == d));
                (day, if fits { vec![day] } else { vec![] })
            }
            Freq::Weekly => {
                let monday = start - (weekday(start) - self.week_start).rem_euclid(7);
                let from = near(monday as i64 + step * 7)?;
                let all = if self.days.is_empty() { vec![weekday(start)] } else { self.days.iter().map(|x| x.1).collect() };
                (from, all.into_iter().map(|w| from + (w - self.week_start).rem_euclid(7)).filter(|&d| month_ok(d)).collect())
            }
            Freq::Monthly => {
                let n = y as i64 * 12 + m as i64 - 1 + step;
                let (y, m) = (i32::try_from(n / 12).ok().filter(|&y| y <= 9999)?, (n % 12) as i32 + 1);
                let from = serial((y, m, 1));
                (from, if month_ok(from) { self.in_month(y, m, d) } else { vec![] })
            }
            Freq::Yearly => {
                let y = i32::try_from(y as i64 + step).ok().filter(|&y| y <= 9999)?;
                let from = serial((y, 1, 1));
                let days = if self.months.is_empty() && self.month_days.is_empty() {
                    if self.days.is_empty() { self.in_month(y, m, d) } else { self.of_weekdays(from, serial((y, 12, 31))) }
                } else {
                    let months = if self.months.is_empty() { (1..=12).collect() } else { self.months.clone() };
                    months.into_iter().flat_map(|m| self.in_month(y, m, d)).collect()
                };
                (from, days)
            }
        };
        v.sort_unstable();
        v.dedup();
        if !self.places.is_empty() {
            let n = v.len() as i32;
            let mut at: Vec<i32> = self.places.iter().map(|&p| from_end(p, n) - 1).filter(|i| (0..n).contains(i)).collect();
            at.sort_unstable();
            at.dedup();
            v = at.into_iter().map(|i| v[i as usize]).collect();
        }
        Some((from, v))
    }

    /// The days of one month; `d` is the day of the first start. A month without that day has none (RFC 5545).
    fn in_month(&self, y: i32, m: i32, d: i32) -> Vec<i32> {
        let (first, len) = (serial((y, m, 1)), month_len(y, m));
        if self.month_days.is_empty() {
            return if self.days.is_empty() { if d <= len { vec![first + d - 1] } else { vec![] } } else { self.of_weekdays(first, first + len - 1) };
        }
        self.month_days.iter().map(|&n| from_end(n, len)).filter(|n| (1..=len).contains(n)).map(|n| first + n - 1)
            .filter(|&day| self.days.is_empty() || self.days.iter().any(|x| x.1 == weekday(day))).collect()
    }

    /// BYDAY between two days: every Monday, the 2nd, the last...
    fn of_weekdays(&self, a: i32, b: i32) -> Vec<i32> {
        self.days.iter().flat_map(|&(n, w)| {
            let first = a + (w - weekday(a)).rem_euclid(7);
            let last = b - (weekday(b) - w).rem_euclid(7);
            let one = match n { 0 => None, 1.. => Some(first + 7 * (n - 1)), _ => Some(last + 7 * (n + 1)) };
            let all = if n == 0 { (first..=b).step_by(7).collect() } else { vec![] };
            one.into_iter().filter(move |d| (a..=b).contains(d)).chain(all)
        }).collect()
    }
}

/// `n` counted from the start, or from the end of `len` when negative.
fn from_end(n: i32, len: i32) -> i32 {
    if n < 0 { len + 1 + n } else { n }
}

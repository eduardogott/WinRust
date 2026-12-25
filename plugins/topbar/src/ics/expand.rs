//! The events of a file on the days of a month, by the local clock. Pure.

use super::{lex::{Event, File}, time::{DAY, Stamp}, zones::{Clock, Zones}};
use crate::civil::{Date, date};
use std::collections::{HashMap, HashSet};

/// An event on one day.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) day: Date,
    pub(crate) from: Option<(i32, i32)>, // None: the whole day, or it began on an earlier one
    pub(crate) title: String,
}

const MAX_ITEMS: usize = 2_000; // of one month and file
const MAX_DAYS: i64 = 400;      // an event goes on for
const BUDGET: u32 = 200_000;    // steps of all rules of a file together (rule.rs)

/// The time an EXDATE or a RECURRENCE-ID names: by the local clock, or a whole day of the event's own.
#[derive(PartialEq, Eq, Hash)]
enum Time { Day(i32), At(i64) }

fn time(s: &Stamp, z: &Zones) -> Time {
    if s.secs.is_none() { Time::Day(s.day) } else { Time::At(z.local(s.zone, s.wall())) }
}

/// Everything on the days `a` to `b` (civil::serial), in the order it is shown: whole days first.
pub(super) fn items(f: &File, clock: &dyn Clock, a: i32, b: i32) -> Vec<Item> {
    let mut budget = BUDGET;
    let zones = Zones::new(&f.zones, clock, a, b, &mut budget);
    let mut replaced: HashMap<&str, HashSet<Time>> = HashMap::new();
    for e in &f.events {
        // a conversion asks Windows: only of what can matter in these days
        if let Some(r) = e.replaces.filter(|r| !e.uid.is_empty() && (a - MAX_DAYS as i32 - 4..=b + 3).contains(&r.day)) {
            replaced.entry(&e.uid).or_default().insert(time(&r, &zones));
        }
    }
    let mut out: Vec<(i32, i64, &Event)> = vec![]; // the day, the time on it (-1: all of it)
    for e in f.events.iter().filter(|e| !e.cancelled) {
        let gone = if e.replaces.is_none() { replaced.get(e.uid.as_str()) } else { None };
        one(e, &zones, gone, (a, b), &mut budget, &mut out);
        if out.len() >= MAX_ITEMS {
            out.truncate(MAX_ITEMS);
            break;
        }
    }
    out.sort_by_key(|&(day, at, _)| (day, at)); // stable: the file's order within a minute
    out.into_iter().map(|(day, at, e)| Item { day: date(day), from: (at >= 0).then_some(((at / 3600) as i32, (at / 60 % 60) as i32)), title: e.title.clone() }).collect()
}

fn one<'a>(e: &'a Event, z: &Zones, gone: Option<&HashSet<Time>>, (a, b): (i32, i32), budget: &mut u32, out: &mut Vec<(i32, i64, &'a Event)>) {
    let Some(start) = e.start else { return };
    let whole = start.secs.is_none();
    // most of a file is long gone or far ahead
    let single = e.rule.is_none() && e.extra.is_empty();
    if start.day > b + 1 || single && e.lasts.is_none() && e.end.map_or(start.day, |x| x.day.max(start.day)) < a - 2 {
        return;
    }
    let lasts = lasts(e, start, z);
    // the event's own zone may be a day ahead or behind
    let from = a - (lasts / DAY) as i32 - 2;
    let mut starts: Vec<Stamp> = match (&e.rule, e.replaces) {
        (Some(r), None) => r.days(start.day, from, b + 1, budget).into_iter().map(|day| Stamp { day, ..start }).filter(|s| r.until.is_none_or(|u| before(s, &u, z))).collect(),
        _ => vec![start],
    };
    starts.extend(e.extra.iter().filter(|x| x.secs.is_none() == whole));
    let except: HashSet<Time> = e.except.iter().filter(|x| (from - 2..=b + 3).contains(&x.day)).map(|x| time(x, z)).collect();
    let mut seen = HashSet::new();
    for s in starts {
        if s.day < from || s.day > b + 1 {
            continue;
        }
        let at = time(&s, z);
        // a whole day in EXDATE also takes out a time on it
        if except.contains(&at) || except.contains(&Time::Day(s.day)) || gone.is_some_and(|g| g.contains(&at) || g.contains(&Time::Day(s.day))) || !seen.insert(at) {
            continue;
        }
        let (first, last) = if whole {
            (s.wall(), s.wall() + lasts)
        } else {
            match z.utc(s.zone, s.wall()) {
                Some(u) => (z.to_local(u), z.to_local(u + lasts)),
                None => (s.wall(), s.wall() + lasts),
            }
        };
        let (d0, d1) = (first.div_euclid(DAY), (last - 1).max(first).div_euclid(DAY)); // the end itself is not part of it
        for d in d0.max(a as i64)..=d1.min(b as i64) {
            if out.len() >= MAX_ITEMS {
                return;
            }
            out.push((d as i32, if whole || d > d0 { -1 } else { first.rem_euclid(DAY) }, e));
        }
    }
}

/// Not after UNTIL, which is a day or a time, that one in UTC as a rule.
fn before(s: &Stamp, until: &Stamp, z: &Zones) -> bool {
    match (until.secs, s.secs) {
        (Some(_), Some(_)) => z.local(s.zone, s.wall()) <= z.local(if until.zone == super::time::Zone::Local { s.zone } else { until.zone }, until.wall()),
        _ => s.day <= until.day,
    }
}

/// How long the event goes on, in seconds.
fn lasts(e: &Event, start: Stamp, z: &Zones) -> i64 {
    let whole = start.secs.is_none();
    let length = match (&e.end, e.lasts) {
        (Some(end), _) if whole || end.secs.is_none() => (end.day - start.day) as i64 * DAY,
        (Some(end), _) => match (z.utc(start.zone, start.wall()), z.utc(end.zone, end.wall())) {
            (Some(a), Some(b)) => b - a,
            _ => z.local(end.zone, end.wall()) - z.local(start.zone, start.wall()),
        },
        (None, Some(d)) => d,
        (None, None) => 0,
    };
    length.clamp(if whole { DAY } else { 0 }, MAX_DAYS * DAY)
}

//! Which reminders are due, missed or come again, and what an answer does to them. Pure.

use super::{Rem, Repeat, When};

/// When a due reminder comes back.
#[derive(Clone, Copy)]
pub(super) enum Snooze {
    Minutes(i32),
    Tomorrow, // at its own time of day
}

/// How many minutes late a reminder is still shown as one that is due now.
const GRACE: i32 = 4 * 60;

fn next_day((y, m, d): (i32, i32, i32)) -> (i32, i32, i32) {
    let days = |y: i32, m: i32| crate::lunar::days_from_civil(y, m as u32, 1);
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    if d < days(ny, nm) - days(y, m) { (y, m, d + 1) } else { (ny, nm, 1) }
}

/// When a reminder of `at` comes back if it is put off at `n`. By the clock on the wall: in the hour that daylight saving
/// skips it comes when the clock jumps, in the one it repeats up to an hour late, never at once.
pub(super) fn snoozed(at: When, by: Snooze, n: When) -> When {
    let (minutes, day) = match by {
        Snooze::Minutes(m) => (n.3 * 60 + n.4 + m, (n.0, n.1, n.2)),
        Snooze::Tomorrow => (at.3 * 60 + at.4 + 24 * 60, (n.0, n.1, n.2)),
    };
    let (y, m, d) = if minutes >= 24 * 60 { next_day(day) } else { day };
    (y, m, d, minutes / 60 % 24, minutes % 60)
}

/// The answer for the `due` ones: put off, or done (None) and dropped. A repeating one goes on to its next time either way:
/// what is put off is this one time. One deleted in the calendar meanwhile stays deleted.
pub(super) fn settle(rows: &mut Vec<Rem>, due: &[Rem], by: Option<Snooze>, n: When) {
    for r in due {
        if let Some(i) = rows.iter().position(|x| x == r) {
            let r = rows.remove(i);
            if r.repeat != Repeat::Never {
                rows.push(repeated_on(&r, n));
            }
            rows.extend(by.map(|by| Rem { at: snoozed(r.at, by, n), text: r.text, repeat: Repeat::Never }));
        }
    }
    rows.sort_by_key(|r| r.at);
}

/// A repeating reminder at its first time after `n`.
fn repeated_on(r: &Rem, n: When) -> Rem {
    Rem { at: r.repeat.next(r.at, n), ..r.clone() }
}

/// Repeating ones the PC slept through: only the last of their times counts. False when none moved.
pub(super) fn catch_up(rows: &mut [Rem], n: When, busy: impl Fn(&Rem) -> bool) -> bool {
    let mut moved = false;
    for r in rows.iter_mut().filter(|r| r.repeat != Repeat::Never && r.at <= n) {
        let last = r.repeat.latest(r.at, n);
        if last != r.at && !busy(r) {
            r.at = last;
            moved = true;
        }
    }
    moved
}

/// Repeating ones that were told as missed go on to their next time. False when there are none.
pub(super) fn go_on(rows: &mut [Rem], n: When, busy: impl Fn(&Rem) -> bool) -> bool {
    let mut moved = false;
    for r in rows.iter_mut().filter(|r| r.repeat != Repeat::Never && missed(r.at, n) && !busy(r)) {
        *r = repeated_on(r, n);
        moved = true;
    }
    moved
}

/// Is a reminder for `at` too late at `n` to be shown as due?
pub fn missed(at: When, n: When) -> bool {
    let minutes = |w: When| crate::lunar::days_from_civil(w.0, w.1 as u32, w.2 as u32) * 1440 + w.3 * 60 + w.4;
    at <= n && minutes(n) - minutes(at) > GRACE
}

/// Due at `n` and not too late for it.
pub(super) fn is_due(at: When, n: When) -> bool {
    at <= n && !missed(at, n)
}

/// The missed ones nobody was told about: they fell due after `told`, the last look before `n`.
pub(super) fn missed_since(rows: &[Rem], told: When, n: When) -> Vec<String> {
    rows.iter().filter(|r| r.at > told && missed(r.at, n)).map(|r| format!("{:04}-{:02}-{:02} {:02}:{:02}  {}", r.at.0, r.at.1, r.at.2, r.at.3, r.at.4, r.text)).collect()
}

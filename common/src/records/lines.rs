//! Which lines of a record are old. Pure: the time comes from the caller.
use super::table::Dates;

const DAY: i64 = 86_400;

/// Now in the two clocks the programs write: unix seconds, and the local wall clock counted the same way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Now {
    pub utc: i64,
    pub local: i64,
}

/// Days since 1970-01-01.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub(super) fn wall([y, mo, d, h, mi, s]: [u16; 6]) -> i64 {
    days(y.into(), mo.into(), d.into()) * DAY + i64::from(h) * 3600 + i64::from(mi) * 60 + i64::from(s)
}

/// "2026-12-31 23:59" at the start of a line.
fn local(l: &str) -> Option<i64> {
    let num = |at: std::ops::Range<usize>| l.get(at).filter(|s| s.bytes().all(|b| b.is_ascii_digit()))?.parse::<u16>().ok();
    let b = l.as_bytes();
    if b.len() < 16 || (b[4], b[7], b[10], b[13]) != (b'-', b'-', b' ', b':') {
        return None;
    }
    let (mo, d) = (num(5..7).filter(|m| (1..=12).contains(m))?, num(8..10).filter(|d| (1..=31).contains(d))?);
    Some(wall([num(0..4)?, mo, d, num(11..13)?, num(14..16)?, 0]))
}

/// When the line was written, in the clock `dates` uses. None: it has no date of its own.
fn stamp(dates: Dates, l: &str) -> Option<i64> {
    match dates {
        Dates::First => l.split_once('\t')?.0.trim().parse().ok(),
        Dates::Last => l.rsplit_once('\t')?.1.trim().parse().ok(),
        Dates::Bracket => l.strip_prefix('[')?.split_once(']')?.0.parse().ok(),
        Dates::Local => local(l),
        Dates::Day => {
            // column, [view,] score, day, path: the day is the last number before the path
            let f: Vec<&str> = l.splitn(5, '\t').collect();
            let view = f.get(1).is_some_and(|b| *b == "-" || *b == "d" || b.starts_with('t'));
            let day: i64 = f.get(if view { 3 } else { 2 })?.parse().ok()?;
            Some(day.checked_mul(DAY)? + DAY - 1) // the day's end: a line is never dropped too early
        }
        Dates::Whole | Dates::File => None,
    }
}

/// The text without its lines older than `keep` days; None when all of them stay. A line without a date goes with the one
/// before it (the rest of a longer message).
pub(super) fn trim(text: &str, dates: Dates, keep: u32, now: Now) -> Option<String> {
    let cut = if dates == Dates::Local { now.local } else { now.utc } - i64::from(keep) * DAY;
    let (mut out, mut stays, mut dropped) = (String::with_capacity(text.len()), false, false);
    for l in text.split_inclusive('\n') {
        if let Some(t) = stamp(dates, l.trim_end_matches(['\r', '\n'])) {
            stays = t >= cut;
        }
        if stays { out.push_str(l) } else { dropped = true }
    }
    dropped.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now { utc: 1_800_000_000, local: 1_800_000_000 + 3 * 3600 };

    #[test]
    fn the_calendar_is_right() {
        assert_eq!((days(1970, 1, 1), days(2000, 2, 29), days(2000, 3, 1), days(2026, 12, 31)), (0, 11_016, 11_017, 20_818));
        assert_eq!(wall([2027, 1, 15, 8, 0, 0]), 1_800_000_000);
        assert_eq!(local("2027-01-15 08:00\tx"), Some(1_800_000_000));
        for bad in ["", "2027-13-15 08:00", "2027-01-15", "2027-01-15T08:00", "я027-01-15 08:00", "x"] {
            assert_eq!(local(bad), None, "{bad}");
        }
    }

    #[test]
    fn old_lines_go_and_the_rest_stays_as_it_was() {
        let (old, new) = (NOW.utc - 8 * DAY, NOW.utc - 6 * DAY);
        let t = format!("{new}\tC:\\new\r\n{old}\tC:\\old\r\n");
        assert_eq!(trim(&t, Dates::First, 7, NOW).unwrap(), format!("{new}\tC:\\new\r\n"));
        assert_eq!(trim(&t, Dates::First, 30, NOW), None, "nothing to write");
        assert_eq!(trim(&format!("a\tb\t{old}\nc\t{new}"), Dates::Last, 7, NOW).unwrap(), format!("c\t{new}"));
        assert_eq!(trim(&format!("{old}\tx\n"), Dates::First, 7, NOW).unwrap(), "");
    }

    #[test]
    fn a_longer_message_goes_with_its_first_line() {
        let (old, new) = (NOW.utc - 8 * DAY, NOW.utc - DAY);
        let t = format!("[{old}] a\n  more of a\n[{new}] b\n  more of b\n");
        assert_eq!(trim(&t, Dates::Bracket, 7, NOW).unwrap(), format!("[{new}] b\n  more of b\n"));
        assert_eq!(trim("no date at all\n", Dates::Bracket, 7, NOW).unwrap(), "");
    }

    #[test]
    fn local_times_use_the_local_clock() {
        // now is 11:00 there and 08:00 in London
        let t = "2027-01-14 10:59\told\n2027-01-14 11:00\tnew\n";
        assert_eq!(trim(t, Dates::Local, 1, NOW).unwrap(), "2027-01-14 11:00\tnew\n");
    }

    #[test]
    fn folders_go_by_their_day_in_both_formats() {
        let today = NOW.utc / DAY;
        let t = format!("1 0\tt96\t1.000\t{}\tC:\\a\tb\n-\t2.000\t{}\tC:\\old\n-\t-\t1.000\t{today}\tD:\\x\n", today - 7, today - 9);
        assert_eq!(trim(&t, Dates::Day, 7, NOW).unwrap().lines().count(), 2);
        assert!(!trim(&t, Dates::Day, 7, NOW).unwrap().contains("old"));
        assert_eq!(stamp(Dates::Day, &format!("-\t-\t1\t{}\tx", i64::MAX)), None, "no overflow");
    }
}

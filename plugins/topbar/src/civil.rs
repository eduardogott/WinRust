//! Calendar dates as whole days, without clocks and time zones: for repeating reminders and calendar files.

pub(crate) type Date = (i32, i32, i32); // y, m, d

pub(crate) fn month_len(y: i32, m: i32) -> i32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A day that exists, in the years a calendar can show.
pub(crate) fn valid((y, m, d): Date) -> bool {
    (1601..=9999).contains(&y) && (1..=12).contains(&m) && (1..=month_len(y, m)).contains(&d)
}

/// Days since 1970-01-01 of a valid date.
pub(crate) fn serial((y, m, d): Date) -> i32 {
    crate::lunar::days_from_civil(y, m as u32, d as u32)
}

/// The date `serial` was made from.
pub(crate) fn date(serial: i32) -> Date {
    let z = serial + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i32::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

/// 0 Monday .. 6 Sunday.
pub(crate) fn weekday(serial: i32) -> i32 {
    (serial + 3).rem_euclid(7)
}

#[test]
fn dates_and_days_convert_both_ways() {
    assert_eq!((serial((1970, 1, 1)), date(0), weekday(0)), (0, (1970, 1, 1), 3)); // a Thursday
    assert_eq!(weekday(serial((2026, 12, 25))), 4);
    let mut d = (1899, 12, 31);
    for n in serial(d)..serial((2101, 1, 2)) {
        assert_eq!(date(n), d);
        assert!(valid(d));
        d = if d.2 < month_len(d.0, d.1) { (d.0, d.1, d.2 + 1) } else if d.1 < 12 { (d.0, d.1 + 1, 1) } else { (d.0 + 1, 1, 1) };
    }
    assert!([(2025, 2, 29), (2026, 13, 1), (2026, 0, 1), (2026, 4, 31), (2026, 1, 0), (-5, 1, 1), (99999, 1, 1)].iter().all(|&d| !valid(d)));
}

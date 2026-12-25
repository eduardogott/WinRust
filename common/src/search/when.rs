//! The dates of the search filter `modified:`. Times are seconds since 1970 in UTC, days are counted from 1970-01-01 in the
//! user's calendar; a day begins at midnight of the time zone and of the daylight saving that held on that day.
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    Globalization::GetDateFormatW,
    System::{
        SystemInformation::GetLocalTime,
        Time::{FileTimeToSystemTime, GetTimeZoneInformationForYear, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TIME_ZONE_INFORMATION, TzSpecificLocalTimeToSystemTime},
    },
};

const EPOCH: u64 = 11_644_473_600; // seconds from 1601, where a FILETIME starts, to 1970

/// Seconds since 1970 of a FILETIME; a time before 1970 counts as 0.
pub fn from_filetime(t: u64) -> u64 {
    (t / 10_000_000).saturating_sub(EPOCH)
}

/// What "now" and "today" are. Tests bring their own.
pub struct Clock {
    pub now: u64,
    pub today: i64,
    pub midnight: fn(i64) -> u64,
}

impl Clock {
    pub fn system() -> Clock {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        Clock { now, today: days(t.wYear as i64, t.wMonth as i64, t.wDay as i64), midnight }
    }
}

/// The UTC second at which the local day begins.
fn midnight(day: i64) -> u64 {
    let (y, m, d) = date(day);
    let local = SYSTEMTIME { wYear: y.clamp(1601, 30_827) as u16, wMonth: m as u16, wDay: d as u16, ..unsafe { std::mem::zeroed() } };
    unsafe {
        // the rules of that year: with today's, days before a country gave up summer time would be off by an hour
        let mut zone: TIME_ZONE_INFORMATION = std::mem::zeroed();
        let zone = if GetTimeZoneInformationForYear(local.wYear, std::ptr::null(), &mut zone) != 0 { &zone as *const _ } else { std::ptr::null() };
        let (mut utc, mut ft): (SYSTEMTIME, FILETIME) = std::mem::zeroed();
        if TzSpecificLocalTimeToSystemTime(zone, &local, &mut utc) == 0 || SystemTimeToFileTime(&utc, &mut ft) == 0 {
            return u64::try_from(day * 86_400).unwrap_or(0);
        }
        from_filetime((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64)
    }
}

/// A time as the user's short date; empty when Windows cannot say.
pub fn short_date(secs: u64) -> String {
    let t = secs.saturating_add(EPOCH).saturating_mul(10_000_000);
    unsafe {
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        let mut b = [0u16; 80];
        if FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return String::new();
        }
        let n = GetDateFormatW(0x0400, 1, &local, std::ptr::null(), b.as_mut_ptr(), b.len() as i32); // the user's locale, DATE_SHORTDATE
        String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
    }
}

/// Days from 1970-01-01 to a date of the Gregorian calendar (Howard Hinnant's algorithm).
pub(super) fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The date of a day, the inverse of `days`.
fn date(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let y = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * y + y / 4 - y / 100);
    let mp = (5 * of_year + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + era * 400 + i64::from(m <= 2), m, of_year - (153 * mp + 2) / 5 + 1)
}

fn month_len(y: i64, m: i64) -> i64 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days(ny, nm, 1) - days(y, m, 1)
}

/// `n` months back from a day, on the same day of the month or on the last one it has.
fn months_back(day: i64, n: i64) -> i64 {
    let (y, m, d) = date(day);
    let at = y * 12 + m - 1 - n;
    let (y, m) = (at.div_euclid(12), at.rem_euclid(12) + 1);
    days(y, m, d.min(month_len(y, m)))
}

/// From one second up to, not including, another. `ago`: a length of time counted back from now ("7d"), where "more" means
/// longer ago.
#[derive(Debug, PartialEq)]
pub(super) struct Span {
    pub from: u64,
    pub to: u64,
    pub ago: bool,
}

const TODAY: [&str; 13] = ["today", "hoje", "hoy", "heute", "aujourd'hui", "aujourd’hui", "сегодня", "сьогодні", "dnes", "bugün", "今天", "今日", "오늘"];
const YESTERDAY: [&str; 12] = ["yesterday", "ontem", "ayer", "gestern", "hier", "вчера", "вчора", "včera", "dün", "昨天", "昨日", "어제"];
const WEEK: [&str; 10] = ["week", "semana", "woche", "semaine", "неделя", "тиждень", "týden", "hafta", "週", "周"];
const MONTH: [&str; 11] = ["month", "mês", "mes", "monat", "mois", "месяц", "місяць", "měsíc", "ay", "月", "월"];
const YEAR: [&str; 11] = ["year", "ano", "año", "jahr", "année", "год", "рік", "rok", "yıl", "年", "년"];

/// One period: a word, a length of time (`7d`), a day, a month or a year. A week, a month and a year end today: on a Monday
/// "this week" would be nearly empty.
pub(super) fn span(v: &str, c: &Clock) -> Option<Span> {
    let whole = |from: i64, to: i64| Some(Span { from: (c.midnight)(from), to: (c.midnight)(to), ago: false });
    let tomorrow = c.today + 1;
    if TODAY.contains(&v) {
        return whole(c.today, tomorrow);
    } else if YESTERDAY.contains(&v) {
        return whole(c.today - 1, c.today);
    } else if WEEK.contains(&v) {
        return whole(c.today - 6, tomorrow);
    } else if MONTH.contains(&v) {
        return whole(months_back(c.today, 1), tomorrow);
    } else if YEAR.contains(&v) {
        return whole(months_back(c.today, 12), tomorrow);
    }
    let digits = v.len() - v.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let unit = match &v[digits..] {
        "min" => 60,
        "h" => 3600,
        "d" => 86_400,
        "w" => 7 * 86_400,
        "m" | "mo" => 30 * 86_400,
        "y" => 365 * 86_400,
        _ => 0,
    };
    if unit > 0 {
        let n: u64 = v[..digits].parse().ok()?;
        return Some(Span { from: c.now.saturating_sub(n.saturating_mul(unit)), to: u64::MAX, ago: true });
    }
    let mut parts = v.split('-');
    let mut num = |lens: std::ops::RangeInclusive<usize>| match parts.next() {
        None => Some(None),
        Some(p) => (lens.contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<i64>().ok()),
    };
    let (y, m, d) = (num(4..=4)??, num(1..=2)?, num(1..=2)?);
    if parts.next().is_some() || y < 1970 {
        return None;
    }
    match (m, d) {
        (None, _) => whole(days(y, 1, 1), days(y + 1, 1, 1)),
        (Some(m @ 1..=12), None) => whole(days(y, m, 1), days(y, m, 1) + month_len(y, m)),
        (Some(m @ 1..=12), Some(d)) if d >= 1 && d <= month_len(y, m) => whole(days(y, m, d), days(y, m, d) + 1),
        _ => None,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Friday 2026-12-25, 12:00 in UTC-3.
    pub fn clock() -> Clock {
        Clock { now: 1_798_210_800, today: days(2026, 12, 25), midnight: |d| (d * 86_400 + 3 * 3600) as u64 }
    }

    #[test]
    fn days_and_dates_are_inverse() {
        assert_eq!((days(1970, 1, 1), days(2000, 3, 1), days(2026, 12, 25)), (0, 11_017, 20_812));
        for d in (-200_000..200_000).step_by(37) {
            let (y, m, dd) = date(d);
            assert_eq!(days(y, m, dd), d);
        }
        assert_eq!(date(days(2028, 2, 28) + 1), (2028, 2, 29));
        assert_eq!((date(months_back(days(2027, 3, 31), 1)), date(months_back(days(2026, 1, 15), 12))), ((2027, 2, 28), (2025, 1, 15)));
    }

    #[test]
    fn words_dates_and_lengths_of_time() {
        let c = clock();
        let at = |y, m, d| (c.midnight)(days(y, m, d));
        let s = |v: &str| span(v, &c).map(|s| (s.from, s.to, s.ago));
        assert_eq!(s("today"), Some((at(2026, 12, 25), at(2026, 12, 26), false)));
        assert_eq!((s("hoje"), s("вчера")), (s("today"), s("yesterday")));
        assert_eq!(s("yesterday"), Some((at(2026, 12, 24), at(2026, 12, 25), false)));
        assert_eq!(s("week"), Some((at(2026, 12, 19), at(2026, 12, 26), false)));
        assert_eq!(s("month"), Some((at(2026, 11, 25), at(2026, 12, 26), false)));
        assert_eq!(s("year"), Some((at(2025, 12, 25), at(2026, 12, 26), false)));
        assert_eq!(s("2026-12-01"), Some((at(2026, 12, 1), at(2026, 12, 2), false)));
        assert_eq!(s("2026-12"), Some((at(2026, 12, 1), at(2027, 1, 1), false)));
        assert_eq!(s("2024"), Some((at(2024, 1, 1), at(2025, 1, 1), false)));
        assert_eq!(s("7d"), Some((c.now - 7 * 86_400, u64::MAX, true)));
        assert_eq!(s("99999999999999999999d"), None);
        assert_eq!(s("9999999999999999999y"), Some((0, u64::MAX, true)));
        for bad in ["", "d", "7", "7x", "2026-13", "2026-02-30", "2026-1-2-3", "2026-", "-1", "26-01-01", "1969", "2026-+1", "2026-001", "todayish", "é"] {
            assert_eq!(s(bad), None, "{bad}");
        }
    }

    #[test]
    fn midnight_is_the_local_one() {
        // whatever the zone of this PC is: at most 14 hours off UTC, and a day later is 23 to 25 hours later
        for (y, m) in [(2000, 1), (2017, 7), (2026, 12)] {
            let d = days(y, m, 15);
            let (a, b) = (midnight(d), midnight(d + 1));
            assert!(a.abs_diff((d * 86_400) as u64) <= 14 * 3600);
            assert!((23 * 3600..=25 * 3600).contains(&(b - a)));
        }
        let c = Clock::system();
        assert!((c.midnight)(c.today) <= c.now && c.now < (c.midnight)(c.today + 1));
        assert!(!short_date(c.now).is_empty());
    }
}

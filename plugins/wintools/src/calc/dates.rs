//! Days between dates and dates moved by an amount, in the Gregorian calendar. Pure.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

pub fn month_length(year: i32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && year % 100 != 0 || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    /// Years 1 to 9999.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        ((1..=9999).contains(&year) && (1..=12).contains(&month) && day >= 1 && day <= month_length(year, month)).then_some(Date { year, month, day })
    }

    /// "2026-03-09", or with dots the day first: "9.3.2026".
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.trim();
        let dots = s.contains('.');
        let parts: Vec<&str> = s.split(if dots { '.' } else { '-' }).collect();
        let [a, b, c] = parts[..] else { return None };
        let (y, m, d) = if dots { (c, b, a) } else { (a, b, c) };
        let number = |s: &str| (s.len() <= 4 && s.bytes().all(|c| c.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
        // a short year would be a guess
        (y.len() == 4).then_some(())?;
        Date::new(number(y)? as i32, number(m)?, number(d)?)
    }

    pub fn text(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Days since 1970-01-01.
    pub fn number(self) -> i64 {
        let y = self.year as i64 - (self.month <= 2) as i64;
        let (era, of_era) = (y.div_euclid(400), y.rem_euclid(400));
        let in_year = (153 * ((self.month as i64 + 9) % 12) + 2) / 5 + self.day as i64 - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + in_year - 719_468
    }

    pub fn from_number(n: i64) -> Option<Date> {
        let z = n.checked_add(719_468)?;
        let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
        let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let in_year = of_era - (365 * years + years / 4 - years / 100);
        let shifted = (5 * in_year + 2) / 153;
        let day = in_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
        let year = era.checked_mul(400)? + years + (month <= 2) as i64;
        Date::new(i32::try_from(year).ok()?, month as u32, day as u32)
    }

    /// 0 = Monday.
    pub fn weekday(self) -> u32 {
        (self.number() + 3).rem_euclid(7) as u32
    }

    /// Whole months on, the day held back to the month's last one (31 January + 1 month = 28 February).
    pub fn add_months(self, months: i64) -> Option<Date> {
        let all = (self.year as i64 * 12 + self.month as i64 - 1).checked_add(months)?;
        let (year, month) = (i32::try_from(all.div_euclid(12)).ok()?, all.rem_euclid(12) as u32 + 1);
        Date::new(year, month, self.day.min(month_length(year, month)))
    }

    /// Years and months first, then weeks and days.
    pub fn add(self, years: i64, months: i64, weeks: i64, days: i64) -> Option<Date> {
        let moved = self.add_months(years.checked_mul(12)?.checked_add(months)?)?;
        Date::from_number(moved.number().checked_add(weeks.checked_mul(7)?)?.checked_add(days)?)
    }
}

#[derive(PartialEq, Eq, Debug)]
pub struct Between {
    pub days: i64,
    pub years: i64,
    pub months: i64,
    pub rest: i64,
    /// Monday to Friday after the earlier date, up to and including the later one; holidays are not known.
    pub working: i64,
}

/// The distance, whichever comes first.
pub fn between(a: Date, b: Date) -> Between {
    let (a, b) = (a.min(b), a.max(b));
    let days = b.number() - a.number();
    let mut months = (b.year - a.year) as i64 * 12 + b.month as i64 - a.month as i64;
    if a.add_months(months).is_none_or(|d| d > b) {
        months -= 1;
    }
    let rest = b.number() - a.add_months(months).map_or(b.number(), Date::number);
    let first = a.weekday() as i64;
    let working = days / 7 * 5 + (1..=days % 7).filter(|i| (first + i) % 7 < 5).count() as i64;
    Between { days, years: months / 12, months: months % 12, rest, working }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    #[test]
    fn reading_dates() {
        assert_eq!(d(" 2026-03-09 "), d("9.3.2026"));
        for bad in ["", "2026-02-29", "2026-13-01", "26-01-01", "1.2.26", "2026-1", "a-b-c", "+2026-01-01", "99999-01-01", "0000-01-01"] {
            assert_eq!(Date::parse(bad), None, "{bad}");
        }
        assert_eq!(d("2024-02-29").text(), "2024-02-29");
    }

    #[test]
    fn numbers_and_weekdays() {
        assert_eq!((d("1970-01-01").number(), d("2000-03-01").number()), (0, 11_017));
        assert_eq!(d("2026-12-27").weekday(), 6);
        for n in (d("0001-01-01").number()..d("9999-12-31").number()).step_by(997) {
            assert_eq!(Date::from_number(n).map(Date::number), Some(n));
        }
        assert_eq!(Date::from_number(i64::MAX), None);
    }

    #[test]
    fn distances() {
        let all = |x: Between| (x.days, x.years, x.months, x.rest, x.working);
        assert_eq!(all(between(d("2026-01-31"), d("2026-03-01"))), (29, 0, 1, 1, 20));
        assert_eq!(all(between(d("2027-03-15"), d("2026-01-10"))), (429, 1, 2, 5, 306));
        assert_eq!(all(between(d("2026-05-05"), d("2026-05-05"))), (0, 0, 0, 0, 0));
        // Friday to Monday is one working day
        assert_eq!(between(d("2026-12-25"), d("2026-12-28")).working, 1);
    }

    #[test]
    fn moving() {
        assert_eq!(d("2026-01-31").add(0, 1, 0, 0), Some(d("2026-02-28")));
        assert_eq!(d("2024-02-29").add(1, 0, 0, 0), Some(d("2025-02-28")));
        assert_eq!(d("2026-01-01").add(0, 0, -1, -1), Some(d("2025-12-24")));
        assert_eq!(d("2026-01-01").add(0, 0, 0, i64::MAX), None);
        assert_eq!(d("2026-01-01").add(i64::MAX, 0, 0, 0), None);
        assert_eq!(d("9999-12-31").add(0, 0, 0, 1), None);
    }
}

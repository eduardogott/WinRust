//! Bytes by day and program, as kept in network-usage.tsv. No Windows calls: the text may be damaged or anybody's.
use std::collections::BTreeMap;

/// All traffic of this PC's network cards.
pub const TOTAL: &str = "*";
/// What no program can be named for, and what does not fit in a day's list any more.
pub const OTHER: &str = "?";
/// This month and the 12 before it.
const MONTHS: u32 = 13;
const PER_DAY: usize = 500;
const MAX_LINES: usize = 100_000;

/// (down, up) bytes.
pub type Bytes = (u64, u64);

fn add_to(sum: &mut Bytes, b: Bytes) {
    *sum = (sum.0.saturating_add(b.0), sum.1.saturating_add(b.1));
}

/// Months since year 0, of "2026-12-31".
fn month_number(day: &str) -> Option<u32> {
    let b = day.as_bytes();
    let digits = |r: std::ops::Range<usize>| day.get(r).filter(|s| s.bytes().all(|c| c.is_ascii_digit()))?.parse::<u32>().ok();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, _) = (digits(0..4)?, digits(5..7).filter(|m| (1..=12).contains(m))?, digits(8..10)?);
    Some(y * 12 + m - 1)
}

/// What one program used.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line {
    /// The exe's path, a name without one, TOTAL or OTHER.
    pub program: String,
    pub today: Bytes,
    pub month: Bytes,
    pub last: Bytes,
}

#[derive(Default, PartialEq, Debug)]
pub struct Usage {
    days: BTreeMap<String, BTreeMap<String, Bytes>>,
}

impl Usage {
    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    pub fn add(&mut self, day: &str, program: &str, bytes: Bytes) {
        if bytes == (0, 0) || month_number(day).is_none() || program.is_empty() || program.len() > 1024 || program.chars().any(char::is_control) {
            return;
        }
        let day = self.days.entry(day.to_string()).or_default();
        let key = if day.len() < PER_DAY || day.contains_key(program) || program == TOTAL { program } else { OTHER };
        add_to(day.entry(key.to_string()).or_default(), bytes);
    }

    pub fn merge(&mut self, other: &Usage) {
        for (day, programs) in &other.days {
            for (program, &bytes) in programs {
                self.add(day, program, bytes);
            }
        }
    }

    /// Lines "2026-12-31 00:00<tab>down<tab>up<tab>program"; the hour is there for the program that forgets old lines.
    pub fn parse(text: &str) -> Usage {
        let mut u = Usage::default();
        for line in text.lines().take(MAX_LINES) {
            let mut f = line.splitn(4, '\t');
            let (Some(day), Some(down), Some(up), Some(program)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
            if let (Some(day), Ok(down), Ok(up)) = (day.get(..10), down.parse(), up.parse()) {
                u.add(day, program, (down, up));
            }
        }
        u
    }

    pub fn to_text(&self) -> String {
        self.days.iter().flat_map(|(day, p)| p.iter().map(move |(program, b)| format!("{day} 00:00\t{}\t{}\t{program}\n", b.0, b.1))).collect()
    }

    /// Drops what is older than the months kept.
    pub fn prune(&mut self, today: &str) {
        let Some(now) = month_number(today) else { return };
        self.days.retain(|day, _| month_number(day).is_some_and(|m| m + MONTHS > now));
    }

    /// One line per program that used anything today, this month or last month.
    pub fn summary(&self, today: &str) -> Vec<Line> {
        let Some(now) = month_number(today) else { return Vec::new() };
        let mut lines: BTreeMap<&str, Line> = BTreeMap::new();
        for (day, programs) in &self.days {
            let Some(month) = month_number(day).filter(|&m| m == now || m + 1 == now) else { continue };
            for (program, &bytes) in programs {
                let l = lines.entry(program).or_insert_with(|| Line { program: program.clone(), ..Line::default() });
                add_to(if month == now { &mut l.month } else { &mut l.last }, bytes);
                if day == today {
                    add_to(&mut l.today, bytes);
                }
            }
        }
        lines.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_add_up_to_months_and_old_ones_are_dropped() {
        let mut u = Usage::default();
        for (day, n) in [("2026-12-31", 1), ("2026-12-01", 2), ("2026-11-30", 4), ("2025-12-01", 8), ("2025-11-30", 16)] {
            u.add(day, r"C:\a.exe", (n, n * 10));
        }
        u.prune("2026-12-31");
        assert_eq!(u.to_text().lines().count(), 4, "13 months");
        let l = &u.summary("2026-12-31")[0];
        assert_eq!((l.today, l.month, l.last), ((1, 10), (3, 30), (4, 40)));
        assert_eq!(u.summary("2027-01-01")[0].last, (3, 30), "across the year");
        assert_eq!(Usage::parse(&u.to_text()), u);
    }

    #[test]
    fn odd_text_and_long_days_stay_bounded() {
        let u = Usage::parse("\nx\n2026-12-31 00:00\t-1\t2\ta\n2026-13-01 00:00\t1\t2\ta\n2026-12-31 00:00\t1\t2\t\n2026-12-31\t1\nébébébébé\t1\t2\ta\n");
        assert!(u.is_empty());
        let mut u = Usage::default();
        for i in 0..PER_DAY + 3 {
            u.add("2026-12-31", &format!("p{i}"), (1, 0));
        }
        u.add("2026-12-31", TOTAL, (u64::MAX, 0));
        u.add("2026-12-31", TOTAL, (1, 0));
        let s = u.summary("2026-12-31");
        assert_eq!(s.len(), PER_DAY + 2);
        assert_eq!(s.iter().find(|l| l.program == OTHER).unwrap().today, (3, 0));
        assert_eq!(s.iter().find(|l| l.program == TOTAL).unwrap().today, (u64::MAX, 0));
    }
}

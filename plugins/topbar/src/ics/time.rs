//! Dates, times, durations and UTC offsets as calendar files write them. Pure.

use crate::civil::{serial, valid};

pub(super) const DAY: i64 = 86_400;

/// Whose clock a time is read on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zone {
    Local, // the PC's own
    Utc,
    Named(u16), // of the file's list
}

/// A day, or a time of a day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stamp {
    pub(super) day: i32,          // civil::serial
    pub(super) secs: Option<i32>, // since midnight; None: the whole day
    pub(super) zone: Zone,
}

impl Stamp {
    /// Seconds since 1970 as the clock of `zone` counts them.
    pub(super) fn wall(&self) -> i64 {
        self.day as i64 * DAY + self.secs.unwrap_or(0) as i64
    }
}

fn digits(s: &str) -> Option<i32> {
    (!s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
}

/// `20261224`, `20261224T183000` or `20261224T183000Z`.
pub(super) fn stamp(s: &str, zone: Zone) -> Option<Stamp> {
    let s = s.trim();
    let (date, time) = match s.split_once(['T', 't']) {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };
    if date.len() != 8 || !date.is_ascii() {
        return None;
    }
    let d = (digits(&date[..4])?, digits(&date[4..6])?, digits(&date[6..])?);
    if !valid(d) {
        return None;
    }
    let Some(time) = time else { return Some(Stamp { day: serial(d), secs: None, zone: Zone::Local }) };
    let (time, zone) = match time.strip_suffix(['Z', 'z']) {
        Some(t) => (t, Zone::Utc),
        None => (time, zone),
    };
    if !matches!(time.len(), 4 | 6) || !time.is_ascii() {
        return None;
    }
    let (h, m, sec) = (digits(&time[..2])?, digits(&time[2..4])?, if time.len() == 6 { digits(&time[4..])? } else { 0 });
    (h < 24 && m < 60 && sec <= 60).then(|| Stamp { day: serial(d), secs: Some(h * 3600 + m * 60 + sec.min(59)), zone })
}

/// `PT1H30M`, `P2D`, `P1W`, `-PT15M` in seconds.
pub(super) fn duration(s: &str) -> Option<i64> {
    let s = s.trim();
    let (sign, s) = match s.strip_prefix('-') {
        Some(s) => (-1, s),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let mut rest = s.strip_prefix(['P', 'p'])?;
    let (mut total, mut time, mut any) = (0i64, false, false);
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix(['T', 't']) {
            (time, rest) = (true, r);
            continue;
        }
        let n = rest.find(|c: char| !c.is_ascii_digit())?;
        let value = digits(&rest[..n])? as i64;
        let unit = match (rest.as_bytes()[n].to_ascii_uppercase(), time) {
            (b'W', false) => 7 * DAY,
            (b'D', false) => DAY,
            (b'H', true) => 3600,
            (b'M', true) => 60,
            (b'S', true) => 1,
            _ => return None,
        };
        total += value * unit;
        any = true;
        rest = &rest[n + 1..];
    }
    any.then_some(sign * total)
}

/// `+0200`, `-0330`, `+013730` in seconds.
pub(super) fn offset(s: &str) -> Option<i32> {
    let s = s.trim();
    let sign = match s.as_bytes().first()? { b'-' => -1, b'+' => 1, _ => return None };
    let s = &s[1..];
    if !matches!(s.len(), 4 | 6) || !s.is_ascii() {
        return None;
    }
    let (h, m, sec) = (digits(&s[..2])?, digits(&s[2..4])?, if s.len() == 6 { digits(&s[4..])? } else { 0 });
    (h <= 24 && m < 60 && sec < 60).then_some(sign * (h * 3600 + m * 60 + sec))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps() {
        let day = serial((2026, 12, 24));
        assert_eq!(stamp("20261224", Zone::Named(3)), Some(Stamp { day, secs: None, zone: Zone::Local }));
        assert_eq!(stamp(" 20261224T183000\r", Zone::Named(3)), Some(Stamp { day, secs: Some(66_600), zone: Zone::Named(3) }));
        assert_eq!(stamp("20261224T183000Z", Zone::Named(3)), Some(Stamp { day, secs: Some(66_600), zone: Zone::Utc }));
        assert_eq!(stamp("20161231T235960Z", Zone::Local).unwrap().secs, Some(86_399)); // a leap second
        for bad in ["", "T", "2026122", "20261324", "20260229", "20261224T", "20261224T25", "20261224T240000", "20261224T1830000", "2026-12-24", "２０２６", "20261224Täää", "+0261224", "00000101"] {
            assert_eq!(stamp(bad, Zone::Local), None, "{bad}");
        }
    }

    #[test]
    fn durations_and_offsets() {
        assert_eq!(["PT1H30M", "P2D", "P1W", "-PT15M", "+P1DT1S", "PT0S"].map(duration), [Some(5400), Some(2 * DAY), Some(7 * DAY), Some(-900), Some(DAY + 1), Some(0)]);
        for bad in ["", "P", "PT", "1H", "P1H", "PT1D", "P1", "PT99999999999H", "P-1D"] {
            assert_eq!(duration(bad), None, "{bad}");
        }
        assert_eq!(["+0200", "-0330", "+013730", "0200", "+2", "+9900", "", "-é00"].map(offset), [Some(7200), Some(-12_600), Some(5850), None, None, None, None, None]);
    }
}

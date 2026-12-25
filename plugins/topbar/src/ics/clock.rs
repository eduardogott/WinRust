//! Windows' time zones for calendar files.

use super::{time::DAY, zones::Clock};
use crate::civil::{date, serial, valid};
use std::{cell::RefCell, collections::HashMap};
use windows_sys::Win32::{
    Foundation::SYSTEMTIME,
    System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation, GetTimeZoneInformationForYear, SystemTimeToTzSpecificLocalTime, TIME_ZONE_INFORMATION,
        TzSpecificLocalTimeToSystemTime,
    },
};

pub(super) struct System {
    zones: HashMap<String, DYNAMIC_TIME_ZONE_INFORMATION>,
    years: RefCell<HashMap<(String, u16), TIME_ZONE_INFORMATION>>, // the rules a zone ("": the PC's own) has in a year
}

impl System {
    pub(super) fn new() -> System {
        let mut all = HashMap::new();
        for i in 0..1000 {
            let mut z: DYNAMIC_TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
                break; // no more
            }
            let n = z.TimeZoneKeyName.iter().position(|&c| c == 0).unwrap_or(z.TimeZoneKeyName.len());
            all.insert(String::from_utf16_lossy(&z.TimeZoneKeyName[..n]).to_lowercase(), z);
        }
        System { zones: all, years: RefCell::default() }
    }

    /// The rules of that year: countries change them, an old event keeps its hour.
    fn rules(&self, zone: &str, year: u16) -> Option<TIME_ZONE_INFORMATION> {
        let key = (zone.to_lowercase(), year);
        if let Some(z) = self.years.borrow().get(&key) {
            return Some(*z);
        }
        let zone = if zone.is_empty() { std::ptr::null() } else { self.zones.get(&key.0)? };
        let mut z = unsafe { std::mem::zeroed() };
        if unsafe { GetTimeZoneInformationForYear(year, zone, &mut z) } == 0 {
            return None;
        }
        self.years.borrow_mut().insert(key, z);
        Some(z)
    }
}

fn system_time(secs: i64) -> Option<SYSTEMTIME> {
    let d = date(i32::try_from(secs.div_euclid(DAY)).ok()?);
    let s = secs.rem_euclid(DAY);
    valid(d).then_some(SYSTEMTIME { wYear: d.0 as u16, wMonth: d.1 as u16, wDay: d.2 as u16, wHour: (s / 3600) as u16, wMinute: (s / 60 % 60) as u16, wSecond: (s % 60) as u16, wDayOfWeek: 0, wMilliseconds: 0 })
}

fn secs(t: &SYSTEMTIME) -> i64 {
    serial((t.wYear as i32, t.wMonth as i32, t.wDay as i32)) as i64 * DAY + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
}

impl Clock for System {
    fn utc(&self, zone: &str, wall: i64) -> Option<i64> {
        let t = system_time(wall).filter(|_| !zone.is_empty())?;
        let z = self.rules(zone, t.wYear)?;
        let mut out = t;
        (unsafe { TzSpecificLocalTimeToSystemTime(&z, &t, &mut out) } != 0).then(|| secs(&out))
    }

    fn local(&self, utc: i64) -> i64 {
        let Some(t) = system_time(utc) else { return utc };
        let Some(z) = self.rules("", t.wYear) else { return utc };
        let mut out = t;
        if unsafe { SystemTimeToTzSpecificLocalTime(&z, &t, &mut out) } != 0 { secs(&out) } else { utc }
    }
}

#[test]
fn times_go_through_windows_and_back() {
    for s in [0, 1_766_620_800, -1_000_000_000, 4_102_444_799] {
        assert_eq!(system_time(s).map(|t| secs(&t)), Some(s));
    }
    assert!(system_time(i64::MAX).is_none() && system_time(i64::MIN).is_none());
    let pc = System::new();
    assert_eq!(pc.utc("Mars Standard Time", 0), None);
    let (summer, winter) = (serial((2026, 7, 1)) as i64 * DAY, serial((2026, 1, 1)) as i64 * DAY);
    assert_eq!((pc.utc("w. europe standard time", summer), pc.utc("W. Europe Standard Time", winter)), (Some(summer - 7200), Some(winter - 3600)));
}

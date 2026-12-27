//! What is worth telling about a drive: this reading against the one kept from last time and against fixed limits, and
//! what was told already. Free space is no part of it. Pure.
use crate::health::smart::{Attribute, Nvme};
use crate::health::verdict::{self, Level};

/// The same finding is not told again for this long, unless it gets worse.
pub const QUIET: u64 = 7 * 86_400;
/// NVMe critical warning bits, without the temperature one.
const CRITICAL: u8 = 1 | 4 | 8 | 16;
const HOT_BIT: u8 = 2;

/// What is compared, of one drive at one time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The verdict without the temperature, which goes up and down with the work.
    pub level: Level,
    pub reallocated: u64,
    pub pending: u64,
    pub uncorrectable: u64,
    pub media_errors: u64,
    /// Percent of the rated life used; 0 when the drive does not say.
    pub wear: u8,
    // the rest is about now only and is not kept
    pub critical: u8,
    /// Percent left, when it is below the drive's threshold.
    pub spare_low: Option<u8>,
    /// (temperature, the drive's own limit), when it is over it.
    pub hot: Option<(i32, i32)>,
}

impl Default for Reading {
    fn default() -> Self {
        Reading { level: Level::Good, reallocated: 0, pending: 0, uncorrectable: 0, media_errors: 0, wear: 0, critical: 0, spare_low: None, hot: None }
    }
}

fn hot(temperature: Option<i32>, limit: Option<i32>) -> Option<(i32, i32)> {
    temperature.zip(limit).filter(|&(t, l)| l > 0 && t > l)
}

pub fn nvme(n: &Nvme, temperature: Option<i32>, limit: Option<i32>) -> Reading {
    let temperature = temperature.or(n.temperature);
    // the drive's own word on its temperature, also where it names no number
    let flagged = (n.warning & HOT_BIT != 0).then(|| (temperature.unwrap_or(0), limit.unwrap_or(temperature.unwrap_or(0))));
    Reading {
        level: verdict::nvme(&Nvme { warning: n.warning & !HOT_BIT, ..*n }).0,
        media_errors: n.media_errors.min(u64::MAX as u128) as u64,
        wear: n.used,
        critical: n.warning & CRITICAL,
        spare_low: (n.spare_threshold <= 100 && n.spare < n.spare_threshold).then_some(n.spare),
        hot: hot(temperature, limit).or(flagged),
        ..Reading::default()
    }
}

pub fn ata(list: &[Attribute], temperature: Option<i32>, limit: Option<i32>) -> Reading {
    let count = |id: u8| list.iter().find(|a| a.id == id).map_or(0, Attribute::count);
    Reading {
        level: verdict::ata(list).0,
        reallocated: count(0x05),
        pending: count(0xC5),
        uncorrectable: count(0xC6),
        wear: verdict::ata_wear(list).map_or(0, |w| w.0),
        hot: hot(temperature, limit),
        ..Reading::default()
    }
}

/// In the order of their weight, the heaviest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Critical,
    Pending,
    Uncorrectable,
    Media,
    Spare,
    Reallocated,
    Wear,
    Status,
    Hot,
}

impl Kind {
    pub const ALL: [Kind; 9] = [Kind::Critical, Kind::Pending, Kind::Uncorrectable, Kind::Media, Kind::Spare, Kind::Reallocated, Kind::Wear, Kind::Status, Kind::Hot];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: Kind,
    /// What "worse" is measured by.
    pub value: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub kind: Kind,
    pub value: u64,
    pub when: u64,
}

fn mark(wear: u8) -> u64 {
    [100, 90, 80].into_iter().find(|&m| wear >= m).map_or(0, u64::from)
}

/// Everything that is so now or has changed, told or not.
fn found(before: Option<&Reading>, now: &Reading) -> Vec<Finding> {
    let mut all = Vec::new();
    let mut add = |kind, value| all.push(Finding { kind, value });
    if now.critical != 0 {
        add(Kind::Critical, u64::from(now.critical));
    }
    // counters are news only against an earlier reading; what was there at the first look shows in the status
    if let Some(b) = before {
        for (kind, was, is) in [(Kind::Pending, b.pending, now.pending), (Kind::Uncorrectable, b.uncorrectable, now.uncorrectable), (Kind::Media, b.media_errors, now.media_errors), (Kind::Reallocated, b.reallocated, now.reallocated)] {
            if is > was {
                add(kind, is);
            }
        }
    }
    if let Some(spare) = now.spare_low {
        add(Kind::Spare, 100u64.saturating_sub(spare.into()));
    }
    if mark(now.wear) > before.map_or(0, |b| mark(b.wear)) {
        add(Kind::Wear, mark(now.wear));
    }
    if now.level > Level::Good && now.level > before.map_or(Level::Good, |b| b.level) {
        add(Kind::Status, now.level as u64);
    }
    if let Some((t, limit)) = now.hot {
        // in steps of 5 degrees: one degree more is not worse
        add(Kind::Hot, (t.saturating_sub(limit).max(0) / 5) as u64);
    }
    all.sort_by_key(|f| f.kind);
    all
}

/// What to tell now; `told` learns of it.
pub fn compare(before: Option<&Reading>, now: &Reading, told: &mut Vec<Told>, time: u64) -> Vec<Finding> {
    let mut news = found(before, now);
    news.retain(|f| {
        let worse = |old: u64| if f.kind == Kind::Critical { f.value & !old != 0 } else { f.value > old };
        // also a clock set back keeps quiet, but not for longer than the same span
        !told.iter().any(|t| t.kind == f.kind && time.abs_diff(t.when) < QUIET && !worse(t.value))
    });
    for f in &news {
        told.retain(|t| t.kind != f.kind);
        told.push(Told { kind: f.kind, value: f.value, when: time });
    }
    news
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;

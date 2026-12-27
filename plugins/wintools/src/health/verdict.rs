//! Good, watch, replace soon or unknown, and why. Pure.
use super::smart::{Attribute, Nvme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Unknown,
    Good,
    Watch,
    Replace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    SpareLow(u8),
    Unreliable,
    ReadOnly,
    BackupFailed,
    TooHot,
    WornOut(u8),
    Wearing(u8),
    MediaErrors(u64),
    /// The drive's own limit of this attribute is crossed.
    Failed(u8),
    Reallocated(u64),
    Pending(u64),
    Uncorrectable(u64),
    Reported(u64),
    EndToEnd(u64),
    Cable(u64),
    Hot(i32),
}

fn overall(why: Vec<(Level, Why)>) -> (Level, Vec<Why>) {
    let level = why.iter().map(|w| w.0).max().unwrap_or(Level::Good);
    let mut why = why;
    why.sort_by_key(|w| std::cmp::Reverse(w.0));
    (level, why.into_iter().map(|w| w.1).collect())
}

pub fn nvme(n: &Nvme) -> (Level, Vec<Why>) {
    let mut why = vec![];
    if n.warning & 1 != 0 || n.spare_threshold <= 100 && n.spare < n.spare_threshold {
        why.push((Level::Replace, Why::SpareLow(n.spare)));
    }
    if n.warning & 4 != 0 {
        why.push((Level::Replace, Why::Unreliable));
    }
    if n.warning & 8 != 0 {
        why.push((Level::Replace, Why::ReadOnly));
    }
    if n.warning & 16 != 0 {
        why.push((Level::Watch, Why::BackupFailed));
    }
    if n.warning & 2 != 0 {
        why.push((Level::Watch, Why::TooHot));
    }
    match n.used {
        100.. => why.push((Level::Replace, Why::WornOut(n.used))),
        90.. => why.push((Level::Watch, Why::Wearing(n.used))),
        _ => {}
    }
    if n.media_errors > 0 {
        why.push((Level::Watch, Why::MediaErrors(n.media_errors.min(u64::MAX as u128) as u64)));
    }
    overall(why)
}

pub fn ata(list: &[Attribute]) -> (Level, Vec<Why>) {
    let mut why = vec![];
    for a in list {
        if a.failed() {
            why.push((Level::Replace, Why::Failed(a.id)));
        }
        let n = a.count();
        let grave = |limit: u64| if n >= limit { Level::Replace } else { Level::Watch };
        match a.id {
            0x05 if n > 0 => why.push((grave(50), Why::Reallocated(n))),
            0xC5 if n > 0 => why.push((grave(10), Why::Pending(n))),
            0xC6 if n > 0 => why.push((grave(10), Why::Uncorrectable(n))),
            0xBB if n > 0 => why.push((Level::Watch, Why::Reported(n))),
            0xB8 if n > 0 => why.push((Level::Watch, Why::EndToEnd(n))),
            0xC7 if n > 0 => why.push((Level::Watch, Why::Cable(n))),
            _ => {}
        }
    }
    overall(why)
}

/// A hot drive is worth a look whatever else it says.
pub fn with_temperature((level, mut why): (Level, Vec<Why>), celsius: Option<i32>, spinning: bool) -> (Level, Vec<Why>) {
    let limit = if spinning { 55 } else { 70 };
    let Some(t) = celsius.filter(|&t| t >= limit && level != Level::Unknown) else { return (level, why) };
    why.push(Why::Hot(t));
    (level.max(Level::Watch), why)
}

/// Percent of life used, for the SATA drives that say it (the maker's meaning of the attribute).
pub fn ata_wear(list: &[Attribute]) -> Option<(u8, u8)> {
    [0xE7u8, 0xB1, 0xCA, 0xE9].iter().find_map(|&id| list.iter().find(|a| a.id == id && (1..=100).contains(&a.current)).map(|a| (100 - a.current, id)))
}

#[cfg(test)]
mod tests {
    use super::super::smart::{self, tests::{ata_sectors, nvme_log}};
    use super::*;

    #[test]
    fn nvme_verdicts() {
        let good = smart::nvme(&nvme_log()).unwrap();
        assert_eq!(nvme(&good), (Level::Good, vec![]));
        assert_eq!(nvme(&Nvme { used: 93, ..good }), (Level::Watch, vec![Why::Wearing(93)]));
        let bad = Nvme { spare: 3, media_errors: 2, warning: 8, ..good };
        assert_eq!(nvme(&bad), (Level::Replace, vec![Why::SpareLow(3), Why::ReadOnly, Why::MediaErrors(2)]));
    }

    #[test]
    fn ata_verdicts() {
        let list = |l: &[(u8, u16, u8, u8, u8, u64)]| {
            let (d, t) = ata_sectors(l);
            smart::ata(&d, Some(&t)).unwrap()
        };
        assert_eq!(ata(&list(&[(5, 1, 100, 100, 10, 0), (9, 0, 90, 90, 0, 9000)])), (Level::Good, vec![]));
        assert_eq!(ata(&list(&[(5, 1, 100, 100, 10, 8)])), (Level::Watch, vec![Why::Reallocated(8)]));
        assert_eq!(ata(&list(&[(199, 0, 200, 200, 0, 3), (197, 0, 100, 100, 0, 30)])), (Level::Replace, vec![Why::Pending(30), Why::Cable(3)]));
        assert_eq!(ata(&list(&[(1, 1, 5, 5, 6, 0)])).0, Level::Replace);
        assert_eq!(ata_wear(&list(&[(0xE7, 0, 88, 88, 0, 0)])), Some((12, 0xE7)));
        assert_eq!(with_temperature((Level::Good, vec![]), Some(60), true), (Level::Watch, vec![Why::Hot(60)]));
        assert_eq!(with_temperature((Level::Good, vec![]), Some(60), false).0, Level::Good);
        assert_eq!(with_temperature((Level::Unknown, vec![]), Some(90), false).0, Level::Unknown);
    }
}

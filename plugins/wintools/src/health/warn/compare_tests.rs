use super::*;
use crate::health::smart::{self, tests::{ata_sectors, nvme_log}};

const DAY: u64 = 86_400;

fn good() -> Reading {
    Reading::default()
}

fn kinds(f: &[Finding]) -> Vec<Kind> {
    f.iter().map(|f| f.kind).collect()
}

fn once(before: Option<Reading>, now: Reading) -> Vec<Kind> {
    kinds(&compare(before.as_ref(), &now, &mut Vec::new(), 1_000_000))
}

#[test]
fn a_healthy_drive_says_nothing() {
    assert_eq!(once(None, good()), []);
    assert_eq!(once(Some(good()), good()), []);
}

#[test]
fn status_that_got_worse_is_told() {
    let watch = Reading { level: Level::Watch, ..good() };
    let replace = Reading { level: Level::Replace, ..good() };
    assert_eq!(once(Some(good()), watch), [Kind::Status]);
    assert_eq!(once(Some(watch), replace), [Kind::Status]);
    assert_eq!(once(None, replace), [Kind::Status], "bad already at the first look");
    assert_eq!(once(Some(replace), watch), [], "better is no news");
    assert_eq!(once(Some(watch), watch), []);
}

#[test]
fn new_bad_sectors_and_errors_are_told() {
    let old = Reading { reallocated: 8, pending: 1, uncorrectable: 1, media_errors: 2, level: Level::Watch, ..good() };
    assert_eq!(once(Some(old), old), []);
    assert_eq!(once(Some(old), Reading { reallocated: 9, ..old }), [Kind::Reallocated]);
    assert_eq!(once(Some(old), Reading { pending: 2, uncorrectable: 2, media_errors: 3, ..old }), [Kind::Pending, Kind::Uncorrectable, Kind::Media]);
    assert_eq!(once(Some(old), Reading { pending: 0, reallocated: 0, ..old }), []);
    assert_eq!(once(None, Reading { pending: 9, ..good() }), [], "no earlier reading: nothing is new");
}

#[test]
fn critical_bits_and_low_spare_are_told_with_or_without_history() {
    let bad = Reading { critical: 8, spare_low: Some(3), ..good() };
    assert_eq!(once(None, bad), [Kind::Critical, Kind::Spare]);
    assert_eq!(once(Some(bad), bad), [Kind::Critical, Kind::Spare]);
}

#[test]
fn wear_is_told_when_it_crosses_a_mark() {
    let at = |wear| Reading { wear, ..good() };
    for (was, is, told) in [(79, 80, true), (80, 89, false), (89, 90, true), (99, 100, true), (100, 130, false), (0, 79, false), (95, 85, false)] {
        assert_eq!(once(Some(at(was)), at(is)) == [Kind::Wear], told, "{was} -> {is}");
    }
    assert_eq!(once(None, at(93)), [Kind::Wear]);
}

#[test]
fn the_same_is_quiet_for_a_week_unless_it_gets_worse() {
    let mut told = Vec::new();
    let now = Reading { spare_low: Some(5), critical: 1, ..good() };
    let mut at = |r: Reading, time| kinds(&compare(Some(&r), &r, &mut told, time));
    assert_eq!(at(now, 100 * DAY), [Kind::Critical, Kind::Spare]);
    assert_eq!(at(now, 101 * DAY), []);
    assert_eq!(at(now, 106 * DAY), []);
    assert_eq!(at(Reading { spare_low: Some(4), ..now }, 106 * DAY), [Kind::Spare]);
    assert_eq!(at(now, 106 * DAY + 1), [], "not as bad as what was told");
    assert_eq!(at(Reading { critical: 1 | 4, ..now }, 106 * DAY + 2), [Kind::Critical]);
    assert_eq!(at(Reading { critical: 4, ..now }, 106 * DAY + 3), [], "fewer bits");
    assert_eq!(at(now, 114 * DAY), [Kind::Critical, Kind::Spare]);
    assert_eq!(at(now, 113 * DAY), [], "the clock went back a day");
    assert_eq!(at(now, DAY), [Kind::Critical, Kind::Spare], "a wrong old time does not silence for ever");
}

#[test]
fn a_status_that_flaps_is_told_once() {
    let (mut told, watch) = (Vec::new(), Reading { level: Level::Watch, ..good() });
    assert_eq!(compare(Some(&good()), &watch, &mut told, DAY).len(), 1);
    assert_eq!(compare(Some(&watch), &good(), &mut told, 2 * DAY), []);
    assert_eq!(compare(Some(&good()), &watch, &mut told, 3 * DAY), []);
}

#[test]
fn only_the_drives_own_limit_makes_it_hot() {
    let n = smart::nvme(&nvme_log()).unwrap();
    assert_eq!(nvme(&n, Some(95), None).hot, None, "no limit named");
    assert_eq!(nvme(&n, Some(85), Some(80)).hot, Some((85, 80)));
    assert_eq!(nvme(&n, Some(80), Some(80)).hot, None);
    assert_eq!(nvme(&n, Some(50), Some(0)).hot, None);
    let flagged = nvme(&Nvme { warning: 2, ..n }, Some(60), Some(80));
    assert_eq!((flagged.hot, flagged.level, flagged.critical), (Some((60, 80)), Level::Good, 0));
    assert!(nvme(&Nvme { warning: 2, temperature: None, ..n }, None, None).hot.is_some());
    let mut told = Vec::new();
    let hot = |t| Reading { hot: Some((t, 70)), ..good() };
    assert_eq!(compare(None, &hot(71), &mut told, DAY).len(), 1);
    assert_eq!(compare(None, &hot(74), &mut told, DAY + 1), []);
    assert_eq!(compare(None, &hot(76), &mut told, DAY + 2).len(), 1);
}

#[test]
fn readings_come_out_of_what_drives_answer() {
    let (data, limits) = ata_sectors(&[(5, 1, 100, 100, 10, 8), (197, 0, 100, 100, 0, 2), (198, 0, 100, 100, 0, 1), (0xE7, 0, 15, 15, 0, 0)]);
    let r = ata(&smart::ata(&data, Some(&limits)).unwrap(), Some(60), None);
    assert_eq!((r.reallocated, r.pending, r.uncorrectable, r.wear, r.level, r.hot), (8, 2, 1, 85, Level::Watch, None));
    let n = Nvme { spare: 2, spare_threshold: 10, warning: 9, media_errors: u128::MAX, used: 101, ..smart::nvme(&nvme_log()).unwrap() };
    let r = nvme(&n, None, None);
    assert_eq!((r.critical, r.spare_low, r.media_errors, r.wear, r.level), (9, Some(2), u64::MAX, 101, Level::Replace));
}

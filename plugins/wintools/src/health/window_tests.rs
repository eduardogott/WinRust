//! The window with made-up drives (pictures), the real queries, and a small speed test in the temporary folder.
use super::read::{Drive, Health, Missing};
use super::run::{self, Shared};
use super::smart::{self, Descriptor, tests::{ata_sectors, nvme_log}};
use super::*;
use crate::testing::{alone, pump, shot};
use std::sync::atomic::Ordering::Relaxed;

fn drive(number: u32, model: &str, health: Health, spinning: bool) -> Drive {
    let about = Descriptor { model: model.into(), serial: "S4EVNX0R123456".into(), firmware: "2B2Q".into(), bus: if spinning { 11 } else { 17 }, removable: false };
    Drive { number, about, bytes: Some(1_000_204_886_016), spinning: Some(spinning), temperature: Some(41), limit: Some(70), health }
}

#[test]
fn drives_are_listed_and_the_serial_shows_on_demand() {
    let _one = alone();
    let (data, limits) = ata_sectors(&[(5, 0x33, 100, 100, 10, 8), (9, 0x32, 95, 95, 0, 21000), (194, 0x22, 60, 50, 0, 40), (197, 0x12, 100, 100, 0, 2), (199, 0x32, 200, 200, 0, 5)]);
    let h = make();
    unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    fill_list(h, vec![
        drive(0, "Example NVMe 1TB", Health::Nvme(smart::nvme(&nvme_log()).unwrap()), false),
        drive(1, "Example HDD", Health::Ata(smart::ata(&data, Some(&limits)).unwrap()), true),
        drive(2, "USB stick", Health::None(Missing::Bus), false),
    ]);
    warn::ui::show(h, warn::task::Task::On, 1_800_000_000);
    pump(|| true);
    shot(h, "health-nvme.bmp");
    unsafe { SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(820), px(480), SWP_NOMOVE | SWP_NOZORDER) };
    warn::ui::show(h, warn::task::Task::Missing, 0);
    pump(|| true);
    shot(h, "health-small.bmp");
    unsafe { SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(1080), px(660), SWP_NOMOVE | SWP_NOZORDER) };
    let at = STATE.with_borrow(|s| report::rows(&s.drives[0], false).iter().position(|r| r.0 == report::serial_label()).unwrap());
    serial_line(h, at as i32);
    assert!(STATE.with_borrow(|s| s.serial));
    serial_line(h, 0);
    assert!(STATE.with_borrow(|s| s.serial), "only its own line");
    let mut state: LVITEMW = unsafe { std::mem::zeroed() };
    (state.state, state.stateMask) = (LVIS_SELECTED, LVIS_SELECTED);
    send(item(h, DRIVES), LVM_SETITEMSTATE, 1, &state as *const _ as isize);
    assert_eq!(STATE.with_borrow(|s| (s.selected, s.serial)), (1, false));
    assert_eq!(send(item(h, ATTRIBUTES), LVM_GETITEMCOUNT, 0, 0), 5);
    pump(|| true);
    shot(h, "health-ata.bmp");
    test_ui::begin(h, run::test_path(&std::env::temp_dir().to_string_lossy()[..3]), 4 << 20);
    pump(|| text(item(h, RESULT)).contains("MB/s"));
    assert!(text(item(h, RESULT)).contains("MB/s"), "{}", text(item(h, RESULT)));
    shot(h, "health-speed.bmp");
    unsafe { DestroyWindow(h) };
    pump(|| true);
}

#[test]
fn the_speed_test_cleans_up_and_cancels() {
    let dir = std::env::temp_dir().join(format!("winrust-speed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.tmp");
    let shared = Shared::default();
    let done = run::measure(&path, 2 << 20, &shared).unwrap().unwrap();
    assert!(done.write.mb_per_s > 0.0 && done.random_read.per_second > 0.0);
    assert!(!path.exists());
    shared.cancel.store(true, Relaxed);
    assert_eq!(run::measure(&path, 2 << 20, &shared).unwrap(), None);
    assert!(!path.exists());
    // an existing file is not written over
    std::fs::write(&path, b"mine").unwrap();
    assert!(run::measure(&path, 2 << 20, &shared).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"mine");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn asking_the_drives_does_not_fail() {
    // whatever this machine answers
    for d in read::drives() {
        let _ = report::rows(&d, false);
    }
}

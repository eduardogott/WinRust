use super::{keep::set, *};
use crate::edit::Fate;
use crate::layout::build;
use winrust_common::mft::{ROOT, Rec};

/// Two groups of files that are in the tree: 100, 101, 102 and 100, 101 again are not possible, so the second has its own.
fn app() -> App {
    let f = |name: &str, dir| Rec { parent: ROOT, name: name.into(), dir, alloc: 10, logical: 10 };
    let recs = [(100, f("a", false)), (101, f("b", false)), (102, f("c", false)), (200, f("d", false)), (201, f("e", false))].into_iter().collect();
    let mut a = App { tree: Some(build(recs)), drive: 'X', cur: ROOT, dpi: 96, view: View::Dups, ..Default::default() };
    let mut two = set(&[(r"X:\d", 1, 1), (r"X:\e", 2, 1)]);
    for c in &mut two.group.copies { c.id += 100; }
    a.dups.sets = vec![set(&[(r"X:\a", 1, 1), (r"X:\b", 2, 1), (r"X:\c", 3, 1)]), two];
    a.dups.phase = Phase::Found;
    a.dups.relist();
    a
}

#[test]
fn groups_open_and_close_with_the_arrows() {
    let (mut a, h) = (app(), 400);
    assert_eq!((a.rows(), a.target()), (2, None));
    fold(&mut a, true, h);
    fold(&mut a, true, h); // open already
    assert_eq!(a.dups.lines, [(0, None), (0, Some(0)), (0, Some(1)), (0, Some(2)), (1, None)]);
    a.go(3, h);
    assert_eq!(a.target(), Some(102));
    fold(&mut a, false, h);
    assert_eq!((a.row, a.rows()), (0, 5), "to the group first");
    fold(&mut a, false, h);
    assert_eq!(a.rows(), 2);
    a.back();
    assert_eq!((a.view, a.rows()), (View::Map, 0));
}

#[test]
fn the_space_bar_ticks_but_never_the_last_copy() {
    let mut a = app();
    change(&mut a, Cmd::OpenAll);
    a.row = 5; // the first copy of the second group
    assert_eq!(a.target(), Some(200));
    tick(&mut a);
    assert!(a.dups.tip.is_none() && a.dups.sets[1].ticks == [true, false]);
    a.row = 6;
    tick(&mut a);
    assert!(a.dups.tip.as_ref().is_some_and(|t| t.0 == 6) && a.dups.sets[1].ticks == [true, false]);
    change(&mut a, Cmd::KeepNewest);
    assert_eq!((keep::ticked(&a.dups.sets), a.dups.tip.is_none()), ((3, 30), true));
    a.dups.phase = Phase::Deleting(Arc::default());
    change(&mut a, Cmd::Clear);
    tick(&mut a);
    assert_eq!((keep::ticked(&a.dups.sets).0, a.rows()), (3, 0), "nothing changes while they are deleted");
    assert!(close_later(&mut a) && a.dups.closing);
}

#[test]
fn deleted_files_leave_the_groups_and_a_rescan_drops_all() {
    let mut a = app();
    a.deleted(vec![(100, Fate::Gone), (200, Fate::Gone)]);
    assert_eq!((a.dups.sets.len(), a.dups.sets[0].ticks.len(), a.rows()), (1, 2, 1));
    let job = a.dups.job;
    a.dups.reset();
    assert!(a.dups.sets.is_empty() && matches!(a.dups.phase, Phase::Idle) && a.dups.job != job && a.rows() == 0);
    a.dups.phase = Phase::Deleting(Arc::default());
    a.dups.reset();
    assert!(busy(&a), "the deletion is still going on");
    let p = Arc::new(Progress::default());
    a.dups.phase = Phase::Finding(p.clone());
    a.dups.reset();
    assert!(p.stopped() && !stop(&a) && !close_later(&mut a));
}

#[test]
fn every_state_has_its_buttons_and_menu() {
    let mut a = app();
    let cmds = |a: &App| commands::buttons(a).into_iter().map(|b| b.0).collect::<Vec<_>>();
    assert_eq!(cmds(&a), [Cmd::Delete, Cmd::KeepNewest, Cmd::KeepOldest, Cmd::Clear, Cmd::Again]);
    assert!(!menu(&a).iter().any(|i| i.cmd == Cmd::KeepHere), "no copy is chosen");
    change(&mut a, Cmd::OpenAll);
    a.row = 2;
    assert!(menu(&a).iter().any(|i| i.cmd == Cmd::KeepHere));
    change(&mut a, Cmd::Least(10 << 20));
    assert_eq!((cmds(&a), a.dups.least, a.rows()), (vec![Cmd::Find, Cmd::LeastMenu], 10 << 20, 0));
    assert_eq!(menu(&a).iter().filter(|i| i.on).map(|i| i.cmd).collect::<Vec<_>>(), [Cmd::Least(10 << 20)]);
    a.dups.phase = Phase::Finding(Arc::default());
    assert_eq!((cmds(&a), menu(&a).len()), (vec![Cmd::Stop], 1));
    a.tree = None;
    assert!(cmds(&a).is_empty() && menu(&a).is_empty());
}

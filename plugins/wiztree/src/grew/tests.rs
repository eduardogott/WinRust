use super::*;
use crate::layout::{View, build};
use std::collections::HashMap;
use winrust_common::mft::Rec;

fn recs(mb: u64) -> HashMap<u32, Rec> {
    let r = |parent, name: &str, dir, mb: u64| Rec { parent, name: name.into(), dir, alloc: mb << 20, logical: mb << 20 };
    HashMap::from([(10, r(ROOT, "Users", true, 0)), (11, r(10, "me", true, 0)), (12, r(11, "Videos", true, 0)), (13, r(12, "a.mkv", false, mb)), (14, r(ROOT, "Games", true, 0)), (15, r(14, "b.pak", false, 50))])
}

fn app(then: u64, now: u64) -> App {
    let (old, t) = (build(recs(then)), build(recs(now)));
    let mut g = State { now: 700_000, times: vec![600_000, 95_200], base: Some(Folders::of(&old.recs, &old.tot, 95_200)), stale: true, ..Default::default() };
    g.renew(&t);
    App { tree: Some(t), drive: 'C', cur: ROOT, dpi: 96, view: View::Grew, grew: g, ..Default::default() }
}

#[test]
fn rows_lead_to_the_folder_that_grew() {
    let mut a = app(20, 500);
    assert_eq!((a.rows(), a.target(), a.grew.rows[0].path.as_str()), (1, Some(12), r"Users\me\Videos"));
    a.back();
    assert_eq!(a.view, View::Map);
}

#[test]
fn a_deletion_is_seen_in_the_list() {
    let mut a = app(20, 500);
    a.deleted(vec![(13, crate::edit::Fate::Gone)]);
    assert_eq!((a.grew.rows.len(), a.grew.rows[0].diff()), (1, -(20 << 20)));
    a.show(View::Map);
    a.deleted(vec![(14, crate::edit::Fate::Gone)]);
    assert!(a.grew.stale);
    a.show(View::Grew);
    assert_eq!(a.grew.rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(), ["Games", r"Users\me\Videos"]);
    assert_eq!((a.grew.rows[0].id, a.target()), (None, None), "nothing to delete or to open there");
}

#[test]
fn the_menus_offer_the_other_days_and_the_way_to_delete_them() {
    let a = app(20, 500);
    assert_eq!(menu(&a).iter().map(|i| i.cmd).collect::<Vec<_>>(), [Cmd::BaseMenu, Cmd::Forget]);
    let v = bases(&a);
    assert_eq!(v.iter().map(|i| (i.cmd, i.on)).collect::<Vec<_>>(), [(Cmd::Base(600_000), false), (Cmd::Base(95_200), true), (Cmd::Forget, false)]);
    assert!(v[1].text.contains(": 7") && buttons(&a)[0].1.contains(": 7"), "{}", v[1].text);
    let none = App { tree: Some(build(recs(1))), grew: State { cleared: true, ..Default::default() }, ..Default::default() };
    assert!(menu(&none).is_empty() && buttons(&none).is_empty());
}

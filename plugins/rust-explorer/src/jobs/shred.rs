//! The job of "Secure delete": one file after the other, so Cancel stops between files, and what stayed is said at the end.
use super::*;
use super::walk::{JobError, JobProduct, spawn};
use crate::shred::{disk::destroy, rules::{Kind, Why}, scan::Plan, texts};
use std::sync::atomic::Ordering::Relaxed;

pub(crate) fn shred(h: isize, plan: Plan) -> bool {
    spawn(h, texts::running().to_string(), move |p| {
        p.total_files.store(plan.items.iter().filter(|i| i.kind != Kind::Folder).count() as u64, Relaxed);
        p.total_bytes.store(plan.bytes, Relaxed);
        let mut left = plan.left;
        let (mut buf, before) = (Vec::new(), left.len());
        for item in &plan.items {
            if !p.wait() { break; }
            let shown = item.path.strip_prefix(r"\\?\").unwrap_or(&item.path);
            p.set_current(Path::new(shown));
            let mut over = item.size; // the filling of the last cluster is not counted
            let result = destroy(item, &mut buf, &mut |n| {
                let n = n.min(over);
                over -= n;
                p.bytes.fetch_add(n, Relaxed);
            });
            match result {
                Ok(()) => if item.kind != Kind::Folder { p.files.fetch_add(1, Relaxed); },
                // a folder that holds something which stayed stays too: that is said once, about the thing
                Err(Why::NotEmpty) if left.iter().any(|(l, _)| l.strip_prefix(shown).is_some_and(|r| r.starts_with('\\'))) => {}
                Err(why) => left.push((shown.to_string(), why)),
            }
        }
        // what was to stay was said in the question already
        if left.len() == before { return Ok(JobProduct::Invalidate); }
        Err(JobError { message: format!("{}{}", texts::not_done(left.len()), texts::listed(&left)), invalidate_undo: true })
    })
}

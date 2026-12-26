//! The search in the background, and how far it is.
use super::find::Needle;
use super::*;
use std::sync::atomic::AtomicU64;

pub(super) struct Search {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) at: Arc<AtomicU64>,
}

impl View {
    pub(super) fn stop_search(&self) -> bool {
        let s = self.search.borrow_mut().take();
        s.as_ref().inspect(|s| s.stop.store(true, Relaxed)).is_some()
    }
}

/// Looks for the next `what` behind the selection, then from the beginning. false = it cannot be in this file.
pub(in super::super) fn find_next(h: HWND, what: &str) -> bool {
    let Some(v) = of(h) else { return false };
    let Some(needle) = Needle::new(what, v.enc) else { return false };
    let from = match v.sel.get() {
        Some((a, b)) => v.byte(a.max(b)),
        None => v.byte((v.top.get(), 0)),
    }
    .unwrap_or(0);
    let Ok(mut file) = File::open(&v.path) else { return false };
    v.stop_search();
    let (stop, at) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    v.search.replace(Some(Search { stop: stop.clone(), at: at.clone() }));
    let (to, len) = (h as isize, v.len);
    std::thread::spawn(move || {
        let base = Cell::new(0);
        let mut told = 0;
        let mut go = |p: u64| {
            at.store(p.wrapping_sub(from).wrapping_add(base.get()), Relaxed);
            told += 1;
            if told % 16 == 0 {
                unsafe { PostMessageW(to as HWND, WM_READ, 0, 0) };
            }
            !stop.load(Relaxed)
        };
        let mut found = needle.search(&mut file, from, len, &mut go).unwrap_or(None);
        if found.is_none() && from > 0 && !stop.load(Relaxed) {
            base.set(len); // counted on from the end
            found = needle.search(&mut file, 0, from, go).unwrap_or(None);
        }
        if !stop.load(Relaxed) {
            unsafe { PostMessageW(to as HWND, WM_FOUND, 0, Box::into_raw(Box::new(found)) as isize) };
        }
    });
    status_redraw();
    true
}

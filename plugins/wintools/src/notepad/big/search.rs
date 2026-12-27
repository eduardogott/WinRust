//! The search in the background, and how far it is.
use super::find::Needle;
use regex::Regex;
use std::io::{Seek, SeekFrom};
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

/// The byte its text begins with, after the mark that names the encoding.
fn bom(enc: Enc, file: &File) -> u64 {
    let mut head = [0u8; 3];
    // the handle is shared with the painting, which always seeks first
    let got = file.try_clone().and_then(|mut f| f.seek(SeekFrom::Start(0)).and_then(|_| f.take(3).read(&mut head))).unwrap_or(0);
    super::rows::sniff(&head[..got]).filter(|s| s.0 == enc).map_or(0, |s| s.1 as u64)
}

/// Looks for what `re` matches behind the selection, or `back` before it, going round the end. `plain`: the same as text
/// without regard to case, which is searched for in the bytes, much faster.
pub(in super::super) fn find(h: HWND, re: Regex, plain: Option<&str>, back: bool) {
    let Some(v) = of(h) else { return };
    let needle = plain.and_then(|p| Needle::new(p, v.enc));
    let at = v.sel.get().map(|(a, b)| if back { a.min(b) } else { a.max(b) });
    let from = at.map_or_else(|| v.byte((v.top.get(), 0)), |p| v.byte(p)).unwrap_or(0);
    // the line the search begins in is read from its beginning, so that ^ and \b see what stands before
    let line = v.read(at.map_or(v.top.get(), |p| p.0), 1).first().map(|r| r.line);
    let head = line.and_then(|l| {
        let row = v.index().row_of_line(&v.file, v.enc, l).ok().flatten()?;
        v.read(row, 1).first().map(|r| r.at)
    });
    let Ok(mut file) = File::open(&v.path) else { return };
    v.stop_search();
    let (stop, at) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    v.search.replace(Some(Search { stop: stop.clone(), at: at.clone() }));
    let (to, len, enc) = (h as isize, v.len, v.enc);
    let start = bom(enc, &v.file);
    // a very long line is not read again from its beginning
    let head = head.filter(|&h| h <= from && from - h < 1 << 20).unwrap_or(from).max(start);
    std::thread::spawn(move || {
        // how much was read before this part, and where this part began
        let (base, began) = (Cell::new(0), Cell::new(0));
        let mut told = 0;
        let mut go = |p: u64| {
            at.store(base.get() + p.saturating_sub(began.get()), Relaxed);
            told += 1;
            if told % 16 == 0 {
                unsafe { PostMessageW(to as HWND, WM_READ, 0, 0) };
            }
            !stop.load(Relaxed)
        };
        // (where reading begins, the first byte a match may begin at, the byte it must begin before)
        let parts = if back { [(start, start, from), (head, from, len)] } else { [(head, from, len), (start, start, from)] };
        let mut found = None;
        for (i, (read, begin, end)) in parts.into_iter().enumerate() {
            if found.is_some() || stop.load(Relaxed) || begin >= end {
                continue;
            }
            if i == 1 {
                base.set(if back { from.saturating_sub(start) } else { len.saturating_sub(from) });
            }
            began.set(if needle.is_some() { begin } else { read });
            found = match &needle {
                Some(n) => n.search(&mut file, begin, end, &mut go).unwrap_or(None),
                None => super::lines::search(&mut file, enc, &re, read, (begin, end), back, &mut go).unwrap_or(None),
            };
        }
        if !stop.load(Relaxed) {
            unsafe { PostMessageW(to as HWND, WM_FOUND, 0, Box::into_raw(Box::new(found)) as isize) };
        }
    });
    status_redraw();
}

//! Runs a search of the bar over the current tab. A long text, or a pattern that takes long, is searched by a thread
//! that posts its answer back; a newer question stops it. The last answer is kept while the text does not change.
use super::engine::{self, Change, Opts, Trouble};
use super::{Then, bar};
use super::super::state::*;
use crate::gui::*;
use regex::Regex;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use std::time::{Duration, Instant};

/// Posted by the thread; lParam: a Box<Done>.
pub(in super::super) const WM_SCANNED: u32 = WM_APP + 24;
pub(in super::super) const TIMER: usize = 5;
/// Longer texts, in units, are never searched on the window's thread.
const LONG: usize = 500_000;
const PATIENCE: Duration = Duration::from_millis(200);

pub(super) struct Cache {
    edit: isize,
    version: u64,
    pattern: String,
    pub(super) opts: Opts,
    pub(super) re: Regex,
    pub(super) hay: String,
    pub(super) found: Vec<(u32, u32)>,
}

#[derive(Clone)]
struct Ask {
    ticket: u64,
    then: Then,
    edit: isize,
    version: u64,
    pattern: String,
    opts: Opts,
    re: Regex,
    units: Vec<u16>,
    with: String,
}

enum Answer {
    Found(Cache),
    Changed(Result<Option<Change>, Trouble>),
}

struct Done {
    ticket: u64,
    then: Then,
    edit: isize,
    version: u64,
    answer: Option<Answer>, // None: stopped
}

thread_local! {
    static CACHE: RefCell<Option<Rc<Cache>>> = const { RefCell::new(None) };
    static VERSION: Cell<u64> = const { Cell::new(1) };
    static TICKET: Cell<u64> = const { Cell::new(0) };
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    /// The thread is on its way to move or write: a mere count must not take its place.
    static ACTING: Cell<bool> = const { Cell::new(false) };
}

fn work(a: Ask, go: impl FnMut() -> bool) -> Done {
    let hay = engine::haystack(&a.units);
    let answer = if a.then == Then::ReplaceAll {
        Some(Answer::Changed(engine::replace_all(&a.units, &hay, &a.re, &a.with, a.opts.regex, go)))
    } else {
        engine::scan(&hay, &a.re, go).map(|found| Answer::Found(Cache { edit: a.edit, version: a.version, pattern: a.pattern, opts: a.opts, re: a.re, hay, found }))
    };
    Done { ticket: a.ticket, then: a.then, edit: a.edit, version: a.version, answer }
}

/// Stops the thread that is searching, if any.
fn halt() {
    ACTING.set(false);
    if let Some(s) = STOP.take() {
        s.store(true, Relaxed);
    }
}

/// Another text or another tab: what was found no longer counts.
pub(in super::super) fn forget() {
    VERSION.set(VERSION.get() + 1);
    CACHE.take();
    if super::is_open() {
        later(400);
    }
}

fn later(ms: u32) {
    unsafe { SetTimer(main_h(), TIMER, ms, None) };
}

pub(super) fn no_recount() {
    unsafe { KillTimer(main_h(), TIMER) };
}

/// The pattern or a switch changed.
pub(in super::super) fn typed() {
    halt();
    later(150);
}

/// The timer, and a moved selection (`fresh` false: only what is known already).
pub(in super::super) fn count_again(fresh: bool) {
    if fresh {
        no_recount();
        run(Then::Count);
    } else if CACHE.with_borrow(Option::is_some) {
        run(Then::Count);
    }
}

pub(super) fn run(then: Then) {
    if then != Then::Count {
        no_recount();
    } else if ACTING.get() {
        return;
    }
    let (pattern, opts) = (bar::pattern(), bar::opts());
    if pattern.is_empty() {
        halt();
        bar::note("");
        return;
    }
    let re = match engine::build(&pattern, opts) {
        Ok(re) => re,
        Err(why) => {
            halt();
            // while typing only the bar says so, never a box
            let why = super::invalid(&why);
            if then == Then::Count {
                bar::note(&why);
            } else {
                super::say(&why);
            }
            return;
        }
    };
    let e = edit();
    if super::super::big::is(e) {
        match then {
            Then::Go { back } => super::super::big::find(e, re, (!opts.word && !opts.regex && !opts.case && !back).then_some(pattern.as_str()), back),
            Then::Count => {
                bar::note("");
            }
            Then::Replace | Then::ReplaceAll => read_only(),
        }
        return;
    }
    let (edit, version) = (e as isize, VERSION.get());
    let known = CACHE.with_borrow(|c| c.clone().filter(|c| c.edit == edit && c.version == version && c.opts == opts && c.pattern == pattern));
    if let (Some(known), false) = (&known, then == Then::ReplaceAll) {
        return super::found(then, known);
    }
    halt();
    TICKET.set(TICKET.get() + 1);
    let units = super::super::look::raw(e);
    let long = units.len() > LONG;
    let ask = Ask { ticket: TICKET.get(), then, edit, version, pattern, opts, re, units, with: bar::replacement() };
    let spare = (!long).then(|| ask.clone());
    let ask = match spare {
        Some(first) => {
            // a short text is answered at once, unless the pattern is one of the slow ones
            let start = Instant::now();
            let done = work(first, || start.elapsed() < PATIENCE);
            if matches!(done.answer, Some(Answer::Found(_) | Answer::Changed(Ok(_) | Err(Trouble::TooLong)))) {
                return take(done);
            }
            ask
        }
        None => ask,
    };
    let stop = Arc::new(AtomicBool::new(false));
    STOP.set(Some(stop.clone()));
    ACTING.set(then != Then::Count);
    bar::note("…");
    let to = main_h() as isize;
    std::thread::spawn(move || {
        let done = Box::into_raw(Box::new(work(ask, || !stop.load(Relaxed))));
        if unsafe { PostMessageW(to as HWND, WM_SCANNED, 0, done as isize) } == 0 {
            drop(unsafe { Box::from_raw(done) });
        }
    });
}

/// WM_SCANNED.
pub(in super::super) fn finished(lp: LPARAM) {
    let done = unsafe { Box::from_raw(lp as *mut Done) };
    if done.ticket == TICKET.get() {
        ACTING.set(false);
        take(*done);
    }
}

fn take(d: Done) {
    // the text or the tab changed while it was searched: nothing may be written where the answer says
    if d.version != VERSION.get() || d.edit != edit() as isize {
        return later(150);
    }
    match d.answer {
        Some(Answer::Found(c)) => {
            let c = Rc::new(c);
            CACHE.set(Some(c.clone()));
            super::found(d.then, &c);
        }
        Some(Answer::Changed(c)) => super::replaced(c),
        None => {}
    }
}

//! Search inside files without an index: `text:<words> [*.ext ...] [filters] [C:\folder]` (`query.rs`). The rust-search
//! service names the candidate files from its MFT index (`files.rs`); this process reads them itself, with the user's own
//! rights (the service runs as SYSTEM and must never read a file on a user's behalf).
use crate::extract;
use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicUsize, Ordering::Relaxed},
};
use std::time::{Duration, Instant};

mod cache;
mod files;
mod query;
mod snippet;
#[cfg(test)]
mod tests;

use cache::{Cache, bloom};
use files::{Candidate, candidates, stat};
pub use query::{Problem, Query, parse};
pub use snippet::Snippet;

pub const PREFIX: &str = "text:";
/// First byte of a "list the files" request to the service, and of its reply's first line.
pub const LIST: char = '\u{2}';
pub const LIMIT: usize = 100;
const TICK: Duration = Duration::from_millis(200);

/// One character as the search compares it: `Σ`, `σ` and `ς` are one, as for a regular expression that ignores case.
fn fold(c: char) -> char {
    match c {
        _ if c.is_ascii() => return c.to_ascii_lowercase(),
        // Russian text is common here: no table look-ups for it
        'а'..='я' => return c,
        'А'..='Я' => return char::from_u32(c as u32 + 32).unwrap_or(c),
        _ => {}
    }
    let mut upper = c.to_uppercase();
    let one = match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c, // `ß` is two letters in capitals
    };
    one.to_lowercase().next().unwrap_or(c)
}

/// A file with what was looked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub plain: bool, // a text file: the line number means something
    pub snippet: Snippet,
}

/// How far a search is: the hits so far (profile first, then newest first), files read and files to read.
pub struct Progress<'a> {
    pub hits: &'a [Hit],
    pub read: usize,
    pub total: usize,
}

/// One copy for the process: loaded by the first search, written by one thread at a time, dropped by `release`.
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Saves what was learned and frees the memory (the search card closed). In a thread: the file is large.
pub fn release() {
    std::thread::spawn(|| {
        let mut c = lock(&CACHE);
        c.save();
        *c = Cache::default();
    });
}

/// Up to `LIMIT` files the query matches. None: there is no service to list files (or it is too old) and no folder to walk.
/// `alive` turning false (the user typed on) stops the reading; `found` is told of new hits and, a few times a second, of
/// how far it is.
pub fn search(query: &Query, alive: impl Fn() -> bool + Sync, found: impl Fn(Progress) + Sync) -> Option<Vec<Hit>> {
    let groups = candidates(query, &alive)?;
    let mut run = Run::new(query, &CACHE);
    for group in groups {
        if !alive() || run.full() {
            break;
        }
        let files = stat(&group, query, &alive);
        if !alive() {
            break; // typed past: do not load the cache for nothing
        }
        {
            let mut c = lock(&CACHE);
            if !c.loaded || c.cleared(Cache::file().as_deref()) {
                *c = Cache::load();
            }
        }
        run.grep(&files, &alive, &found);
    }
    if alive() {
        lock(&CACHE).save(); // a search that was typed past leaves it to the next one, or to `release`
    }
    Some(run.into_hits())
}

struct Run<'a> {
    query: &'a Query,
    cache: &'a Mutex<Cache>,
    hits: Mutex<Vec<(usize, Hit)>>, // by the place of the file among the candidates
    count: AtomicUsize,
    read: AtomicUsize,
    before: usize, // candidates of the groups done
    total: usize,
}

impl<'a> Run<'a> {
    fn new(query: &'a Query, cache: &'a Mutex<Cache>) -> Self {
        Run { query, cache, hits: Mutex::default(), count: AtomicUsize::new(0), read: AtomicUsize::new(0), before: 0, total: 0 }
    }

    fn full(&self) -> bool {
        self.count.load(Relaxed) >= LIMIT
    }

    fn report(&self, hits: &[(usize, Hit)], found: &(impl Fn(Progress) + Sync)) {
        let hits: Vec<Hit> = hits.iter().map(|x| x.1.clone()).collect();
        found(Progress { hits: &hits, read: self.read.load(Relaxed), total: self.total });
    }

    /// A file the cache rules out is not even opened.
    fn grep(&mut self, files: &[Candidate], alive: &(impl Fn() -> bool + Sync), found: &(impl Fn(Progress) + Sync)) {
        self.total += files.len();
        let next = AtomicUsize::new(0);
        let told = Mutex::new(Instant::now());
        let run = &*self;
        files::each_thread(|| {
            while alive() && !run.full() {
                let at = next.fetch_add(1, Relaxed);
                let Some(f) = files.get(at) else { break };
                run.one(run.before + at, f, found);
                run.read.fetch_add(1, Relaxed);
                let due = told.try_lock().is_ok_and(|mut t| (t.elapsed() >= TICK).then(|| *t = Instant::now()).is_some());
                if due && alive() {
                    run.report(&lock(&run.hits), found);
                }
            }
        });
        self.before += files.len();
    }

    fn one(&self, at: usize, f: &Candidate, found: &(impl Fn(Progress) + Sync)) {
        let known = lock(self.cache).may_hold(&f.path, f.stamp, &self.query.needles);
        if known == Some(false) {
            return;
        }
        let Some(doc) = extract::text(&f.path) else { return };
        if known.is_none() {
            let bloom = bloom(&doc.text);
            lock(self.cache).put(&f.path, f.stamp, bloom);
        }
        let Some((start, end)) = self.query.find(&doc.text) else { return };
        let hit = Hit { path: f.path.clone(), plain: doc.lines, snippet: snippet::snippet(&doc.text, start, end) };
        let mut hits = lock(&self.hits);
        if hits.len() >= LIMIT {
            return;
        }
        let place = hits.partition_point(|x| x.0 < at);
        hits.insert(place, (at, hit));
        self.count.store(hits.len(), Relaxed);
        // under the lock: a later report never has fewer
        self.report(&hits, found);
    }

    fn into_hits(self) -> Vec<Hit> {
        self.hits.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().map(|x| x.1).collect()
    }
}

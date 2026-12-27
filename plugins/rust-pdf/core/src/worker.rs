//! Threads that draw pages and read their text, so that the window never waits. One thread, one job after the other, always the
//! one that is wanted most now: a new list of wishes replaces the old one.
use crate::draw::{Image, View, draw};
use crate::links::{Entry, Link, Links};
use crate::mark::Mark;
use crate::text::{Text, read};
use crate::{File, file::guarded};
use hayro::{RenderCache, hayro_interpret::InterpreterSettings};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

pub type Marks = Arc<Vec<Mark>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Draw(View, Marks),
    /// The text and the links of a page.
    Text(usize),
    Contents,
}

pub enum Done {
    /// None: the page cannot be drawn.
    Draw(View, Marks, Option<Image>),
    Text(usize, Text, Vec<Link>),
    Contents(Vec<Entry>, Option<String>),
}

pub struct Order { pub file: Arc<File>, pub job: Job }

#[derive(Default)]
struct Shared { orders: VecDeque<Order>, now: Option<(u64, Job)>, end: bool }

pub struct Worker { shared: Arc<(Mutex<Shared>, Condvar)> }

/// Pages drawn with one cache; letters and pictures collect in it.
const PAGES: usize = 60;

impl Worker {
    /// `done` is called on the worker's thread.
    pub fn new(settings: InterpreterSettings, done: impl Fn(u64, Done) + Send + 'static) -> Worker {
        let shared: Arc<(Mutex<Shared>, Condvar)> = Arc::default();
        let mine = shared.clone();
        // pages may nest their drawings deeply
        let _ = std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
            let mut next = take(&mine, None);
            while let Some(o) = next.take() {
                let (file, id) = (o.file.clone(), o.file.id);
                let (cache, links) = (RenderCache::new(), Links::new(&file));
                let mut order = Some(o);
                for _ in 0..PAGES {
                    let Some(o) = order.take() else { break };
                    done(id, run(&file, &cache, &settings, &links, o.job));
                    order = take(&mine, Some(id));
                }
                next = order.or_else(|| take(&mine, None));
            }
        });
        Worker { shared }
    }

    /// Replaces everything that has not begun yet. What is being worked on is not begun anew.
    pub fn want(&self, orders: Vec<Order>) {
        let (m, c) = &*self.shared;
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        s.orders = orders.into_iter().filter(|o| s.now.as_ref().is_none_or(|(id, j)| *id != o.file.id || *j != o.job)).collect();
        drop(s);
        c.notify_one();
    }

    pub fn add(&self, order: Order) {
        let (m, c) = &*self.shared;
        m.lock().unwrap_or_else(|e| e.into_inner()).orders.push_back(order);
        c.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let (m, c) = &*self.shared;
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        s.end = true;
        s.orders.clear();
        c.notify_all();
    }
}

/// The next order. With `only`, None as soon as the next one is not about that file, or there is none: the file and what was
/// kept of it are let go before the thread sleeps.
fn take(shared: &(Mutex<Shared>, Condvar), only: Option<u64>) -> Option<Order> {
    let (m, c) = shared;
    let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        s.now = None;
        if s.end {
            return None;
        }
        match (s.orders.front().map(|o| o.file.id), only) {
            (Some(id), Some(only)) if id != only => return None,
            (Some(_), _) => {
                let o = s.orders.pop_front();
                s.now = o.as_ref().map(|o| (o.file.id, o.job.clone()));
                return o;
            }
            (None, Some(_)) => {
                // scrolling asks again soon: the cache is worth a short wait
                let (now, late) = c.wait_timeout(s, std::time::Duration::from_secs(3)).unwrap_or_else(|e| e.into_inner());
                if late.timed_out() && now.orders.is_empty() {
                    return None;
                }
                s = now;
            }
            (None, None) => s = c.wait(s).unwrap_or_else(|e| e.into_inner()),
        }
    }
}

fn run<'a>(file: &'a File, cache: &RenderCache<'a>, settings: &InterpreterSettings, links: &Links<'a>, job: Job) -> Done {
    match job {
        Job::Draw(v, marks) => {
            let i = draw(file, cache, settings, v, &marks);
            Done::Draw(v, marks, i)
        }
        Job::Text(p) => Done::Text(p, read(file, p), links.of_page(p)),
        Job::Contents => Done::Contents(links.contents(), guarded(|| links.title()).flatten()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Turn, text::tests::sample};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn orders_come_back_in_turn_and_from_two_files() {
        let f = Arc::new(File::new(Arc::new(sample(&["one", "two"])), "").unwrap());
        let g = Arc::new(File::new(Arc::new(sample(&["other"])), "").unwrap());
        let (tx, rx) = channel();
        let w = Worker::new(InterpreterSettings::default(), move |id, d| _ = tx.send((id, d)));
        let o = |f: &Arc<File>, job| Order { file: f.clone(), job };
        let v = View::whole(&f, 1, Turn::default(), 0.5).unwrap();
        w.want(vec![o(&f, Job::Draw(v, Marks::default())), o(&g, Job::Text(0)), o(&f, Job::Text(0)), o(&f, Job::Contents)]);
        let next = || rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(next(), (id, Done::Draw(d, _, Some(i))) if id == f.id && d == v && i.w == 200));
        assert!(matches!(next(), (id, Done::Text(0, t, _)) if id == g.id && t.string(0, 9) == "other"));
        assert!(matches!(next(), (id, Done::Text(0, t, _)) if id == f.id && t.string(0, 9) == "one"));
        assert!(matches!(next(), (id, Done::Contents(c, None)) if id == f.id && c.is_empty()));
        drop(w);
        assert!(rx.recv_timeout(Duration::from_secs(20)).is_err(), "the thread has ended");
    }
}

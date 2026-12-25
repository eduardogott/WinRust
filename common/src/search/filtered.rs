//! Asking the services a text with filters. A drive answers after about a second at the latest, with what it has looked at so
//! far, and remembers it: it is asked again until it has seen every file whose name fits.
use super::{ask_excluding, excludes, filter::{LOOKED, Order, Query}, pin_first, pins, sort_paths};
use std::{fs, os::windows::fs::MetadataExt, thread, time::Duration};

/// How often a drive is asked at most: about a minute. A disk that is slower than that keeps its partial answer.
pub const ROUNDS: u32 = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub paths: Vec<String>,
    /// Matches the services did not name (100 a page).
    pub more: u64,
    /// Files looked at, of those whose names fit.
    pub done: u64,
    pub total: u64,
    /// Some service answered at all.
    pub answered: bool,
    /// A service from before filters answered: it cannot find anything.
    pub old: bool,
}

struct Drive {
    letter: char,
    reply: Reply,
    open: bool, // worth asking again
    stalls: u32,
}

#[derive(Debug, Default, PartialEq)]
struct Reply {
    paths: Vec<String>,
    more: u64,
    looked: Option<(u64, u64)>,
    came: bool,
}

/// The paths, the "... N more" and the "... looked at" line of a reply.
fn read(text: &str) -> Reply {
    let mut r = Reply { came: true, ..Reply::default() };
    for l in text.lines().filter(|l| !l.is_empty()) {
        if let Some(n) = l.strip_prefix(LOOKED) {
            r.looked = n.split_once(" of ").and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        } else if let Some(n) = l.strip_prefix("... ") {
            r.more = n.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        } else {
            r.paths.push(l.to_string());
        }
    }
    r
}

/// Every drive's matches. `sofar` gets each incomplete answer; `alive` turning false (the user typed on) stops the asking.
pub fn ask_filtered(q: &str, query: &Query, drives: &[char], rounds: u32, alive: impl Fn() -> bool, sofar: impl Fn(&Found)) -> Found {
    let (rules, pins) = (excludes(), pins());
    let mut all: Vec<Drive> = drives.iter().map(|&letter| Drive { letter, reply: Reply::default(), open: true, stalls: 0 }).collect();
    for round in 1.. {
        thread::scope(|s| {
            for d in all.iter_mut().filter(|d| d.open) {
                let rules = &rules;
                s.spawn(move || {
                    let before = d.reply.looked;
                    d.open = false;
                    if let Some(Ok(text)) = ask_excluding(d.letter, q, rules) {
                        d.reply = read(&text);
                        // not one file more: a newer search took the round, or this disk gives no more
                        d.stalls = if before == d.reply.looked { d.stalls + 1 } else { 0 };
                        d.open = d.stalls < 3 && d.reply.looked.is_some_and(|(done, total)| done < total);
                    }
                });
            }
        });
        let found = merge(&all, query, &pins);
        if round >= rounds || !alive() || !all.iter().any(|d| d.open) {
            return found;
        }
        sofar(&found);
        thread::sleep(Duration::from_millis(50)); // the service turned to a newer search at once: do not spin
    }
    unreachable!()
}

fn merge(all: &[Drive], query: &Query, pins: &[String]) -> Found {
    let mut f = Found::default();
    let with_rows = all.iter().filter(|d| !d.reply.paths.is_empty()).count();
    for Drive { reply: r, .. } in all {
        f.paths.extend(r.paths.iter().cloned());
        f.more += r.more;
        let (done, total) = r.looked.unwrap_or_default();
        (f.done, f.total) = (f.done + done, f.total + total);
        f.answered |= r.came;
        f.old |= r.came && r.looked.is_none();
    }
    let name = query.terms.join(" ");
    match query.order() {
        Some(order) if with_rows > 1 => f.paths.sort_by_cached_key(|p| {
            let m = fs::symlink_metadata(p).ok(); // each drive has sent its own first ones: at most 100 a drive are read
            std::cmp::Reverse(m.map_or(0, |m| if order == Order::Biggest { m.len() } else { m.last_write_time() }))
        }),
        Some(_) => {} // one drive's order stands
        None => sort_paths(&mut f.paths, &name),
    }
    pin_first(&mut f.paths, &name, pins, |_| false); // a pin the services did not name may not fit the filters
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::filter;

    #[test]
    fn replies() {
        let r = read("C:\\a\nC:\\b\n... 1200 more (page:2)\n... looked at 5 of 10\n");
        assert_eq!((r.paths.len(), r.more, r.looked), (2, 1200, Some((5, 10))));
        assert_eq!(read("").looked, None, "a service from before filters finds nothing and says nothing");
        assert_eq!(read("... looked at x of 10\n").looked, None);
    }

    #[test]
    fn drives_are_put_together() {
        let d = |letter, text| Drive { letter, reply: read(text), open: false, stalls: 0 };
        let q = |s: &str| filter::parse(s, &crate::search::when::Clock::system()).unwrap();
        let all = [d('C', "C:\\x\\note.txt\n... looked at 3 of 3\n"), d('D', "D:\\note.exe\n... looked at 1 of 4\n"), Drive { letter: 'E', reply: Reply::default(), open: false, stalls: 0 }];
        let f = merge(&all, &q("note size:>1"), &[]);
        assert_eq!((f.paths[0].as_str(), f.done, f.total, f.answered, f.old), (r"D:\note.exe", 4, 7, true, false));
        assert!(merge(&[d('C', "")], &q("size:>1"), &[]).old);
        assert!(!merge(&all[2..], &q("size:>1"), &[]).answered);
        let one = [d('C', "C:\\b.txt\nC:\\a.exe\n... looked at 3 of 3\n")];
        assert_eq!(merge(&one, &q("size:>1"), &[]).paths[0], r"C:\b.txt", "the order of the service is kept");
    }
}

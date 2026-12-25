//! What was in the startup list the last time somebody looked, so that a new entry can be told from an old one. No Windows calls here.
mod store;

use std::collections::{BTreeMap, BTreeSet};
pub use store::update;
use winrust_common::autostart::Source;

const HEAD: &str = "winrust-startup-seen 1";
const MAX_FILE: usize = 4 << 20;

/// One entry as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    pub name: String,
    /// See `entry::program_of`.
    pub program: String,
    pub on: bool,
    /// Worth telling about: not ours, not a one-time entry, not Windows itself.
    pub notable: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Known {
    program: String,
    /// Found since the window was last looked at.
    fresh: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The places that were read at least once. The first look at a place is silent.
    places: BTreeSet<Source>,
    known: BTreeMap<(Source, String), Known>,
}

pub type Key = (Source, String);

impl Seen {
    /// Takes over the present state and returns the entries that are new and switched on. A place that could not be read
    /// (None) keeps what is known about it; else everything in it would look new the next time.
    pub fn advance(&mut self, now: Vec<(Source, Option<Vec<Now>>)>) -> Vec<Key> {
        let mut news = vec![];
        for (source, list) in now {
            let Some(list) = list else { continue };
            let before = !self.places.insert(source);
            let mut present = BTreeMap::new();
            for e in list {
                let key = (source, e.name);
                let (fresh, new) = match self.known.get(&key) {
                    Some(k) if k.program == e.program => (k.fresh, false),
                    _ => (before && e.notable, before && e.notable),
                };
                if new && e.on {
                    news.push(key.clone());
                }
                present.insert(key, Known { program: e.program, fresh });
            }
            self.known.retain(|k, _| k.0 != source);
            self.known.append(&mut present);
        }
        news
    }

    /// Nothing new about this one (or about its whole place, which is looked at for the first time).
    fn knows(&self, source: Source, name: &str, program: &str) -> bool {
        !self.places.contains(&source) || self.known.get(&(source, name.to_string())).is_some_and(|k| k.program == program)
    }

    /// The entries nobody has seen in the window yet; now they have been.
    pub fn take_fresh(&mut self) -> Vec<Key> {
        self.known.iter_mut().filter(|(_, k)| std::mem::take(&mut k.fresh)).map(|(key, _)| key.clone()).collect()
    }

    pub fn format(&self) -> String {
        let mut out = format!("{HEAD}\n");
        for s in &self.places {
            out += &format!("place\t{}\n", s.id());
        }
        for ((source, name), k) in &self.known {
            out += &format!("{}\t{}\t{}\t{}\n", source.id(), if k.fresh { "new" } else { "old" }, escape(name), escape(&k.program));
        }
        out
    }

    /// A file of another version or a damaged one counts as none: the next look is a silent first one.
    pub fn parse(text: &str) -> Seen {
        let mut seen = Seen::default();
        let mut lines = text.lines();
        if text.len() > MAX_FILE || lines.next() != Some(HEAD) {
            return seen;
        }
        for line in lines {
            let f: Vec<&str> = line.split('\t').collect();
            match f[..] {
                ["place", id] => seen.places.extend(Source::from_id(id)),
                [id, state @ ("new" | "old"), name, program] => {
                    if let Some(source) = Source::from_id(id) {
                        seen.known.insert((source, unescape(name)), Known { program: unescape(program), fresh: state == "new" });
                    }
                }
                _ => {}
            }
        }
        seen
    }
}

/// Names come from the registry and may hold anything; a line stays a line.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out += r"\\",
            '\t' => out += r"\t",
            '\n' => out += r"\n",
            '\r' => out += r"\r",
            c => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        out.push(match (c, if c == '\\' { chars.next() } else { None }) {
            ('\\', Some('t')) => '\t',
            ('\\', Some('n')) => '\n',
            ('\\', Some('r')) => '\r',
            ('\\', Some(other)) => other,
            _ => c,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Source::*;

    fn e(name: &str, program: &str) -> Now {
        Now { name: name.into(), program: program.into(), on: true, notable: true }
    }

    fn run(list: Vec<Now>) -> Vec<(Source, Option<Vec<Now>>)> {
        vec![(HkcuRun, Some(list))]
    }

    #[test]
    fn the_first_look_is_silent_then_only_new_ones_count() {
        let mut s = Seen::default();
        assert!(s.advance(run(vec![e("a", "a.exe"), e("b", "b.exe")])).is_empty());
        assert!(s.take_fresh().is_empty());
        assert!(s.advance(run(vec![e("a", "a.exe")])).is_empty(), "one that went is no news");
        assert_eq!(s.advance(run(vec![e("a", "a.exe"), e("b", "b.exe")])), [(HkcuRun, "b".into())], "back again is");
        assert_eq!(s.advance(run(vec![e("a", "bad.exe"), e("b", "b.exe")])), [(HkcuRun, "a".into())], "another program under an old name");
        assert!(s.advance(run(vec![e("a", "bad.exe"), e("b", "b.exe")])).is_empty(), "told once");
        assert_eq!(s.take_fresh(), [(HkcuRun, "a".into()), (HkcuRun, "b".into())]);
        assert!(s.take_fresh().is_empty());
    }

    #[test]
    fn a_place_that_cannot_be_read_forgets_nothing() {
        let mut s = Seen::default();
        s.advance(vec![(Task, Some(vec![e(r"\t", "t.exe")])), (HkcuRun, None)]);
        let before = s.clone();
        assert!(s.advance(vec![(Task, None)]).is_empty());
        assert_eq!(s, before);
        assert!(s.advance(vec![(Task, Some(vec![e(r"\t", "t.exe")]))]).is_empty());
        assert!(s.advance(run(vec![e("a", "a.exe")])).is_empty(), "first look at a place that failed before");
    }

    #[test]
    fn only_running_and_notable_ones_are_told() {
        let mut s = Seen::default();
        s.advance(run(vec![]));
        let off = Now { on: false, ..e("off", "x") };
        let ours = Now { notable: false, ..e("ours", "x") };
        assert!(s.advance(run(vec![off, ours])).is_empty());
        assert_eq!(s.take_fresh(), [(HkcuRun, "off".into())], "marked in the window all the same");
    }

    #[test]
    fn the_file_keeps_everything() {
        let mut s = Seen::default();
        s.advance(vec![(HkcuRun, Some(vec![])), (Service, Some(vec![e("svc", "s.exe")]))]);
        s.advance(run(vec![e("tab\there", r"c:\t\n.exe"), e("line\r\nplace\ttask", ""), e("", "я")]));
        assert_eq!(Seen::parse(&s.format()), s);
        assert_eq!(s.format().lines().count(), 1 + 2 + 4);
    }

    #[test]
    fn a_damaged_file_is_a_first_look() {
        for bad in ["", "x", "winrust-startup-seen 2\nplace\ttask\n", "\u{0}\u{0}"] {
            assert_eq!(Seen::parse(bad), Seen::default());
        }
        let odd = format!("{HEAD}\nplace\tnowhere\nplace\ttask\ntask\told\ta\ntask\tmaybe\ta\tb\ntask\told\tn\\\tp\n\nx\n");
        let s = Seen::parse(&odd);
        assert_eq!((s.places.len(), s.known.len()), (1, 1));
        assert_eq!(unescape(r"a\"), r"a\");
    }
}

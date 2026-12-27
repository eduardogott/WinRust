//! The last results, in %LOCALAPPDATA%\WinRust\network-speed.tsv: when, the numbers and the network card. Never an address.
//! The text may be damaged or anybody's.
use std::io::Read;
use std::path::PathBuf;

pub const RECORD: &str = "network-speed";
pub const KEEP: usize = 50;
const MAX_FILE: u64 = 64 * 1024;
const MAX_NAME: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Unix seconds.
    pub time: u64,
    /// ms
    pub ping: f64,
    pub jitter: f64,
    /// Mbit/s
    pub down: f64,
    pub up: f64,
    pub adapter: String,
}

/// Oldest first, at most `KEEP`.
pub fn parse(text: &str) -> Vec<Entry> {
    let number = |s: Option<&str>| s?.parse::<f64>().ok().filter(|v| v.is_finite() && (0.0..1e9).contains(v));
    let mut all: Vec<Entry> = text.lines().filter_map(|line| {
        let mut f = line.split('\t');
        Some(Entry { time: f.next()?.parse().ok()?, ping: number(f.next())?, jitter: number(f.next())?, down: number(f.next())?, up: number(f.next())?, adapter: clean(f.next().unwrap_or_default()) })
    }).collect();
    all.drain(..all.len().saturating_sub(KEEP));
    all
}

fn clean(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect()
}

pub fn to_text(all: &[Entry]) -> String {
    all[all.len().saturating_sub(KEEP)..].iter().map(|e| format!("{}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{}\n", e.time, e.ping, e.jitter, e.down, e.up, clean(&e.adapter))).collect()
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\network-speed.tsv"))
}

pub fn load() -> Vec<Entry> {
    let mut text = Vec::new();
    if let Some(f) = file().and_then(|p| std::fs::File::open(p).ok()) {
        let _ = f.take(MAX_FILE).read_to_end(&mut text);
    }
    parse(&String::from_utf8_lossy(&text))
}

/// False: it could not be written. Nothing is written while the user keeps the switch off.
pub fn add(entry: Entry) -> bool {
    if !winrust_common::records::remember(RECORD) {
        return true;
    }
    let mut all = load();
    all.push(entry);
    file().is_some_and(|p| winrust_common::style::write_atomic_bytes(&p, to_text(&all).as_bytes()).is_ok())
}

pub fn clear() -> bool {
    file().is_some_and(|p| match std::fs::remove_file(p) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(time: u64) -> Entry {
        Entry { time, ping: 12.5, jitter: 1.0, down: 93.25, up: 18.0, adapter: "Wi-Fi".into() }
    }

    #[test]
    fn the_last_fifty_go_there_and_back() {
        let all: Vec<Entry> = (0..60).map(entry).collect();
        let back = parse(&to_text(&all));
        assert_eq!((back.len(), back[0].time, back[49].time), (50, 10, 59));
        assert_eq!(back[49], entry(59));
    }

    #[test]
    fn a_damaged_file_is_no_error() {
        let text = "junk\n1\t2\n-1\t1\t1\t1\t1\tx\n5\tNaN\t1\t1\t1\tx\n6\t1\tinf\t1\t1\n7\t1\t1\t1\t1\n8\t1\t1\t1\t1\ta\u{7}b\n";
        let back = parse(text);
        assert_eq!(back.iter().map(|e| (e.time, e.adapter.as_str())).collect::<Vec<_>>(), [(7, ""), (8, "ab")]);
        assert_eq!(parse(&to_text(&[Entry { adapter: "a\tb\nc".repeat(100), ..entry(1) }]))[0].adapter.len(), MAX_NAME);
    }
}

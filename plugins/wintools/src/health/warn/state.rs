//! What is kept between two looks, in %LOCALAPPDATA%\WinRust\drive-health.tsv. A drive is known by a hash of its serial
//! number, never the number. The text may be damaged or anybody's: a line that does not read is dropped. Pure.
use super::compare::{Kind, Reading, Told};
use crate::health::verdict::Level;
use sha2::{Digest, Sha256};

pub const MAX_DRIVES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub key: String,
    /// Unix seconds of the last reading.
    pub seen: u64,
    pub reading: Reading,
    pub told: Vec<Told>,
}

#[derive(Debug, Default, PartialEq)]
pub struct State {
    /// Unix seconds of the last look; 0: never.
    pub checked: u64,
    pub drives: Vec<Drive>,
}

/// Without a serial number the model and size have to do.
pub fn key(serial: &str, model: &str, bytes: u64) -> String {
    let what = if serial.is_empty() { format!("model\0{model}\0{bytes}") } else { format!("serial\0{serial}") };
    Sha256::digest(what.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn level(n: u64) -> Option<Level> {
    [Level::Unknown, Level::Good, Level::Watch, Level::Replace].get(n as usize).copied()
}

pub fn parse(text: &str) -> State {
    let mut state = State::default();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let numbers = |from: usize| f.get(from..).and_then(|f| f.iter().map(|s| s.parse::<u64>().ok()).collect::<Option<Vec<u64>>>());
        let key = |k: &str| (k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit())).then(|| k.to_string());
        match f[0] {
            "checked" => state.checked = numbers(1).and_then(|n| n.first().copied()).unwrap_or(0),
            "drive" => {
                let (Some(key), Some(n)) = (f.get(1).and_then(|k| key(k)), numbers(2)) else { continue };
                let &[seen, l, reallocated, pending, uncorrectable, media_errors, wear] = &n[..] else { continue };
                let (Some(level), Ok(wear)) = (level(l), u8::try_from(wear)) else { continue };
                if state.drives.len() < MAX_DRIVES && state.drives.iter().all(|d| d.key != key) {
                    state.drives.push(Drive { key, seen, reading: Reading { level, reallocated, pending, uncorrectable, media_errors, wear, ..Reading::default() }, told: Vec::new() });
                }
            }
            "told" => {
                let (Some(key), Some(n)) = (f.get(1).and_then(|k| key(k)), numbers(2)) else { continue };
                let &[kind, value, when] = &n[..] else { continue };
                let (Some(&kind), Some(d)) = (Kind::ALL.get(kind as usize), state.drives.iter_mut().find(|d| d.key == key)) else { continue };
                if d.told.iter().all(|t| t.kind != kind) {
                    d.told.push(Told { kind, value, when });
                }
            }
            _ => {}
        }
    }
    state
}

/// The most recently seen drives, up to the limit.
pub fn to_text(state: &State) -> String {
    let mut drives: Vec<&Drive> = state.drives.iter().collect();
    drives.sort_by_key(|d| std::cmp::Reverse(d.seen));
    let mut out = format!("checked\t{}\n", state.checked);
    for d in drives.into_iter().take(MAX_DRIVES) {
        let r = &d.reading;
        out += &format!("drive\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", d.key, d.seen, r.level as u8, r.reallocated, r.pending, r.uncorrectable, r.media_errors, r.wear);
        for t in &d.told {
            out += &format!("told\t{}\t{}\t{}\t{}\n", d.key, t.kind as u8, t.value, t.when);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(key: &str, seen: u64) -> Drive {
        let reading = Reading { level: Level::Watch, reallocated: 8, pending: 1, uncorrectable: 2, media_errors: 3, wear: 81, ..Reading::default() };
        Drive { key: key.into(), seen, reading, told: vec![Told { kind: Kind::Hot, value: 2, when: 9 }, Told { kind: Kind::Critical, value: 5, when: 7 }] }
    }

    #[test]
    fn what_is_kept_comes_back() {
        let state = State { checked: 55, drives: vec![drive(&key("S1", "", 0), 55), drive(&key("", "Stick", 16), 54)] };
        assert_eq!(parse(&to_text(&state)), state);
        assert!(!to_text(&state).contains("S1"), "never the serial");
    }

    #[test]
    fn keys_tell_drives_apart() {
        assert_eq!(key("A", "x", 1), key("A", "y", 2), "the serial alone");
        assert_ne!(key("A", "x", 1), key("B", "x", 1));
        assert_ne!(key("", "x", 1), key("", "x", 2));
        assert_eq!(key("", "x", 1).len(), 16);
    }

    #[test]
    fn a_damaged_file_starts_anew() {
        for text in ["", "\0\0\0", "drive", "drive\tzz\t1\t1\t0\t0\t0\t0\t0", "drive\t0123456789abcdef\t1\t9\t0\t0\t0\t0\t0", "drive\t0123456789abcdef\t1\t1\t0\t0\t0\t0\t999", "told\t0123456789abcdef\t1\t1\t1"] {
            assert_eq!(parse(text), State::default(), "{text:?}");
        }
        let odd = "checked\tx\ndrive\t0123456789abcdef\t1\t1\t0\t0\t0\t0\t0\ntold\t0123456789abcdef\t99\t1\t1\n";
        assert_eq!((parse(odd).checked, parse(odd).drives[0].told.len()), (0, 0));
    }

    #[test]
    fn many_drives_are_bounded_to_the_latest() {
        let state = State { checked: 1, drives: (0..100).map(|i| drive(&key(&i.to_string(), "", 0), i)).collect() };
        let back = parse(&to_text(&state));
        assert_eq!((back.drives.len(), back.drives[0].seen, back.drives.last().unwrap().seen), (MAX_DRIVES, 99, 36));
    }
}

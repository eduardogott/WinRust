//! What earlier searches learned about each file, so a file that cannot hold a word is not opened again.
use super::fold;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

const BLOOM_MAX: usize = 4 << 10;
// A new number when `extract` finds text in files it used to take for empty, or `bloom` changes: the old cache would go on
// hiding them.
const MAGIC: &[u8; 8] = b"RSTXT003";
// shortcut: entries of deleted files stay; a nearly full cache starts over when it is next read.
const CACHE_MAX: usize = 512 << 20;

/// Which three-byte sequences a folded text holds, one bit each: about 4 bits per different sequence, so some false yes and
/// never a false no.
pub(super) fn bloom(text: &str) -> Vec<u8> {
    if text.is_empty() {
        return vec![]; // nothing can be found in it
    }
    let mut b = vec![0u8; BLOOM_MAX];
    let (mut window, mut seen) = (0u32, 0usize);
    let mut push = |x: u8| {
        window = (window >> 8) | (x as u32) << 16; // little end first, as `slot` reads a needle
        seen += 1;
        if seen >= 3 {
            let (byte, bit) = slot(window, BLOOM_MAX);
            b[byte] |= bit;
        }
    };
    // most of most files is ASCII: it goes byte by byte, without decoding
    let (bytes, mut i) = (text.as_bytes(), 0);
    while i < bytes.len() {
        if bytes[i].is_ascii() {
            push(bytes[i].to_ascii_lowercase());
            i += 1;
        } else {
            let Some(c) = text[i..].chars().next() else { break };
            i += c.len_utf8();
            fold(c).encode_utf8(&mut [0; 4]).bytes().for_each(&mut push);
        }
    }
    // one or two bytes still hold a short word: a zeroed bloom says "maybe", an empty one would say "never"
    if seen < 3 {
        return vec![0u8; 16];
    }
    // the set bits count the different sequences; OR-ing the halves together keeps every bit where slot() looks for it
    let used: u32 = b.iter().map(|x| x.count_ones()).sum();
    let len = (used as usize / 2).next_power_of_two().clamp(16, BLOOM_MAX);
    let mut small = vec![0u8; len];
    for (i, x) in b.iter().enumerate() {
        small[i % len] |= x;
    }
    small
}

fn slot(t: u32, len: usize) -> (usize, u8) {
    let h = (t.wrapping_mul(0x9E37_79B1) >> 8) as usize & (len * 8 - 1);
    (h / 8, 1 << (h % 8))
}

/// %LOCALAPPDATA%\rs-search\content.bin, written only after a search: nothing runs in the background.
#[derive(Default)]
pub(super) struct Cache {
    files: HashMap<String, ((u64, u64), Vec<u8>)>,
    size: usize, // bytes it takes on disk
    dirty: bool,
    pub(super) loaded: bool, // holds what is on disk: only then may it be written back
    on_disk: bool,           // there was a file when it was read or written
}

impl Cache {
    /// None: unknown or changed since. `needles`: folded words that must all be there. An empty bloom is a file without text.
    pub(super) fn may_hold(&self, path: &str, stamp: (u64, u64), needles: &[String]) -> Option<bool> {
        let (at, b) = self.files.get(path)?;
        let has = |w: &[u8]| {
            let (byte, bit) = slot(u32::from_le_bytes([w[0], w[1], w[2], 0]), b.len());
            b[byte] & bit != 0
        };
        (*at == stamp).then(|| !b.is_empty() && needles.iter().all(|n| n.as_bytes().windows(3).all(has)))
    }

    pub(super) fn put(&mut self, path: &str, stamp: (u64, u64), bloom: Vec<u8>) {
        let add = 24 + path.len() + bloom.len();
        let old = self.files.get(path).map_or(0, |(_, b)| 24 + path.len() + b.len());
        // a whole disk must not take the memory of the machine
        if self.size - old + add > CACHE_MAX - MAGIC.len() {
            return;
        }
        self.size = self.size - old + add;
        self.files.insert(path.to_string(), (stamp, bloom));
        self.dirty = true;
    }

    pub(super) fn to_bytes(&self) -> Vec<u8> {
        // sized at once: the cache can be hundreds of MB, and a Vec that doubles holds up to three times that while it copies
        let mut out = Vec::with_capacity(MAGIC.len() + self.size);
        out.extend(MAGIC);
        for (path, ((time, size), b)) in &self.files {
            out.extend((path.len() as u32).to_le_bytes());
            out.extend((b.len() as u32).to_le_bytes());
            out.extend(time.to_le_bytes());
            out.extend(size.to_le_bytes());
            out.extend(path.as_bytes());
            out.extend(b);
        }
        out
    }

    /// A damaged file only loses what follows the damage.
    pub(super) fn from_bytes(data: &[u8]) -> Cache {
        let mut c = Cache::default();
        let Some(mut d) = data.strip_prefix(MAGIC) else { return c };
        while let Some((head, rest)) = d.split_at_checked(24) {
            let num = |at: usize, n: usize| head[at..at + n].iter().rev().fold(0u64, |v, &b| v << 8 | b as u64);
            let (path, blen) = (num(0, 4) as usize, num(4, 4) as usize);
            let Some((path, rest)) = rest.split_at_checked(path) else { break };
            let Some((b, rest)) = rest.split_at_checked(blen) else { break };
            // slot() needs a power of two
            if !(b.is_empty() || b.len().is_power_of_two()) {
                break;
            }
            c.put(&String::from_utf8_lossy(path), (num(8, 8), num(16, 8)), b.to_vec());
            d = rest;
        }
        c.dirty = false;
        c
    }

    pub(super) fn file() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"rs-search\content.bin"))
    }

    pub(super) fn load() -> Cache {
        Cache { loaded: true, on_disk: Self::file().is_some_and(|f| f.exists()), ..Self::read() }
    }

    /// Settings deleted the file since: what is in memory must not bring it back.
    pub(super) fn cleared(&self, f: Option<&Path>) -> bool {
        self.on_disk && f.is_some_and(|f| fs::exists(f).is_ok_and(|there| !there))
    }

    fn read() -> Cache {
        let nearly_full = (CACHE_MAX / 8 * 7) as u64;
        let read = |f: PathBuf| fs::metadata(&f).is_ok_and(|m| m.len() <= nearly_full).then(|| fs::read(f).ok()).flatten();
        Self::file().and_then(read).map_or_else(Cache::default, |d| Self::from_bytes(&d))
    }

    pub(super) fn save(&mut self) {
        if let Some(f) = Self::file().filter(|_| crate::records::remember("content")) {
            self.save_to(&f);
        }
    }

    /// Temp file and rename: a crash never leaves a torn cache.
    fn save_to(&mut self, f: &Path) {
        if self.cleared(Some(f)) {
            *self = Cache::default();
        }
        if self.dirty && self.loaded && crate::style::write_atomic_bytes(f, &self.to_bytes()).is_ok() {
            (self.dirty, self.on_disk) = (false, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(w: &str) -> Vec<String> {
        vec![w.chars().map(fold).collect()]
    }

    #[test]
    fn a_bloom_never_says_no_to_what_is_there() {
        let text = "Το ΟΔΟΣ οδος Straße ẞ İstanbul Привет ſ K needle";
        let mut c = Cache::default();
        c.put("a", (1, 1), bloom(text));
        for w in ["οδοσ", "ΟΔΟς", "straße", "STRAẞE", "привет", "ПРИВЕТ", "needle", "NeEdLe", "s K n"] {
            assert_eq!(c.may_hold("a", (1, 1), &need(w)), Some(true), "{w}");
        }
        assert_eq!(c.may_hold("a", (1, 1), &need("haystack")), Some(false));
        assert_eq!(c.may_hold("a", (1, 1), &[need("needle"), need("haystack")].concat()), Some(false), "all of them");
        assert_eq!(c.may_hold("a", (1, 2), &need("needle")), None, "a changed file is read again");
        assert_eq!(bloom("ab").len(), 16);
        assert!(bloom("").is_empty());
    }

    #[test]
    fn saved_and_read_back_and_damage_is_survived() {
        let mut c = Cache::default();
        c.put("C:\\a.txt", (1, 2), bloom("hello there"));
        c.put("C:\\a.txt", (1, 3), bloom("hello there"));
        let saved = c.to_bytes();
        assert_eq!(saved.len(), MAGIC.len() + c.size);
        assert_eq!(Cache::from_bytes(&saved).may_hold("C:\\a.txt", (1, 3), &need("there")), Some(true));
        assert!(Cache::from_bytes(&saved[..20]).files.is_empty());
        let mut old = saved.clone();
        old[..8].copy_from_slice(b"RSTXT002");
        assert!(Cache::from_bytes(&old).files.is_empty());
    }

    #[test]
    fn a_cleared_cache_is_not_written_back_from_memory() {
        let f = std::env::temp_dir().join(format!("winrust-content-{}.bin", std::process::id()));
        let mut c = Cache { loaded: true, ..Cache::default() };
        c.put("C:\\a.txt", (1, 1), vec![1]);
        c.save_to(&f);
        assert!(f.exists() && !c.cleared(Some(&f)));
        fs::remove_file(&f).unwrap();
        c.put("C:\\b.txt", (1, 1), vec![1]);
        c.save_to(&f);
        assert!(!f.exists() && c.files.is_empty() && !c.loaded, "read again by the next search");
    }
}

//! The hosts file as lines that are kept exactly: only a line that is changed is written anew. Pure.
//! A file of bytes is held one unit per byte (whatever its code page), a UTF-16 file one unit per unit.
use std::net::IpAddr;

/// The block the "Turn off the junk" plugin adds and later takes out whole (plugins/debloat/src/catalog.rs).
pub const BLOCK_BEGIN: &str = "# >>> WinRust DNS block >>>";
pub const BLOCK_END: &str = "# <<< WinRust DNS block <<<";
pub const MOST_BYTES: usize = 32 << 20;
/// Windows reads no more names from one line.
pub const MOST_NAMES: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Bytes { bom: bool },
    Utf16 { big: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: Vec<u16>,
    end: &'static str,
    /// Inside the block of another tool: shown, never changed.
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub on: bool,
    pub address: String,
    pub names: Vec<String>,
    pub comment: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hosts {
    pub encoding: Encoding,
    pub lines: Vec<Line>,
    /// Half a unit at the end of a UTF-16 file.
    odd: Option<u8>,
    /// Every byte is valid UTF-8 (or it is UTF-16): a new comment may have any letters.
    pub unicode: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    Address,
    Name,
    TooManyNames,
    Comment,
}

pub fn valid_address(a: &str) -> bool {
    let (ip, zone) = match a.split_once('%') {
        Some((ip, z)) => (ip, Some(z)),
        None => (a, None),
    };
    let zone_ok = zone.is_none_or(|z| ip.contains(':') && !z.is_empty() && z.len() < 40 && z.bytes().all(|b| b.is_ascii_alphanumeric()));
    zone_ok && ip.parse::<IpAddr>().is_ok()
}

pub fn valid_name(n: &str) -> bool {
    let n = n.strip_suffix('.').unwrap_or(n);
    !n.is_empty() && n.len() <= 253 && n.split('.').all(|l| {
        !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

/// The entry a line holds, switched off or not; None for comments, blank lines and anything odd.
pub fn entry(line: &str) -> Option<Entry> {
    // a lone CR is a line end to some programs: such a line is left alone
    if line.contains(['\r', '\n', '\0']) {
        return None;
    }
    let s = line.trim_start_matches([' ', '\t']);
    let body = s.trim_start_matches('#');
    let on = body.len() == s.len();
    let (body, comment) = body.split_once('#').map_or((body, ""), |(b, c)| (b, c.trim()));
    let mut words = body.split_ascii_whitespace();
    let address = words.next().filter(|a| valid_address(a))?;
    let names: Vec<String> = words.map(String::from).collect();
    (!names.is_empty() && names.iter().all(|n| valid_name(n))).then(|| Entry { on, address: address.into(), names, comment: comment.into() })
}

/// What a person typed: the address, names separated by spaces or commas, a comment.
pub fn typed(on: bool, address: &str, names: &str, comment: &str) -> Result<Entry, Invalid> {
    let address = address.trim().to_string();
    if !valid_address(&address) {
        return Err(Invalid::Address);
    }
    let names: Vec<String> = names.split([' ', '\t', ',', ';']).filter(|n| !n.is_empty()).map(String::from).collect();
    if names.is_empty() || !names.iter().all(|n| valid_name(n)) {
        return Err(Invalid::Name);
    }
    if names.len() > MOST_NAMES {
        return Err(Invalid::TooManyNames);
    }
    let comment = comment.trim().to_string();
    if comment.chars().any(char::is_control) || comment.len() > 500 {
        return Err(Invalid::Comment);
    }
    Ok(Entry { on, address, names, comment })
}

const HASH: u16 = b'#' as u16;

fn blank(c: u16) -> bool {
    c == 32 || c == 9
}

impl Hosts {
    pub fn parse(bytes: &[u8]) -> Hosts {
        let (encoding, rest) = match bytes {
            [0xEF, 0xBB, 0xBF, r @ ..] => (Encoding::Bytes { bom: true }, r),
            [0xFF, 0xFE, r @ ..] => (Encoding::Utf16 { big: false }, r),
            [0xFE, 0xFF, r @ ..] => (Encoding::Utf16 { big: true }, r),
            r => (Encoding::Bytes { bom: false }, r),
        };
        let (units, odd, unicode): (Vec<u16>, Option<u8>, bool) = match encoding {
            Encoding::Bytes { .. } => (rest.iter().map(|&b| b as u16).collect(), None, std::str::from_utf8(rest).is_ok()),
            Encoding::Utf16 { big } => {
                let pairs = rest.as_chunks::<2>().0;
                let units = pairs.iter().map(|&p| if big { u16::from_be_bytes(p) } else { u16::from_le_bytes(p) }).collect();
                (units, (rest.len() % 2 == 1).then(|| rest[rest.len() - 1]), true)
            }
        };
        let mut lines: Vec<Line> = units.split_inclusive(|&c| c == 10).map(|l| {
            let (text, end) = match l {
                [t @ .., 13, 10] => (t, "\r\n"),
                [t @ .., 10] => (t, "\n"),
                t => (t, ""),
            };
            Line { text: text.to_vec(), end, locked: false }
        }).collect();
        let mut hosts_lines = Hosts { encoding, lines: vec![], odd, unicode };
        let mut inside = false;
        for l in &mut lines {
            let words = hosts_lines.decode(&l.text);
            inside |= words.trim() == BLOCK_BEGIN;
            l.locked = inside;
            inside &= words.trim() != BLOCK_END;
        }
        hosts_lines.lines = lines;
        hosts_lines
    }

    pub fn decode(&self, units: &[u16]) -> String {
        match self.encoding {
            Encoding::Bytes { .. } => String::from_utf8_lossy(&units.iter().map(|&u| u as u8).collect::<Vec<_>>()).into_owned(),
            Encoding::Utf16 { .. } => String::from_utf16_lossy(units),
        }
    }

    fn encode(&self, s: &str) -> Vec<u16> {
        match self.encoding {
            Encoding::Bytes { .. } => s.bytes().map(|b| b as u16).collect(),
            Encoding::Utf16 { .. } => s.encode_utf16().collect(),
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let big = matches!(self.encoding, Encoding::Utf16 { big: true });
        match self.encoding {
            Encoding::Bytes { bom: true } => out.extend([0xEF, 0xBB, 0xBF]),
            Encoding::Utf16 { big: true } => out.extend([0xFE, 0xFF]),
            Encoding::Utf16 { big: false } => out.extend([0xFF, 0xFE]),
            _ => {}
        }
        let wide = matches!(self.encoding, Encoding::Utf16 { .. });
        for l in &self.lines {
            for u in l.text.iter().copied().chain(l.end.bytes().map(u16::from)) {
                match wide {
                    false => out.push(u as u8),
                    true => out.extend(if big { u.to_be_bytes() } else { u.to_le_bytes() }),
                }
            }
        }
        out.extend(self.odd);
        out
    }

    pub fn entry_at(&self, i: usize) -> Option<Entry> {
        entry(&self.decode(&self.lines.get(i)?.text))
    }

    /// The numbers of the lines that hold an entry.
    #[cfg(test)]
    pub fn entries(&self) -> Vec<usize> {
        (0..self.lines.len()).filter(|&i| self.entry_at(i).is_some()).collect()
    }

    fn free(&self, i: usize) -> bool {
        self.lines.get(i).is_some_and(|l| !l.locked)
    }

    /// Switches an entry on or off by its '#' alone.
    pub fn toggle(&mut self, i: usize) {
        let Some(on) = self.entry_at(i).map(|e| e.on).filter(|_| self.free(i)) else { return };
        let off = self.encode("# ");
        let text = &mut self.lines[i].text;
        let at = text.iter().position(|&c| !blank(c)).unwrap_or(0);
        if on {
            text.splice(at..at, off);
        } else {
            let mut end = at;
            while text.get(end) == Some(&HASH) {
                end += 1;
            }
            while text.get(end).is_some_and(|&c| blank(c)) {
                end += 1;
            }
            text.drain(at..end);
        }
    }

    /// The units of a new line for `e`. An unchanged comment keeps its own bytes (and code page).
    fn write(&self, e: &Entry, old: Option<(&Entry, &[u16])>) -> Result<Vec<u16>, Invalid> {
        let kept = old.filter(|(o, _)| o.comment == e.comment && !o.comment.is_empty()).and_then(|(_, t)| {
            let start = t.iter().position(|&c| !blank(c) && c != HASH)?;
            let hash = start + t[start..].iter().position(|&c| c == HASH)?;
            let gap = t[..hash].iter().rposition(|&c| !blank(c)).map_or(0, |i| i + 1);
            Some(t[gap..].to_vec())
        });
        if kept.is_none() && !self.unicode && !e.comment.is_ascii() {
            return Err(Invalid::Comment);
        }
        let mut line = self.encode(&format!("{}{}{}{}", if e.on { "" } else { "# " }, e.address, if e.address.len() < 16 { "\t" } else { " " }, e.names.join(" ")));
        match kept {
            Some(c) => line.extend(c),
            None if !e.comment.is_empty() => line.extend(self.encode(&format!("\t# {}", e.comment))),
            None => {}
        }
        Ok(line)
    }

    pub fn change(&mut self, i: usize, e: &Entry) -> Result<(), Invalid> {
        let Some(old) = self.entry_at(i).filter(|_| self.free(i)) else { return Ok(()) };
        if old != *e {
            self.lines[i].text = self.write(e, Some((&old, &self.lines[i].text)))?;
        }
        Ok(())
    }

    /// Adds before the block of another tool, else at the end. The number of the new line.
    pub fn add(&mut self, e: &Entry) -> Result<usize, Invalid> {
        let text = self.write(e, None)?;
        let end = if self.lines.iter().any(|l| l.end == "\n") && !self.lines.iter().any(|l| l.end == "\r\n") { "\n" } else { "\r\n" };
        let at = self.lines.iter().position(|l| l.locked).unwrap_or(self.lines.len());
        if let Some(before) = at.checked_sub(1).and_then(|i| self.lines.get_mut(i)).filter(|l| l.end.is_empty()) {
            before.end = end;
        }
        self.lines.insert(at, Line { text, end, locked: false });
        Ok(at)
    }

    /// Removes these lines (the locked ones stay).
    pub fn remove(&mut self, which: &[usize]) {
        let gone: std::collections::HashSet<usize> = which.iter().copied().filter(|&i| self.free(i)).collect();
        let mut i = 0;
        self.lines.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
    }

    /// For the elevated step: every line of `new` is one that `old` has, a comment, blank or a valid entry, and the
    /// blocks of other tools are all still there.
    pub fn acceptable(old: &[u8], new: &[u8]) -> bool {
        if new.len() > MOST_BYTES {
            return false;
        }
        let (old, new) = (Hosts::parse(old), Hosts::parse(new));
        if old.encoding != new.encoding {
            return false;
        }
        let known: std::collections::HashSet<&[u16]> = old.lines.iter().map(|l| l.text.as_slice()).collect();
        let locked = |h: &Hosts| h.lines.iter().filter(|l| l.locked).map(|l| l.text.clone()).collect::<Vec<_>>();
        locked(&old) == locked(&new) && new.lines.iter().all(|l| {
            let t = new.decode(&l.text);
            let t = t.trim();
            known.contains(l.text.as_slice()) || t.is_empty() || !t.contains(['\r', '\0']) && (t.starts_with('#') || entry(t).is_some())
        })
    }
}

#[cfg(test)]
#[path = "hosts_tests.rs"]
mod tests;

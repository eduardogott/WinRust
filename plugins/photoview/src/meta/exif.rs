//! The TIFF structure that EXIF is kept in: finding its directories and changing them where they stand. Nothing moves, so
//! the camera maker's private block, whose offsets nobody else knows, stays readable. Every offset comes from the file.
use std::ops::Range;

pub(crate) const ORIENTATION: u16 = 0x0112;
pub(crate) const EXIF: u16 = 0x8769;
pub(crate) const GPS: u16 = 0x8825;
pub(crate) const INTEROP: u16 = 0xA005;
const SUB_IFDS: u16 = 0x014A;
const MAX_DIRS: usize = 64;

/// One line of a directory.
pub(crate) struct Entry {
    pub(crate) at: usize, // where its 12 bytes are
    pub(crate) tag: u16,
    pub(crate) kind: u16,
    pub(crate) count: u32,
    pub(crate) value: Option<Range<usize>>, // None: it points out of the data
}

pub(crate) struct Dir {
    pub(crate) at: usize,
    pub(crate) entries: Vec<Entry>,
}

impl Dir {
    /// The table itself, with the link to the next one.
    pub(crate) fn table(&self) -> Range<usize> {
        self.at..self.at + 2 + self.entries.len() * 12 + 4
    }

    pub(crate) fn get(&self, tag: u16) -> Option<&Entry> {
        self.entries.iter().find(|e| e.tag == tag)
    }
}

/// Bytes of one value of a type; 0 for a type that does not exist.
pub(crate) fn unit(kind: u16) -> usize {
    match kind {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 => 8,
        _ => 0,
    }
}

/// Byte order: true = little-endian. None: not a TIFF structure (BigTIFF is not read either).
pub(crate) fn order(d: &[u8]) -> Option<bool> {
    match d.get(..4)? {
        b"II*\0" => Some(true),
        b"MM\0*" => Some(false),
        _ => None,
    }
}

pub(crate) fn u16_at(d: &[u8], le: bool, at: usize) -> Option<u16> {
    let b = d.get(at..at.checked_add(2)?)?.try_into().ok()?;
    Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
}

pub(crate) fn u32_at(d: &[u8], le: bool, at: usize) -> Option<u32> {
    let b = d.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
}

pub(crate) fn put16(d: &mut [u8], le: bool, at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&if le { v.to_le_bytes() } else { v.to_be_bytes() });
}

fn put32(d: &mut [u8], le: bool, at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&if le { v.to_le_bytes() } else { v.to_be_bytes() });
}

/// The directory at `at`; None when its table does not fit into the data.
pub(crate) fn dir(d: &[u8], le: bool, at: usize) -> Option<Dir> {
    let n = u16_at(d, le, at)? as usize;
    let end = at.checked_add(2 + n * 12 + 4)?;
    if at < 8 || end > d.len() {
        return None;
    }
    let entries = (0..n).map(|i| {
        let e = at + 2 + i * 12;
        let (kind, count) = (u16_at(d, le, e + 2).unwrap_or(0), u32_at(d, le, e + 4).unwrap_or(0));
        let len = unit(kind).checked_mul(count as usize);
        let value = len.and_then(|len| {
            let from = if len <= 4 { e + 8 } else { u32_at(d, le, e + 8)? as usize };
            let to = from.checked_add(len)?;
            (to <= d.len()).then_some(from..to)
        });
        Entry { at: e, tag: u16_at(d, le, e).unwrap_or(0), kind, count, value }
    });
    Some(Dir { at, entries: entries.collect() })
}

/// The offsets a directory entry holds.
pub(crate) fn pointers(d: &[u8], le: bool, e: &Entry) -> Vec<usize> {
    let Some(v) = e.value.clone().filter(|_| matches!(e.kind, 4 | 13)) else { return Vec::new() };
    v.step_by(4).take(MAX_DIRS).filter_map(|p| u32_at(d, le, p)).map(|p| p as usize).collect()
}

/// Every directory that can be reached except those of GPS, the first one first. None: not even that one can be read.
pub(crate) fn dirs(d: &[u8]) -> Option<(bool, Vec<Dir>)> {
    let le = order(d)?;
    let first = dir(d, le, u32_at(d, le, 4)? as usize)?;
    let (mut found, mut seen, mut i) = (vec![first], Vec::new(), 0);
    seen.push(found[0].at);
    while i < found.len() {
        let it = &found[i];
        let mut to: Vec<usize> = it.entries.iter().filter(|e| matches!(e.tag, EXIF | INTEROP | SUB_IFDS)).flat_map(|e| pointers(d, le, e)).collect();
        to.extend(u32_at(d, le, it.table().end - 4).map(|p| p as usize).filter(|&p| p != 0));
        for p in to {
            if found.len() < MAX_DIRS && !seen.contains(&p) {
                seen.push(p);
                found.extend(dir(d, le, p));
            }
        }
        i += 1;
    }
    Some((le, found))
}

/// The value of an entry as one number.
pub(crate) fn number(d: &[u8], le: bool, e: &Entry) -> Option<u32> {
    let at = e.value.clone()?.start;
    match e.kind {
        3 => u16_at(d, le, at).map(u32::from),
        4 | 13 => u32_at(d, le, at),
        _ => None,
    }
}

fn set_number(d: &mut [u8], le: bool, e: &Entry, v: u32) {
    if e.count != 1 || !matches!(e.kind, 3 | 4) {
        return;
    }
    if e.kind == 3 && v <= u16::MAX as u32 {
        put16(d, le, e.at + 8, v as u16);
    } else {
        put16(d, le, e.at + 2, 4); // the four bytes of the value are there either way
        put32(d, le, e.at + 8, v);
    }
}

/// What the data must keep: the header, the directories, and the values of all entries but the ones in `gone`.
pub(crate) fn kept(dirs: &[Dir], gone: &dyn Fn(u16) -> bool) -> Vec<Range<usize>> {
    let mut v = Vec::new();
    v.push(0..8);
    for d in dirs {
        v.push(d.table());
        v.extend(d.entries.iter().filter(|e| !gone(e.tag)).filter_map(|e| e.value.clone()));
    }
    v
}

/// Makes EXIF fit a picture that was changed: upright, `w` x `h`, without the small preview of the old one.
/// None: it cannot be read, better none than a wrong one.
pub(crate) fn tidy(mut d: Vec<u8>, w: u32, h: u32) -> Option<Vec<u8>> {
    let le = order(&d)?;
    let first = dir(&d, le, u32_at(&d, le, 4)? as usize)?;
    let link = first.table().end - 4;
    put32(&mut d, le, link, 0); // the next directory is the preview's
    let (_, all) = dirs(&d)?;
    for it in &all {
        for e in &it.entries {
            match e.tag {
                ORIENTATION => set_number(&mut d, le, e, 1),
                0x0100 | 0xA002 => set_number(&mut d, le, e, w),
                0x0101 | 0xA003 => set_number(&mut d, le, e, h),
                _ => {}
            }
        }
    }
    // the preview is the last thing in the data of most cameras
    let mut used = kept(&all, &|_| false);
    for gps in all.iter().flat_map(|it| &it.entries).filter(|e| e.tag == GPS).flat_map(|e| pointers(&d, le, e)).filter_map(|p| dir(&d, le, p)) {
        used.push(gps.table());
        used.extend(gps.entries.iter().filter_map(|e| e.value.clone()));
    }
    let end = used.iter().map(|r| r.end).max()?;
    d.truncate(end);
    Some(d)
}

#[cfg(test)]
pub(crate) mod tests;

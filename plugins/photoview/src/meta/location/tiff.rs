//! The place in a TIFF structure, which is a whole TIFF file or the EXIF of another format.
use super::{Cleaned, Why, blank_iim, blank_photoshop, blank_xmp, whole_jpeg};
use crate::meta::exif::{self, Dir, Entry, GPS, u32_at};
use std::ops::Range;

const MOST_DIRS: usize = 64; // as `exif::dirs` reads

/// All the numbers of an entry.
fn numbers(d: &[u8], le: bool, e: &Entry) -> Vec<usize> {
    let size = exif::unit(e.kind);
    let Some(v) = e.value.clone().filter(|_| matches!(e.kind, 3 | 4 | 13)) else { return Vec::new() };
    v.step_by(size).take(1 << 20).filter_map(|at| if size == 2 { exif::u16_at(d, le, at).map(usize::from) } else { u32_at(d, le, at).map(|n| n as usize) }).collect()
}

/// Where the pixels are (strips, tiles) and where the small previews.
fn data(d: &[u8], le: bool, dirs: &[Dir]) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (mut pixels, mut previews) = (Vec::new(), Vec::new());
    for it in dirs {
        for (from, len) in [(0x0111, 0x0117), (0x0144, 0x0145), (0x0201, 0x0202)] {
            let (Some(a), Some(b)) = (it.get(from), it.get(len)) else { continue };
            let list = if from == 0x0201 { &mut previews } else { &mut pixels };
            list.extend(numbers(d, le, a).into_iter().zip(numbers(d, le, b)).filter_map(|(a, n)| Some(a..a.checked_add(n)?).filter(|r| r.end <= d.len())));
        }
    }
    (pixels, previews)
}

/// What the GPS directory at `at` takes: its table and the values that stand elsewhere.
fn gps(d: &[u8], le: bool, at: usize) -> Option<Vec<Range<usize>>> {
    let it = exif::dir(d, le, at)?;
    let table = it.at..it.table().end - 4;
    let mut v = vec![table.clone()];
    for e in &it.entries {
        let value = e.value.clone()?; // a value that points away cannot be wiped
        if value.start < table.start || value.end > table.end {
            v.push(value);
        }
    }
    Some(v)
}

pub(super) fn clean(d: &mut [u8], c: &mut Cleaned, depth: u8) -> Result<(), Why> {
    let (le, dirs) = exif::dirs(d).ok_or(Why::Broken)?;
    if dirs.len() >= MOST_DIRS {
        return Err(Why::Unsupported); // some were not looked at
    }
    let (pixels, previews) = data(d, le, &dirs);
    let mut wipe = Vec::new();
    for e in dirs.iter().flat_map(|it| &it.entries).filter(|e| e.tag == GPS) {
        let to = exif::pointers(d, le, e);
        if to.len() != 1 {
            return Err(Why::Broken);
        }
        wipe.extend(gps(d, le, to[0]).ok_or(Why::Broken)?);
    }
    if !wipe.is_empty() {
        let mut kept = exif::kept(&dirs, &|tag| tag == GPS);
        kept.extend(pixels.iter().chain(&previews).cloned());
        if wipe.iter().any(|a| kept.iter().any(|b| a.start < b.end && b.start < a.end)) {
            return Err(Why::Broken); // wiping it would damage something else
        }
    }
    for it in &dirs {
        for e in &it.entries {
            let Some(r) = e.value.clone() else {
                // metadata that cannot be reached cannot be checked
                if matches!(e.tag, 700 | 33723 | 34377) {
                    return Err(Why::Broken);
                }
                continue;
            };
            match e.tag {
                700 => blank_xmp(&mut d[r], c)?,
                33723 => blank_iim(&mut d[r], c)?,
                34377 => blank_photoshop(&mut d[r], c)?,
                _ => {}
            }
        }
    }
    // a preview is a picture of its own and may carry its own EXIF
    for r in previews {
        if depth == 0 && d[r.clone()].starts_with(&[0xFF, 0xD8]) {
            let has = d[r.clone()].windows(6).any(|w| w == b"Exif\0\0");
            match whole_jpeg(&mut d[r], c, depth + 1) {
                Err(Why::Broken) if !has => {}
                other => other?,
            }
        }
    }
    for r in wipe {
        d[r].fill(0);
    }
    for it in &dirs {
        // the entry that leads to it goes: the ones behind move up
        while let Some(now) = exif::dir(d, le, it.at) {
            let Some(e) = now.get(GPS) else { break };
            d.copy_within(e.at + 12..now.table().end, e.at);
            d[now.table().end - 12..now.table().end].fill(0);
            exif::put16(d, le, now.at, now.entries.len() as u16 - 1);
            c.removed += 1;
        }
    }
    Ok(())
}

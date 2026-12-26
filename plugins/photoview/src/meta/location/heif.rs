//! The place in a HEIC or AVIF file: the Exif and XMP items are found through `meta`, `iinf` and `iloc` and changed where
//! their bytes stand. Whatever of this is not understood refuses the whole file.
use super::{Cleaned, Why, blank_xmp, joined, tiff, video};
use crate::meta::{heif::boxes, motion};
use std::ops::Range;

/// uuid of a box that holds XMP.
const XMP_BOX: [u8; 16] = [0xBE, 0x7A, 0xCF, 0xCB, 0x97, 0xA9, 0x42, 0xE8, 0x9C, 0x71, 0x99, 0x94, 0x91, 0xE3, 0xAF, 0xAC];
const MOST_ITEM: usize = 16 << 20;

#[derive(Clone, Copy, PartialEq)]
enum Item { Exif, Xmp }

struct Reader<'a> { d: &'a [u8], at: usize, end: usize }

impl<'a> Reader<'a> {
    fn of(d: &'a [u8], r: &Range<usize>) -> Self {
        Reader { d, at: r.start, end: r.end }
    }

    /// A big-endian number of 0, 2, 4 or 8 bytes.
    fn int(&mut self, size: usize) -> Result<usize, Why> {
        let to = self.at.checked_add(size).filter(|&t| t <= self.end).ok_or(Why::Broken)?;
        let v = self.d.get(self.at..to).ok_or(Why::Broken)?.iter().fold(0u64, |a, &b| a << 8 | b as u64);
        self.at = to;
        usize::try_from(v).map_err(|_| Why::Broken)
    }

    /// A text that ends with a zero.
    fn text(&mut self) -> Result<&'a [u8], Why> {
        let rest = self.d.get(self.at..self.end).ok_or(Why::Broken)?;
        let n = rest.iter().position(|&b| b == 0).ok_or(Why::Broken)?;
        self.at += n + 1;
        Ok(&rest[..n])
    }
}

/// The boxes that fill `r` completely.
fn all_boxes(d: &[u8], r: Range<usize>) -> Result<Vec<([u8; 4], Range<usize>)>, Why> {
    let v = boxes(d, r.clone());
    let end = v.last().map_or(r.start, |b| b.1.end);
    if d.get(end..r.end).is_none_or(|t| t.iter().any(|&b| b != 0)) {
        return Err(Why::Broken);
    }
    Ok(v)
}

/// The items that hold details of the photo.
fn wanted(d: &[u8], iinf: &Range<usize>) -> Result<Vec<(usize, Item)>, Why> {
    let mut r = Reader::of(d, iinf);
    let version = r.int(4)? >> 24;
    let count = r.int(if version == 0 { 2 } else { 4 })?;
    let entries = all_boxes(d, r.at..iinf.end)?;
    if entries.len() != count || entries.iter().any(|e| &e.0 != b"infe") {
        return Err(Why::Broken);
    }
    let mut v = Vec::new();
    for (_, e) in entries {
        let mut r = Reader::of(d, &e);
        let version = r.int(4)? >> 24;
        if !matches!(version, 2 | 3) {
            return Err(Why::Unsupported);
        }
        let id = r.int(if version == 2 { 2 } else { 4 })?;
        let protected = r.int(2)? != 0;
        let kind = r.int(4)? as u32;
        let item = if &kind.to_be_bytes() == b"Exif" {
            Item::Exif
        } else if &kind.to_be_bytes() == b"mime" {
            r.text()?; // its name
            if !r.text()?.eq_ignore_ascii_case(b"application/rdf+xml") {
                continue;
            }
            if r.at < r.end && !r.text()?.is_empty() {
                return Err(Why::Unsupported); // packed
            }
            Item::Xmp
        } else {
            continue;
        };
        if protected || v.iter().any(|&(i, _)| i == id) {
            return Err(Why::Unsupported);
        }
        v.push((id, item));
    }
    Ok(v)
}

/// Where the parts of each wanted item stand in the file.
fn places(d: &[u8], iloc: &Range<usize>, idat: Option<&Range<usize>>, meta: &Range<usize>, want: &[(usize, Item)]) -> Result<Vec<(Item, Vec<Range<usize>>)>, Why> {
    let mut r = Reader::of(d, iloc);
    let version = r.int(4)? >> 24;
    if version > 2 {
        return Err(Why::Unsupported);
    }
    let sizes = r.int(2)?;
    let size = |shift: usize| sizes >> shift & 15;
    let (offsets, lengths, base, index) = (size(12), size(8), size(4), if version > 0 { size(0) } else { 0 });
    if [offsets, lengths, base, index].iter().any(|s| !matches!(s, 0 | 4 | 8)) {
        return Err(Why::Broken);
    }
    let wide = if version < 2 { 2 } else { 4 };
    let mut found: Vec<(usize, Item, Vec<Range<usize>>)> = Vec::new();
    for _ in 0..r.int(wide)? {
        let id = r.int(wide)?;
        let method = if version > 0 { r.int(2)? & 15 } else { 0 };
        let elsewhere = r.int(2)? != 0;
        let start = r.int(base)?;
        let count = r.int(2)?;
        let item = want.iter().find(|w| w.0 == id).map(|w| w.1);
        let mut parts: Vec<Range<usize>> = Vec::new();
        let mut total = 0;
        for _ in 0..count {
            r.int(index)?;
            let (offset, len) = (r.int(offsets)?, r.int(lengths)?);
            if item.is_none() {
                continue;
            }
            // 0: in the file, 1: in the `idat` box
            let within = match (method, idat) {
                (0, _) => 0..d.len(),
                (1, Some(i)) => i.clone(),
                _ => return Err(Why::Unsupported),
            };
            let from = within.start.checked_add(start).and_then(|v| v.checked_add(offset)).ok_or(Why::Broken)?;
            let to = from.checked_add(len).filter(|&to| len > 0 && to <= within.end).ok_or(Why::Broken)?;
            total += len;
            if total > MOST_ITEM || parts.iter().any(|p| from < p.end && p.start < to) || method == 0 && from < meta.end && meta.start < to {
                return Err(Why::Broken);
            }
            parts.push(from..to);
        }
        if let Some(item) = item {
            if elsewhere || parts.is_empty() || found.iter().any(|f| f.0 == id) {
                return Err(Why::Unsupported);
            }
            found.push((id, item, parts));
        }
    }
    if found.len() != want.len() {
        return Err(Why::Broken);
    }
    Ok(found.into_iter().map(|f| (f.1, f.2)).collect())
}

fn items(d: &mut [u8], meta: Range<usize>, c: &mut Cleaned) -> Result<(), Why> {
    let inner = all_boxes(d, meta.start.checked_add(4).filter(|&s| s <= meta.end).ok_or(Why::Broken)?..meta.end)?;
    let one = |name: &[u8; 4]| {
        let mut all = inner.iter().filter(|b| &b.0 == name).map(|b| b.1.clone());
        let first = all.next();
        if all.next().is_some() { Err(Why::Broken) } else { Ok(first) }
    };
    let want = match one(b"iinf")? {
        Some(iinf) => wanted(d, &iinf)?,
        None => return Err(Why::Broken),
    };
    if want.is_empty() {
        return Ok(());
    }
    let iloc = one(b"iloc")?.ok_or(Why::Broken)?;
    let all = places(d, &iloc, one(b"idat")?.as_ref(), &meta, &want)?;
    for (item, parts) in all {
        joined(d, &parts, |v| match item {
            Item::Xmp => blank_xmp(v, c),
            // before the TIFF structure stands how many bytes come between
            Item::Exif => {
                let skip = u32::from_be_bytes(*v.first_chunk().ok_or(Why::Broken)?) as usize;
                let from = skip.checked_add(4).ok_or(Why::Broken)?;
                tiff::clean(v.get_mut(from..).ok_or(Why::Broken)?, c, 0)
            }
        })?;
    }
    Ok(())
}

pub(super) fn clean(d: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    let top = boxes(d, 0..d.len());
    let end = top.last().map_or(0, |b| b.1.end);
    let clip = motion::video(d);
    let own = clip.unwrap_or(d.len()); // boxes behind that are the video's
    let mut start = 0;
    let (mut metas, mut movies) = (0, 0);
    for (kind, r) in top {
        let at = std::mem::replace(&mut start, r.end);
        if at >= own {
            break;
        }
        match &kind {
            b"meta" => {
                metas += 1;
                items(d, r, c)?;
            }
            b"moov" => {
                movies += 1;
                video::movie(d, r, c);
            }
            b"uuid" if d[r.clone()].starts_with(&XMP_BOX) => blank_xmp(&mut d[r.start + XMP_BOX.len()..r.end], c)?,
            b"ftyp" | b"mdat" | b"free" | b"skip" | b"wide" | b"mpvd" => {}
            _ => c.unchecked = true,
        }
    }
    if metas > 1 || metas + movies == 0 {
        return Err(Why::Broken);
    }
    if let Some(v) = clip {
        video::clean(d, v, c);
    }
    c.unchecked |= end < own && d[end..own].iter().any(|&b| b != 0);
    if clip.is_some() {
        c.unchecked |= d[end..].iter().any(|&b| b != 0);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

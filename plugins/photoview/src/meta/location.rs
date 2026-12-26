//! Takes the place out of a picture file: GPS of EXIF, the location properties of XMP and IPTC. Everything is overwritten
//! where it stands, so the file keeps its length, its offsets stay right and the picture data is not touched. A file that
//! cannot be read in full is refused: "removed" must be true when it is said.
mod gif;
mod heif;
mod tiff;
mod video;
use super::{exif, iptc, jpeg, motion, png, riff, xmp};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Why { Broken, Unsupported }

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Cleaned {
    pub(crate) removed: usize,  // GPS blocks, properties and fields
    pub(crate) unchecked: bool, // the file carries something more (a video, say) that was not looked into
}

const EXTENDED: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";

fn place(space: &str, name: &str) -> bool {
    name.starts_with("GPS") || name.starts_with("Gps") // any program's own too
        || match space {
            "http://ns.adobe.com/photoshop/1.0/" => matches!(name, "City" | "State" | "Country"),
            "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/" => matches!(name, "Location" | "CountryCode"),
            "http://iptc.org/std/Iptc4xmpExt/2008-02-29/" => matches!(name, "LocationCreated" | "LocationShown"),
            "http://www.dji.com/drone-dji/1.0/" => matches!(name, "Latitude" | "Longitude" | "AbsoluteAltitude"),
            _ => false,
        }
}

fn blank_xmp(x: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    c.removed += xmp::blank(x, &place).ok_or(Why::Broken)?;
    Ok(())
}

/// The IIM records of a place go; those behind them move up and zeros fill the end.
fn blank_iim(d: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    let fields = iptc::fields(d).ok_or(Why::Broken)?;
    let gone = |id: (u8, u8)| id.0 == 2 && matches!(id.1, 26 | 27 | 90 | 92 | 95 | 100 | 101);
    let n = fields.iter().filter(|f| gone(f.id)).count();
    if n > 0 {
        let mut to = 0;
        for f in &fields {
            if !gone(f.id) {
                let from = f.value.start - 5;
                d.copy_within(from..f.value.end, to);
                to += f.value.end - from;
            }
        }
        d[to..].fill(0);
        c.removed += n;
    }
    Ok(())
}

fn blank_photoshop(d: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    for (id, r) in iptc::resources(d).ok_or(Why::Broken)? {
        if id == iptc::IIM {
            blank_iim(&mut d[r], c)?;
        }
    }
    Ok(())
}

/// Something that is cut into several segments: put together, changed, and cut at the same places again.
fn joined(d: &mut [u8], parts: &[Range<usize>], change: impl FnOnce(&mut [u8]) -> Result<(), Why>) -> Result<(), Why> {
    let mut all: Vec<u8> = parts.iter().flat_map(|r| d[r.clone()].iter().copied()).collect();
    if all.is_empty() {
        return Ok(());
    }
    change(&mut all)?;
    let mut at = 0;
    for r in parts {
        d[r.clone()].copy_from_slice(&all[at..at + r.len()]);
        at += r.len();
    }
    Ok(())
}

/// One JPEG stream; returns where it ends.
fn stream(d: &mut [u8], c: &mut Cleaned, depth: u8) -> Result<usize, Why> {
    let j = jpeg::read(d).ok_or(Why::Broken)?;
    let mut shop: Vec<Range<usize>> = Vec::new();
    let mut extended: Vec<(Vec<u8>, u32, u32, Range<usize>)> = Vec::new(); // which text, its length, where in it, here
    for s in &j.segments {
        let r = s.data.clone();
        let v = &d[r.clone()];
        if s.marker == 0xE1 && v.starts_with(jpeg::EXIF) {
            tiff::clean(&mut d[r.start + jpeg::EXIF.len()..r.end], c, depth)?;
        } else if s.marker == 0xE1 && v.starts_with(jpeg::XMP) {
            blank_xmp(&mut d[r.start + jpeg::XMP.len()..r.end], c)?;
        } else if s.marker == 0xE1 && v.starts_with(EXTENDED) {
            let at = EXTENDED.len();
            let head = v.get(at..at + 40).ok_or(Why::Broken)?;
            let int = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
            extended.push((head[..32].to_vec(), int(32), int(36), r.start + at + 40..r.end));
        } else if s.marker == 0xE6 && v.starts_with(b"GoPro") {
            c.unchecked = true; // the camera writes its position there too, in a form of its own
        } else if s.marker == 0xED && v.starts_with(jpeg::PHOTOSHOP) {
            shop.push(r.start + jpeg::PHOTOSHOP.len()..r.end);
        }
    }
    joined(d, &shop, |all| blank_photoshop(all, c))?;
    extended.sort_by(|a, b| (&a.0, a.2).cmp(&(&b.0, b.2)));
    for text in extended.chunk_by(|a, b| a.0 == b.0) {
        let mut at = 0u64;
        for p in text {
            if p.2 as u64 != at || p.1 != text[0].1 {
                return Err(Why::Broken);
            }
            at += p.3.len() as u64;
        }
        if at != text[0].1 as u64 {
            return Err(Why::Broken);
        }
        let parts: Vec<_> = text.iter().map(|p| p.3.clone()).collect();
        joined(d, &parts, |all| blank_xmp(all, c))?;
    }
    Ok(j.end)
}

/// A JPEG file: phones put further pictures (each with its own metadata) or a video behind the first.
fn whole_jpeg(d: &mut [u8], c: &mut Cleaned, depth: u8) -> Result<(), Why> {
    let mut at = stream(d, c, depth)?;
    for _ in 0..16 {
        let rest = &d[at..];
        let Some(skip) = rest.iter().position(|&b| b != 0) else { return Ok(()) };
        if !rest[skip..].starts_with(&[0xFF, 0xD8, 0xFF]) || jpeg::read(&rest[skip..]).is_none() {
            break;
        }
        at += skip;
        at += stream(&mut d[at..], c, depth)?;
    }
    match motion::after(d, at) {
        // the video of a motion photo; what stands around it is not looked into
        Some(v) => {
            let end = video::clean(d, v, c);
            c.unchecked |= d[at..v].iter().chain(&d[end..]).any(|&b| b != 0);
        }
        None => c.unchecked = true,
    }
    Ok(())
}

fn whole_png(d: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    let chunks = png::read(d).ok_or(Why::Broken)?;
    let mut end = 0;
    for chunk in &chunks {
        let r = chunk.data.clone();
        end = chunk.whole().end;
        let before = c.removed;
        let v = &d[r.clone()];
        let text = matches!(&chunk.kind, b"iTXt" | b"tEXt" | b"zTXt");
        if text && v.starts_with(b"Raw profile type ") {
            return Err(Why::Unsupported); // metadata as packed hexadecimal
        }
        if &chunk.kind == b"eXIf" {
            tiff::clean(&mut d[r.clone()], c, 0)?;
        } else if text && v.starts_with(png::XMP) {
            let from = match &chunk.kind {
                b"iTXt" => png::xmp(v).ok_or(Why::Unsupported)?.start, // None: packed
                b"tEXt" => png::XMP.len(),
                _ => return Err(Why::Unsupported),
            };
            blank_xmp(&mut d[r.start + from..r.end], c)?;
        }
        if c.removed != before {
            let sum = png::crc(&[&chunk.kind, &d[r.clone()]]);
            d[r.end..r.end + 4].copy_from_slice(&sum.to_be_bytes());
        }
    }
    c.unchecked |= d[end..].iter().any(|&b| b != 0);
    Ok(())
}

fn whole_webp(d: &mut [u8], c: &mut Cleaned) -> Result<(), Why> {
    let chunks = riff::read(d).ok_or(Why::Broken)?;
    for (kind, r) in &chunks {
        match kind {
            b"EXIF" => {
                let from = r.start + riff::exif(&d[r.clone()]);
                tiff::clean(&mut d[from..r.end], c, 0)?;
            }
            b"XMP " => blank_xmp(&mut d[r.clone()], c)?,
            _ => {}
        }
    }
    let end = d.get(4..8).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize + 8);
    c.unchecked |= d.get(end..).is_some_and(|t| t.iter().any(|&b| b != 0));
    Ok(())
}

/// Removes the place from the file in `d`. On an error `d` may be half done and must be thrown away.
pub(crate) fn clean(d: &mut [u8]) -> Result<Cleaned, Why> {
    let mut c = Cleaned::default();
    if d.starts_with(&[0xFF, 0xD8]) {
        whole_jpeg(d, &mut c, 0)?;
    } else if d.starts_with(png::SIGNATURE) {
        whole_png(d, &mut c)?;
    } else if d.starts_with(b"RIFF") {
        whole_webp(d, &mut c)?;
    } else if d.starts_with(b"GIF8") {
        gif::clean(d, &mut c)?;
    } else if d.get(4..8) == Some(b"ftyp") {
        heif::clean(d, &mut c)?;
    } else if exif::order(d).is_some() {
        tiff::clean(d, &mut c, 0)?;
    } else {
        return Err(Why::Unsupported);
    }
    Ok(c)
}

#[cfg(test)]
mod tests;

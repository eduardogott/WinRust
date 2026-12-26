//! TIFF files: their metadata stands among the tags of the picture. Takes it out into the form other formats keep, and
//! adds it to a file the encoder has just written.
use super::{Meta, exif::{self, Dir, Entry}, iptc};
use std::cell::Cell;

const XMP: u16 = 700;
const IIM: u16 = 33723;
const PHOTOSHOP: u16 = 34377;
const ICC: u16 = 34675;
const MAKER_NOTE: u16 = 0x927C; // its offsets are lost when it is moved
const MOST: usize = 16 << 20;

/// Tags of the first directory that tell about the photo and not how its pixels are stored: description, camera, program,
/// date, author, copyright, stars, and the ones Explorer writes.
fn about(tag: u16) -> bool {
    matches!(tag, 270..=272 | 305 | 306 | 315 | 316 | 18246 | 18249 | 33432 | 40091..=40095)
}

struct Tag { tag: u16, kind: u16, count: u32, value: Vec<u8> }

/// The entry with its value, little-endian. `room` is what may still be taken: many entries can point to the same bytes.
fn tag(d: &[u8], le: bool, e: &Entry, room: &Cell<usize>) -> Option<Tag> {
    let mut value = d.get(e.value.clone()?).filter(|v| v.len() <= room.get())?.to_vec();
    room.set(room.get() - value.len());
    let half = if matches!(e.kind, 5 | 10) { 4 } else { exif::unit(e.kind) }; // a fraction is two numbers
    if !le && half > 1 {
        value.chunks_exact_mut(half).for_each(|c| c.reverse());
    }
    Some(Tag { tag: e.tag, kind: e.kind, count: e.count, value })
}

fn child(d: &[u8], le: bool, it: &Dir, tag: u16) -> Option<Dir> {
    exif::dir(d, le, exif::number(d, le, it.get(tag)?)? as usize)
}

/// A directory at the offset `base` with everything it holds after it.
fn emit(mut tags: Vec<Tag>, subs: Vec<(u16, Vec<Tag>)>, base: usize) -> Vec<u8> {
    let from = tags.len();
    tags.extend(subs.iter().map(|s| Tag { tag: s.0, kind: 4, count: 1, value: vec![0; 4] }));
    let mut free = base + 2 + tags.len() * 12 + 4;
    let mut rest: Vec<u8> = Vec::new();
    for (t, (_, inner)) in tags[from..].iter_mut().zip(subs) {
        t.value = (free as u32).to_le_bytes().to_vec();
        let v = emit(inner, Vec::new(), free);
        free += v.len();
        rest.extend(v);
    }
    tags.sort_by_key(|t| t.tag); // as the format demands
    let mut out = (tags.len() as u16).to_le_bytes().to_vec();
    for t in tags {
        out.extend(t.tag.to_le_bytes());
        out.extend(t.kind.to_le_bytes());
        out.extend(t.count.to_le_bytes());
        if t.value.len() <= 4 {
            let mut v = t.value;
            v.resize(4, 0);
            out.extend(v);
        } else {
            out.extend((free as u32).to_le_bytes());
            rest.extend(&t.value);
            rest.resize(rest.len().next_multiple_of(2), 0);
            free += t.value.len().next_multiple_of(2);
        }
    }
    out.extend([0; 4]);
    out.extend(rest);
    out
}

/// What a TIFF structure tells about the photo: the tags of its first directory, and those of Exif and GPS.
fn gather(d: &[u8], page: usize) -> Option<(Vec<Tag>, Vec<(u16, Vec<Tag>)>)> {
    let le = exif::order(d)?;
    let mut it = exif::dir(d, le, exif::u32_at(d, le, 4)? as usize)?;
    for _ in 0..page {
        it = exif::dir(d, le, exif::u32_at(d, le, it.table().end - 4)? as usize)?;
    }
    let room = Cell::new(MOST);
    let all = |it: &Dir, f: &dyn Fn(u16) -> bool| it.entries.iter().filter(|e| f(e.tag)).filter_map(|e| tag(d, le, e, &room)).collect::<Vec<_>>();
    let first = all(&it, &about);
    let mut subs = Vec::new();
    for t in [exif::EXIF, exif::GPS] {
        if let Some(sub) = child(d, le, &it, t) {
            subs.push((t, all(&sub, &|t| t != MAKER_NOTE && t != exif::INTEROP)));
        }
    }
    Some((first, subs))
}

pub(crate) fn meta(d: &[u8], page: usize) -> Meta {
    let mut m = Meta::default();
    if let Some((first, subs)) = gather(d, page) {
        if !first.is_empty() || !subs.is_empty() {
            m.exif = Some([&b"II*\0\x08\0\0\0"[..], &emit(first, subs, 8)].concat());
        }
    }
    let Some(le) = exif::order(d) else { return m };
    let mut at = exif::u32_at(d, le, 4).and_then(|p| exif::dir(d, le, p as usize));
    for _ in 0..page {
        at = at.and_then(|it| exif::dir(d, le, exif::u32_at(d, le, it.table().end - 4)? as usize));
    }
    let raw = |tag| at.as_ref().and_then(|it| d.get(it.get(tag)?.value.clone()?)).filter(|v| v.len() <= MOST);
    m.xmp = raw(XMP).map(Vec::from);
    let block = raw(PHOTOSHOP).and_then(|v| Some(&v[iptc::resources(v)?.into_iter().find(|r| r.0 == iptc::IIM)?.1]));
    m.iptc = raw(IIM).filter(|v| iptc::fields(v).is_some_and(|f| !f.is_empty())).or(block).map(Vec::from);
    m
}

/// A freshly written little-endian file of one page with the metadata and the colour profile added: the directory is written
/// again at the end, the pixels stay where they are.
pub(crate) fn with_meta(d: &[u8], m: &Meta, icc: Option<&[u8]>) -> Option<Vec<u8>> {
    let first = exif::dir(d, exif::order(d).filter(|le| *le)?, exif::u32_at(d, true, 4)? as usize)?;
    let (more, subs) = m.exif.as_ref().and_then(|e| gather(e, 0)).unwrap_or_default();
    let bytes = |tag, kind, v: &[u8]| Tag { tag, kind, count: v.len() as u32, value: v.to_vec() };
    let mut new = more;
    new.extend(m.xmp.as_ref().map(|v| bytes(XMP, 1, v)));
    new.extend(m.iptc.as_ref().map(|v| bytes(IIM, 7, v)));
    new.extend(icc.map(|v| bytes(ICC, 7, v)));
    // the encoder's own entries keep their values, or their way to them
    let old = first.entries.iter().filter(|e| !new.iter().any(|n| n.tag == e.tag) && !subs.iter().any(|s| s.0 == e.tag));
    let mut out = d.to_vec();
    out.resize(d.len().next_multiple_of(2), 0);
    let mut tags: Vec<Tag> = Vec::new();
    tags.extend(old.map(|e| Tag { tag: e.tag, kind: e.kind, count: e.count, value: d[e.at + 8..e.at + 12].to_vec() }));
    tags.extend(new);
    let base = out.len();
    let v = emit(tags, subs, base);
    if u32::try_from(base + v.len()).is_err() {
        return None;
    }
    out.extend(v);
    out[4..8].copy_from_slice(&(base as u32).to_le_bytes());
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meta::exif::tests::sample;

    #[test]
    fn metadata_moves_into_a_written_file_and_out_again() {
        for le in [true, false] {
            // as an encoder writes it: a pixel, the size, where the pixel is
            let mut file = b"II*\0\x0A\0\0\0\x55\0\x03\0".to_vec();
            for (tag, v) in [(256u16, 1u32), (257, 1), (273, 8)] {
                file.extend(tag.to_le_bytes());
                file.extend(4u16.to_le_bytes());
                file.extend(1u32.to_le_bytes());
                file.extend(v.to_le_bytes());
            }
            file.extend([0; 4]);
            let m = Meta { exif: Some(sample(le)), xmp: Some(b"<x>1</x>".into()), iptc: Some(iptc::tests::sample()) };
            let out = with_meta(&file, &m, Some(b"a profile")).unwrap();
            assert_eq!(out[8], 0x55);
            let it = exif::dir(&out, true, exif::u32_at(&out, true, 4).unwrap() as usize).unwrap();
            assert_eq!(it.entries.iter().map(|e| e.tag).collect::<Vec<_>>(), [256, 257, 272, 273, 700, 33723, 34665, 34675, 34853]);
            assert_eq!(&out[it.get(272).unwrap().value.clone().unwrap()], b"PhoneCam");
            let back = meta(&out, 0);
            assert_eq!((&back.xmp, &back.iptc), (&m.xmp, &m.iptc));
            let e = back.exif.unwrap();
            let (first, subs) = gather(&e, 0).unwrap();
            assert_eq!((first.len(), subs[0].1.len(), subs[1].1.len()), (1, 2, 2));
            assert_eq!(subs[1].1[1].value, [48u32, 1, 51, 1, 29, 1].map(u32::to_le_bytes).concat());
        }
    }

    #[test]
    fn hostile_files_do_no_harm() {
        for le in [true, false] {
            let d = sample(le);
            for i in 0..d.len() {
                meta(&d[..i], 0);
                for v in [0, 1, 0xFF] {
                    let mut bad = d.clone();
                    bad[i] = v;
                    meta(&bad, 1);
                    let _ = with_meta(&bad, &Meta { exif: Some(bad.clone()), ..Meta::default() }, None);
                }
            }
        }
    }
}

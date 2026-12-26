//! The place in an MP4: `©xyz`, 3GPP's `loci` and Apple's keys. An atom that holds it becomes `free` space of the same length,
//! so nothing moves. For a motion photo's video, and for the movie of a HEIC sequence.
use super::Cleaned;
use crate::meta::heif;
use std::ops::Range;

struct Atom { kind: [u8; 4], at: usize, data: Range<usize> }

/// The boxes in `r`, and where the last one that can be read ends.
fn atoms(d: &[u8], r: Range<usize>) -> (Vec<Atom>, usize) {
    let mut at = r.start;
    let v = heif::boxes(d, r).into_iter().map(|(kind, data)| Atom { kind, at: std::mem::replace(&mut at, data.end), data }).collect();
    (v, at)
}

/// The boxes in `r`; what cannot be read there is told.
fn inside(d: &[u8], r: Range<usize>, c: &mut Cleaned) -> Vec<Atom> {
    let (v, end) = atoms(d, r.clone());
    c.unchecked |= d.get(end..r.end).is_some_and(|t| t.iter().any(|&b| b != 0));
    v
}

fn wipe(d: &mut [u8], a: &Atom, c: &mut Cleaned) {
    d[a.at + 4..a.at + 8].copy_from_slice(b"free");
    d[a.data.clone()].fill(0);
    c.removed += 1;
}

/// Apple keeps the names in `keys`, and in `ilst` the values by the number of their name; iTunes uses `©xyz` there.
fn meta(d: &mut [u8], r: Range<usize>, c: &mut Cleaned) {
    // QuickTime writes it without the version that ISO demands
    let from = if d.get(r.start + 4..r.start + 8) == Some(b"hdlr") { r.start } else { (r.start + 4).min(r.end) };
    let all = inside(d, from..r.end, c);
    let mut places = Vec::new();
    if let Some(keys) = all.iter().find(|a| &a.kind == b"keys") {
        let list = atoms(d, (keys.data.start + 8).min(keys.data.end)..keys.data.end).0;
        for (i, k) in list.iter().enumerate() {
            if d[k.data.clone()].windows(8).any(|w| w.eq_ignore_ascii_case(b"location")) {
                places.push((i as u32 + 1).to_be_bytes());
            }
        }
    }
    for list in all.iter().filter(|a| &a.kind == b"ilst") {
        for a in inside(d, list.data.clone(), c) {
            if &a.kind == b"\xa9xyz" || places.contains(&a.kind) {
                wipe(d, &a, c);
            }
        }
    }
}

fn user_data(d: &mut [u8], r: Range<usize>, c: &mut Cleaned) {
    for a in inside(d, r, c) {
        match &a.kind {
            b"\xa9xyz" | b"loci" => wipe(d, &a, c),
            b"meta" => meta(d, a.data, c),
            b"XMP_" | b"uuid" => c.unchecked = true,
            _ => {}
        }
    }
}

/// A track: only picture and sound are known to hold no place; cameras record positions as tracks of their own.
fn track(d: &mut [u8], r: Range<usize>, c: &mut Cleaned) {
    for a in inside(d, r, c) {
        match &a.kind {
            b"udta" => user_data(d, a.data, c),
            b"meta" => meta(d, a.data, c),
            b"mdia" => {
                let handler = inside(d, a.data, c).into_iter().find(|h| &h.kind == b"hdlr").and_then(|h| d.get(h.data.clone())?.get(8..12));
                c.unchecked |= !matches!(handler, Some(b"vide" | b"soun"));
            }
            _ => {}
        }
    }
}

pub(super) fn movie(d: &mut [u8], r: Range<usize>, c: &mut Cleaned) {
    for a in inside(d, r, c) {
        match &a.kind {
            b"udta" => user_data(d, a.data, c),
            b"meta" => meta(d, a.data, c),
            b"trak" => track(d, a.data, c),
            b"uuid" => c.unchecked = true,
            _ => {}
        }
    }
}

/// The MP4 that starts at `from`; returns where its last box ends.
pub(super) fn clean(d: &mut [u8], from: usize, c: &mut Cleaned) -> usize {
    let (all, end) = atoms(d, from..d.len());
    let mut found = false;
    for a in all {
        match &a.kind {
            b"moov" => {
                found = true;
                movie(d, a.data, c);
            }
            b"meta" => meta(d, a.data, c),
            b"udta" => user_data(d, a.data, c),
            b"uuid" => c.unchecked = true,
            _ => {}
        }
    }
    c.unchecked |= !found;
    end
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::meta::motion::tests::boxed;

    pub(crate) fn sample(handler: &[u8; 4]) -> Vec<u8> {
        let xyz = boxed(b"\xa9xyz", b"\0\x12\x15\xc7+48.8577+002.295/");
        let key = boxed(b"mdta", b"com.apple.quicktime.location.ISO6709");
        let keys = boxed(b"keys", &[&[0, 0, 0, 0, 0, 0, 0, 1][..], &key].concat());
        let ilst = boxed(b"ilst", &boxed(&[0, 0, 0, 1], b"+48.8577+002.295/"));
        let hdlr = boxed(b"hdlr", &[&[0; 8][..], handler, &[0; 12]].concat());
        let trak = boxed(b"trak", &boxed(b"mdia", &hdlr));
        let moov = [trak, boxed(b"udta", &xyz), boxed(b"meta", &[&[0; 4][..], &keys, &ilst].concat())].concat();
        [boxed(b"ftyp", b"mp42\0\0\0\0mp42"), boxed(b"mdat", b"frames"), boxed(b"moov", &moov)].concat()
    }

    fn placed(d: &[u8]) -> bool {
        d.windows(8).any(|w| w == b"+48.8577")
    }

    #[test]
    fn the_place_becomes_free_space() {
        let was = sample(b"vide");
        let mut d = was.clone();
        let mut c = Cleaned::default();
        assert_eq!(clean(&mut d, 0, &mut c), was.len());
        assert_eq!((c, d.len(), placed(&d)), (Cleaned { removed: 2, unchecked: false }, was.len(), false));
        let mut again = Cleaned::default();
        clean(&mut d, 0, &mut again);
        assert_eq!(again, Cleaned::default());
    }

    #[test]
    fn other_tracks_are_told_and_wild_bytes_do_no_harm() {
        let mut c = Cleaned::default();
        clean(&mut sample(b"meta"), 0, &mut c);
        assert!(c.unchecked);
        let d = sample(b"vide");
        for i in 0..d.len() {
            clean(&mut d[..i].to_vec(), 0, &mut Cleaned::default());
            for v in [0, 1, 0x80, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                clean(&mut bad, 0, &mut Cleaned::default());
            }
        }
    }
}

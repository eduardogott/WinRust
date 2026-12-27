//! What goes through the pipes between the overlay and its decoder process. The answer is read with limits: a decoder
//! that went wrong on a hostile picture may write anything.
use super::content::MAX_TEXT;

pub(crate) const MAX_CODES: usize = 16;
pub(crate) const MAX_PIXELS: usize = 40_000_000;
/// The longest answer there can be.
pub(crate) const MAX_REPLY: usize = 4 + MAX_CODES * (32 + 4 + MAX_TEXT);
const MAGIC: &[u8; 4] = b"WQR1";

/// A code in the picture: its corners (top left, top right, bottom right, bottom left) and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub corners: [(i32, i32); 4],
    pub bytes: Vec<u8>,
}

pub(crate) fn header(w: usize, h: usize) -> [u8; 12] {
    let mut head = [0; 12];
    head[..4].copy_from_slice(MAGIC);
    head[4..8].copy_from_slice(&(w as u32).to_le_bytes());
    head[8..].copy_from_slice(&(h as u32).to_le_bytes());
    head
}

/// Width and height, when the header is ours and the picture of a size we take.
pub(crate) fn size(head: &[u8; 12]) -> Option<(usize, usize)> {
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as usize;
    let (w, h) = (word(4), word(8));
    (&head[..4] == MAGIC && w > 0 && h > 0 && w.checked_mul(h).is_some_and(|n| n <= MAX_PIXELS)).then_some((w, h))
}

pub(crate) fn reply(found: &[Found]) -> Vec<u8> {
    let found = &found[..found.len().min(MAX_CODES)];
    let mut out = (found.len() as u32).to_le_bytes().to_vec();
    for f in found {
        for (x, y) in f.corners {
            out.extend(x.to_le_bytes());
            out.extend(y.to_le_bytes());
        }
        let bytes = &f.bytes[..f.bytes.len().min(MAX_TEXT)];
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    out
}

/// The codes of an answer about a `w` × `h` picture; nothing from the first thing that is not right.
pub(crate) fn parse(mut data: &[u8], w: usize, h: usize) -> Vec<Found> {
    fn take<'a>(data: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, rest) = data.split_at_checked(n)?;
        *data = rest;
        Some(head)
    }
    fn word(data: &mut &[u8]) -> Option<[u8; 4]> {
        take(data, 4)?.try_into().ok()
    }
    let count = word(&mut data).map_or(0, |c| (u32::from_le_bytes(c) as usize).min(MAX_CODES));
    let mut one = || {
        let mut corners = [(0, 0); 4];
        for c in &mut corners {
            let (x, y) = (i32::from_le_bytes(word(&mut data)?), i32::from_le_bytes(word(&mut data)?));
            // a little outside is where a cut-off corner is computed to be
            *c = (x.clamp(-(w as i32), 2 * w as i32), y.clamp(-(h as i32), 2 * h as i32));
        }
        let n = u32::from_le_bytes(word(&mut data)?) as usize;
        if n == 0 || n > MAX_TEXT { return None; }
        Some(Found { corners, bytes: take(&mut data, n)?.to_vec() })
    };
    let mut out = Vec::new();
    while out.len() < count {
        match one() { Some(f) => out.push(f), None => break }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_round_trips_and_damage_is_dropped() {
        let found = vec![Found { corners: [(1, 2), (3, 4), (5, 6), (7, 8)], bytes: b"hi".to_vec() }; 2];
        let data = reply(&found);
        assert_eq!(parse(&data, 100, 100), found);
        assert_eq!(parse(&data[..data.len() - 1], 100, 100).len(), 1);
        assert!(parse(&[], 100, 100).is_empty() && parse(&[255; 64], 100, 100).is_empty());
        let mut huge = data.clone();
        huge[36..40].copy_from_slice(&u32::MAX.to_le_bytes()); // the first length
        assert!(parse(&huge, 100, 100).is_empty());
        assert!(reply(&vec![found[0].clone(); 40]).len() <= MAX_REPLY);
    }

    #[test]
    fn only_our_header_and_a_bounded_picture() {
        assert_eq!(size(&header(1920, 1080)), Some((1920, 1080)));
        assert_eq!(size(&header(0, 5)), None);
        assert_eq!(size(&header(100_000, 100_000)), None);
        assert_eq!(size(&[0; 12]), None);
    }
}

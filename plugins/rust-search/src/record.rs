//! Size, date and kind of a file from its NTFS file record, as FSCTL_GET_NTFS_FILE_RECORD hands it out (fixups undone).
//! Every number in it is taken for hostile: a read past the end gives None.
use winrust_common::mft::{MASK, rd};
use winrust_common::search::when::from_filetime;

#[derive(Debug, PartialEq)]
pub(crate) enum Size {
    Known(u64),
    /// In the record of this number: a file in many pieces has its attributes spread over several.
    In(u32),
    /// The list of those records is on the disk itself: Windows has to be asked for the size.
    Ask,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Record {
    pub(crate) dir: bool,
    pub(crate) time: u64, // last write, seconds since 1970
    pub(crate) sequence: u64,
    pub(crate) size: Size,
}

/// None for an unused or damaged record.
pub(crate) fn parse(b: &[u8]) -> Option<Record> {
    if b.get(..4)? != b"FILE" || rd(b, 0x16, 2)? & 1 == 0 {
        return None;
    }
    let used = (rd(b, 0x18, 4)? as usize).min(b.len());
    let (mut time, mut size, mut list) = (0, None, None);
    let mut o = rd(b, 0x14, 2)? as usize;
    while o + 0x18 <= used {
        let (ty, len) = (rd(b, o, 4)?, rd(b, o + 4, 4)? as usize);
        if ty == 0xFFFF_FFFF || len < 0x18 || o + len > used {
            break;
        }
        let a = &b[o..o + len];
        let on_disk = a[8] != 0;
        match ty {
            0x10 if !on_disk => time = from_filetime(rd(a, rd(a, 0x14, 2)? as usize + 8, 8)?),
            0x20 => list = Some(if on_disk { None } else { value(a) }),
            // the unnamed stream; its size stands where it begins
            0x80 if a[9] == 0 && !on_disk => size = rd(a, 0x10, 4),
            0x80 if a[9] == 0 && rd(a, 0x10, 8)? == 0 => size = rd(a, 0x30, 8),
            _ => {}
        }
        o += len;
    }
    let size = match (size, list) {
        (Some(n), _) => Size::Known(n),
        (None, None) => Size::Known(0),
        (None, Some(None)) => Size::Ask,
        (None, Some(Some(l))) => data_in(l).map_or(Size::Known(0), Size::In),
    };
    Some(Record { dir: rd(b, 0x16, 2)? & 2 != 0, time, sequence: rd(b, 0x10, 2)?, size })
}

fn value(a: &[u8]) -> Option<&[u8]> {
    let (len, at) = (rd(a, 0x10, 4)? as usize, rd(a, 0x14, 2)? as usize);
    a.get(at..at.checked_add(len)?)
}

/// The record that holds the beginning of the unnamed stream, from an attribute list.
fn data_in(mut l: &[u8]) -> Option<u32> {
    loop {
        let len = rd(l, 4, 2)? as usize;
        if rd(l, 0, 4)? == 0x80 && *l.get(6)? == 0 && rd(l, 8, 8)? == 0 {
            return u32::try_from(rd(l, 0x10, 8)? & MASK).ok();
        }
        l = l.get(len.max(0x18)..)?;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn attr(ty: u32, named: bool, on_disk: bool, body: &[(usize, &[u8])], len: usize) -> Vec<u8> {
        let mut a = vec![0u8; len];
        a[..4].copy_from_slice(&ty.to_le_bytes());
        a[4..8].copy_from_slice(&(len as u32).to_le_bytes());
        (a[8], a[9]) = (on_disk as u8, named as u8);
        body.iter().for_each(|(at, v)| a[*at..*at + v.len()].copy_from_slice(v));
        a
    }
    /// A small attribute kept in the record itself.
    fn resident(ty: u32, named: bool, v: &[u8]) -> Vec<u8> {
        attr(ty, named, false, &[(0x10, &(v.len() as u32).to_le_bytes()), (0x14, &24u16.to_le_bytes()), (24, v)], (24 + v.len() + 7) & !7)
    }
    fn on_disk(ty: u32, first: u64, size: u64) -> Vec<u8> {
        attr(ty, false, true, &[(0x10, &first.to_le_bytes()), (0x30, &size.to_le_bytes())], 0x48)
    }
    fn record(flags: u16, attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0u8; 1024];
        b[..4].copy_from_slice(b"FILE");
        b[0x10..0x12].copy_from_slice(&7u16.to_le_bytes());
        b[0x14..0x16].copy_from_slice(&56u16.to_le_bytes());
        b[0x16..0x18].copy_from_slice(&flags.to_le_bytes());
        let mut o = 56;
        for a in attrs {
            b[o..o + a.len()].copy_from_slice(a);
            o += a.len();
        }
        b[o..o + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        b[0x18..0x1C].copy_from_slice(&(o as u32 + 8).to_le_bytes());
        b
    }
    fn times(secs: u64) -> Vec<u8> {
        let mut v = vec![0u8; 48];
        v[8..16].copy_from_slice(&((secs + 11_644_473_600) * 10_000_000).to_le_bytes());
        resident(0x10, false, &v)
    }
    fn list(entries: &[(u32, u64, u64)]) -> Vec<u8> {
        let mut v = vec![];
        for (ty, first, rec) in entries {
            let mut e = [0u8; 0x20];
            e[..4].copy_from_slice(&ty.to_le_bytes());
            e[4..6].copy_from_slice(&0x20u16.to_le_bytes());
            e[8..16].copy_from_slice(&first.to_le_bytes());
            e[16..24].copy_from_slice(&(rec | 3 << 48).to_le_bytes());
            v.extend(e);
        }
        v
    }

    #[test]
    fn size_date_and_kind() {
        let r = |flags, a: &[Vec<u8>]| parse(&record(flags, a));
        let small = r(1, &[times(1000), resident(0x80, false, b"hello"), resident(0x80, true, b"Zone.Identifier")]);
        assert_eq!(small, Some(Record { dir: false, time: 1000, sequence: 7, size: Size::Known(5) }));
        assert_eq!(r(1, &[times(1), on_disk(0x80, 0, 5 << 30)]).unwrap().size, Size::Known(5 << 30));
        assert_eq!(r(1, &[times(1)]).unwrap().size, Size::Known(0));
        let dir = r(3, &[times(9)]).unwrap();
        assert!(dir.dir && dir.time == 9);
        assert_eq!(r(0, &[times(9)]), None, "not in use");
    }

    #[test]
    fn a_file_in_many_pieces() {
        let r = |a: &[Vec<u8>]| parse(&record(1, a)).unwrap().size;
        let l = list(&[(0x10, 0, 40), (0x30, 0, 40), (0x80, 900, 42), (0x80, 0, 41)]);
        assert_eq!(r(&[times(1), resident(0x20, false, &l)]), Size::In(41));
        assert_eq!(r(&[times(1), on_disk(0x20, 0, 9999)]), Size::Ask);
        assert_eq!(r(&[times(1), resident(0x20, false, &list(&[(0x30, 0, 40)]))]), Size::Known(0));
        assert_eq!(r(&[on_disk(0x80, 900, 0), resident(0x20, false, &l)]), Size::In(41), "a later piece says nothing of the size");
    }

    #[test]
    fn damaged_records_do_no_harm() {
        let l = list(&[(0x30, 0, 40), (0x80, 0, 41)]);
        let good = record(1, &[times(1000), resident(0x20, false, &l), resident(0x80, false, b"hello")]);
        for n in 0..good.len() {
            parse(&good[..n]);
        }
        for i in 0..300 {
            for v in [0u8, 1, 0x7f, 0xff] {
                let mut b = good.clone();
                b[i] = v;
                parse(&b);
            }
        }
    }
}

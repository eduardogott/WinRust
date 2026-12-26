use super::*;

/// EXIF of a phone: orientation 6, camera, sizes, a place and a preview.
pub(crate) fn sample(le: bool) -> Vec<u8> {
    let mut d = if le { b"II*\0".to_vec() } else { b"MM\0*".to_vec() };
    let w16 = |d: &mut Vec<u8>, v: u16| d.extend(if le { v.to_le_bytes() } else { v.to_be_bytes() });
    let w32 = |d: &mut Vec<u8>, v: u32| d.extend(if le { v.to_le_bytes() } else { v.to_be_bytes() });
    w32(&mut d, 8);
    let entry = |d: &mut Vec<u8>, tag: u16, kind: u16, count: u32, v: u32| {
        w16(d, tag);
        w16(d, kind);
        w32(d, count);
        if kind == 3 { w16(d, v as u16); w16(d, 0); } else { w32(d, v); }
    };
    // 8: four entries, 62: Exif with two, 92: GPS with two, 122: preview with two, 152: "PhoneCam", 160: 3 fractions, 184: preview
    w16(&mut d, 4);
    entry(&mut d, 0x0110, 2, 8, 152);
    entry(&mut d, ORIENTATION, 3, 1, 6);
    entry(&mut d, EXIF, 4, 1, 62);
    entry(&mut d, GPS, 4, 1, 92);
    w32(&mut d, 122);
    w16(&mut d, 2);
    entry(&mut d, 0xA002, 3, 1, 4000);
    entry(&mut d, 0xA003, 4, 1, 3000);
    w32(&mut d, 0);
    w16(&mut d, 2);
    entry(&mut d, 1, 2, 2, if le { 0x4E } else { 0x4E00_0000 });
    entry(&mut d, 2, 5, 3, 160);
    w32(&mut d, 0);
    w16(&mut d, 2);
    entry(&mut d, 0x0201, 4, 1, 184);
    entry(&mut d, 0x0202, 4, 1, 10);
    w32(&mut d, 0);
    d.extend(b"PhoneCam");
    [48, 1, 51, 1, 29, 1].iter().for_each(|&v| w32(&mut d, v));
    d.extend([0xAB; 10]);
    assert_eq!(d.len(), 194);
    d
}

#[test]
fn a_changed_picture_is_upright_has_its_own_size_and_no_old_preview() {
    for le in [true, false] {
        let d = tidy(sample(le), 70_000, 50).unwrap();
        let (_, all) = dirs(&d).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(number(&d, le, all[0].get(ORIENTATION).unwrap()), Some(1));
        assert_eq!([0xA002, 0xA003].map(|t| number(&d, le, all[1].get(t).unwrap()).unwrap()), [70_000, 50]);
        assert_eq!(d.len(), 184, "GPS stays, the preview does not");
    }
}

#[test]
fn hostile_data_is_refused_or_left_alone_but_never_crashes() {
    for le in [true, false] {
        let d = sample(le);
        for n in 0..d.len() {
            let _ = tidy(d[..n].to_vec(), 1, 1);
        }
        for i in 0..d.len() {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut bad = d.clone();
                bad[i] = v;
                let _ = tidy(bad, 1, 1);
            }
        }
    }
    // directories in a circle
    let mut d = sample(true);
    d[58] = 8;
    assert_eq!(dirs(&d).unwrap().1.len(), 2);
    assert!(dirs(b"II+\0\x08\0\0\0").is_none() && dirs(b"").is_none());
}

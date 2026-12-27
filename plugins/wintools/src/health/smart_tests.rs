use super::*;

pub fn nvme_log() -> [u8; 512] {
    let mut b = [0u8; 512];
    b[1..3].copy_from_slice(&313u16.to_le_bytes());
    (b[3], b[4], b[5]) = (100, 10, 7);
    b[32] = 2;
    b[48..50].copy_from_slice(&1000u16.to_le_bytes());
    b[112] = 30;
    b[128] = 200;
    b[144] = 4;
    b
}

fn closed(mut b: [u8; 512]) -> [u8; 512] {
    b[511] = 0;
    b[511] = 0u8.wrapping_sub(b.iter().fold(0u8, |a, &x| a.wrapping_add(x)));
    b
}

pub fn ata_sectors(list: &[(u8, u16, u8, u8, u8, u64)]) -> ([u8; 512], [u8; 512]) {
    let (mut data, mut limits) = ([0u8; 512], [0u8; 512]);
    for (i, &(id, flags, current, worst, threshold, raw)) in list.iter().enumerate() {
        let e = &mut data[2 + i * 12..14 + i * 12];
        e[0] = id;
        e[1..3].copy_from_slice(&flags.to_le_bytes());
        (e[3], e[4]) = (current, worst);
        e[5..11].copy_from_slice(&raw.to_le_bytes()[..6]);
        (limits[2 + i * 12], limits[3 + i * 12]) = (id, threshold);
    }
    (closed(data), closed(limits))
}

#[test]
fn an_nvme_log() {
    let n = nvme(&nvme_log()).unwrap();
    assert_eq!((n.temperature, n.spare, n.used, n.power_cycles, n.power_on_hours, n.unsafe_shutdowns), (Some(40), 100, 7, 30, 200, 4));
    assert_eq!((n.read_bytes, n.written_bytes), (1_024_000, 512_000_000));
    assert!(nvme(&[0; 512]).is_none() && nvme(&nvme_log()[..511]).is_none());
    let mut all = [0xFF; 512];
    all[0] = 0;
    assert!(nvme(&all).is_some(), "no overflow");
}

#[test]
fn protocol_data_is_found_only_inside_the_buffer() {
    let mut out = vec![0u8; 8 + 40 + 512];
    out[24..28].copy_from_slice(&40u32.to_le_bytes());
    out[28..32].copy_from_slice(&512u32.to_le_bytes());
    out[48] = 9;
    assert_eq!(protocol_data(&out, 512).map(|d| d[0]), Some(9));
    assert!(protocol_data(&out[..500], 512).is_none() && protocol_data(&[], 512).is_none());
    out[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(protocol_data(&out, 512).is_none());
}

#[test]
fn ata_attributes_and_their_limits() {
    let (data, limits) = ata_sectors(&[(5, 0x33, 100, 100, 10, 8), (9, 0x32, 99, 99, 0, 1234), (197, 0x12, 1, 1, 5, 0x1_0000_0002)]);
    let list = ata(&data, Some(&limits)).unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!((list[0].threshold, list[0].raw, list[1].count(), list[2].count()), (10, 8, 1234, 2));
    assert!(!list[0].failed() && !list[2].failed(), "only attributes flagged as foretelling");
    assert_eq!(ata(&data, None).unwrap()[0].threshold, 0);
    let mut broken = data;
    broken[100] ^= 1;
    assert!(ata(&broken, None).is_none() && ata(&[0; 512], None).is_none() && ata(&data[..300], None).is_none());
}

#[test]
fn descriptors() {
    let mut b = vec![0u8; 80];
    b[10] = 1;
    for (at, from) in [(12, 40u32), (16, 44), (20, 56), (24, 60)] {
        b[at..at + 4].copy_from_slice(&from.to_le_bytes());
    }
    b[28] = 17;
    b[40..72].copy_from_slice(b"ACM\0Fast Drive\0\0FW1\0  SN123 \0\0\0\0");
    let d = descriptor(&b).unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_str(), d.serial.as_str(), d.bus, d.removable), ("ACM Fast Drive", "FW1", "SN123", 17, true));
    b[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(descriptor(&b).unwrap().model, "Fast Drive");
    assert!(descriptor(&b[..20]).is_none());
}

#[test]
fn temperatures() {
    let mut b = vec![0u8; 40];
    b[12] = 1;
    b[26] = 41;
    assert_eq!(temperature(&b), Some(41));
    b[26..28].copy_from_slice(&i16::MIN.to_le_bytes());
    assert_eq!(temperature(&b), None);
    assert_eq!(temperature(&b[..20]), None);
}

#[test]
fn the_drives_own_temperature_limit() {
    let mut b = [0u8; 40];
    assert_eq!(temperature_limit(&b), None);
    b[8] = 85; // critical
    assert_eq!(temperature_limit(&b), Some(85));
    b[10] = 75; // warning
    assert_eq!(temperature_limit(&b), Some(75));
    (b[8], b[9], b[10], b[11]) = (0, 0x80, 0xff, 0x7f);
    assert_eq!((temperature_limit(&b), temperature_limit(&b[..5])), (None, None));
}

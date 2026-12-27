//! The bytes drives answer with, taken apart: the NVMe health log, the ATA SMART sectors, and the property
//! descriptors of Windows. Pure; everything is bounds checked.

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..at.checked_add(2)?).and_then(|s| s.try_into().ok()).map(u16::from_le_bytes)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?).and_then(|s| s.try_into().ok()).map(u32::from_le_bytes)
}

/// NVMe log page 02h.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nvme {
    pub warning: u8,
    /// Celsius; None when the drive reports none.
    pub temperature: Option<i32>,
    pub spare: u8,
    pub spare_threshold: u8,
    /// Percent of the rated endurance used; may pass 100.
    pub used: u8,
    pub read_bytes: u128,
    pub written_bytes: u128,
    pub power_cycles: u128,
    pub power_on_hours: u128,
    pub unsafe_shutdowns: u128,
    pub media_errors: u128,
}

pub fn nvme(log: &[u8]) -> Option<Nvme> {
    let log: &[u8; 512] = log.get(..512)?.try_into().ok()?;
    if log.iter().all(|&b| b == 0) {
        return None; // nothing was filled in
    }
    let big = |at: usize| u128::from_le_bytes(std::array::from_fn(|i| log[at + i]));
    let kelvin = u16::from_le_bytes([log[1], log[2]]) as i32;
    Some(Nvme {
        warning: log[0],
        temperature: (kelvin > 0).then(|| kelvin - 273),
        spare: log[3],
        spare_threshold: log[4],
        used: log[5],
        // in thousands of 512-byte units
        read_bytes: big(32).saturating_mul(512_000),
        written_bytes: big(48).saturating_mul(512_000),
        power_cycles: big(112),
        power_on_hours: big(128),
        unsafe_shutdowns: big(144),
        media_errors: big(160),
    })
}

/// The log out of what IOCTL_STORAGE_QUERY_PROPERTY returns: a descriptor (8 bytes), STORAGE_PROTOCOL_SPECIFIC_DATA,
/// and the data at the offset that structure names.
pub fn protocol_data(out: &[u8], length: usize) -> Option<&[u8]> {
    let (offset, got) = (u32_at(out, 8 + 16)? as usize, u32_at(out, 8 + 20)? as usize);
    if got < length {
        return None;
    }
    let start = 8usize.checked_add(offset)?;
    out.get(start..start.checked_add(length)?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub id: u8,
    /// Bit 0: failing this one foretells failure.
    pub flags: u16,
    pub current: u8,
    pub worst: u8,
    /// 0 = never fails.
    pub threshold: u8,
    pub raw: u64,
}

impl Attribute {
    pub fn failed(&self) -> bool {
        self.flags & 1 != 0 && self.threshold > 0 && self.current <= self.threshold
    }

    /// Counters sit in the low 32 bits; some makers keep other things above them.
    pub fn count(&self) -> u64 {
        self.raw & 0xFFFF_FFFF
    }
}

fn sector(b: &[u8]) -> Option<&[u8]> {
    let s = b.get(..512)?;
    (s.iter().any(|&x| x != 0) && s.iter().fold(0u8, |a, &x| a.wrapping_add(x)) == 0).then_some(s)
}

/// SMART READ DATA with SMART READ THRESHOLDS (the latter may be missing). None: damaged or empty.
pub fn ata(data: &[u8], thresholds: Option<&[u8]>) -> Option<Vec<Attribute>> {
    let data = sector(data)?;
    let limits = thresholds.and_then(sector);
    let limit = |id: u8| limits.and_then(|t| t[2..362].chunks_exact(12).find(|e| e[0] == id)).map_or(0, |e| e[1]);
    let list: Vec<Attribute> = data[2..362].chunks_exact(12).filter(|e| e[0] != 0).map(|e| {
        let raw = e[5..11].iter().rev().fold(0u64, |n, &b| n << 8 | b as u64);
        Attribute { id: e[0], flags: u16::from_le_bytes([e[1], e[2]]), current: e[3], worst: e[4], threshold: limit(e[0]), raw }
    }).collect();
    (!list.is_empty()).then_some(list)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Descriptor {
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub bus: u32,
    pub removable: bool,
}

/// STORAGE_DEVICE_DESCRIPTOR.
pub fn descriptor(b: &[u8]) -> Option<Descriptor> {
    let text = |at: usize| -> String {
        let from = u32_at(b, at).unwrap_or(0) as usize;
        let s = if from >= 36 { b.get(from..).unwrap_or(&[]) } else { &[] };
        let s: String = s.iter().take(200).take_while(|&&c| c != 0).filter(|c| (32..127).contains(*c)).map(|&c| c as char).collect();
        s.trim().to_string()
    };
    let (vendor, product) = (text(12), text(16));
    let model = if vendor.is_empty() || vendor == "NVMe" || vendor == "ATA" { product } else { format!("{vendor} {product}") };
    Some(Descriptor { model, firmware: text(20), serial: text(24), bus: u32_at(b, 28)?, removable: *b.get(10)? != 0 })
}

/// From the same descriptor: the temperature the drive itself calls too high (its warning one, else its critical one).
pub fn temperature_limit(b: &[u8]) -> Option<i32> {
    let at = |at| u16_at(b, at).map(|v| v as i16 as i32).filter(|t| (1..=150).contains(t));
    at(10).or_else(|| at(8))
}

/// STORAGE_TEMPERATURE_DATA_DESCRIPTOR: the first sensor's reading.
pub fn temperature(b: &[u8]) -> Option<i32> {
    let sensors = u16_at(b, 12)?;
    let t = u16_at(b, 24 + 2)? as i16 as i32;
    (sensors > 0 && (-40..=150).contains(&t) && t != 0).then_some(t)
}

#[cfg(test)]
#[path = "smart_tests.rs"]
pub(super) mod tests;

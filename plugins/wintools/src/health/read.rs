//! Asking the drives. READ ONLY: property queries, SMART READ DATA and READ THRESHOLDS; nothing that writes to a drive or
//! starts a self-test is ever sent. ATA needs a handle opened by an administrator.
use super::smart::{self, Attribute, Descriptor, Nvme};
use crate::gui::w;
use windows_sys::Win32::{
    Foundation::*,
    Storage::{FileSystem::*, IscsiDisc::*},
    System::{IO::DeviceIoControl, Ioctl::*},
};

/// Why the health data is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Needs administrator rights.
    Rights,
    /// The connection (USB adapter, RAID) does not pass it on.
    Bus,
    /// The drive did not answer with usable data.
    Failed(u32),
}

pub enum Health {
    Nvme(Nvme),
    Ata(Vec<Attribute>),
    None(Missing),
}

pub struct Drive {
    pub number: u32,
    pub about: Descriptor,
    pub bytes: Option<u64>,
    pub spinning: Option<bool>,
    pub temperature: Option<i32>,
    /// What the drive itself calls too hot.
    pub limit: Option<i32>,
    pub health: Health,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn open(number: u32, access: u32) -> Result<Handle, u32> {
    let path = w(&format!(r"\\.\PhysicalDrive{number}"));
    let h = unsafe { CreateFileW(path.as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()) };
    if h == INVALID_HANDLE_VALUE { Err(unsafe { GetLastError() }) } else { Ok(Handle(h)) }
}

fn ioctl(h: &Handle, code: u32, input: &[u8], out: &mut [u8]) -> Result<usize, u32> {
    let mut got = 0;
    let ok = unsafe { DeviceIoControl(h.0, code, input.as_ptr().cast(), input.len() as u32, out.as_mut_ptr().cast(), out.len() as u32, &mut got, std::ptr::null_mut()) };
    if ok == 0 { Err(unsafe { GetLastError() }) } else { Ok((got as usize).min(out.len())) }
}

fn property(h: &Handle, id: i32, more: &[u8], room: usize) -> Result<Vec<u8>, u32> {
    let mut query = Vec::new();
    query.extend(id.to_le_bytes());
    query.extend(PropertyStandardQuery.to_le_bytes());
    query.extend(more);
    query.resize(query.len().max(12), 0);
    let mut out = vec![0u8; room];
    let n = ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &query, &mut out)?;
    out.truncate(n);
    Ok(out)
}

fn nvme_log(h: &Handle) -> Result<Nvme, u32> {
    // STORAGE_PROTOCOL_SPECIFIC_DATA: NVMe, log page 02h, 512 bytes right behind these 40
    let fields: [u32; 10] = [ProtocolTypeNvme as u32, NVMeDataTypeLogPage as u32, 2, 0, 40, 512, 0, 0, 0, 0];
    let more: Vec<u8> = fields.iter().flat_map(|f| f.to_le_bytes()).collect();
    let out = property(h, StorageDeviceProtocolSpecificProperty, &more, 8 + 40 + 512)?;
    smart::protocol_data(&out, 512).and_then(smart::nvme).ok_or(ERROR_INVALID_DATA)
}

/// One SMART read of 512 bytes. `feature`: D0h data, D1h thresholds.
fn smart_read(h: &Handle, feature: u8) -> Result<[u8; 512], u32> {
    const HEAD: usize = size_of::<ATA_PASS_THROUGH_EX>();
    let mut a: ATA_PASS_THROUGH_EX = unsafe { std::mem::zeroed() };
    a.Length = HEAD as u16;
    a.AtaFlags = (ATA_FLAGS_DRDY_REQUIRED | ATA_FLAGS_DATA_IN) as u16;
    a.DataTransferLength = 512;
    a.TimeOutValue = 5;
    a.DataBufferOffset = HEAD;
    // features, sector count, sector number, cylinder low/high (the SMART signature), device, command
    a.CurrentTaskFile = [feature, 1, 0, 0x4F, 0xC2, 0, 0xB0, 0];
    let mut buf = [0u8; HEAD + 512];
    unsafe { std::ptr::write_unaligned(buf.as_mut_ptr().cast::<ATA_PASS_THROUGH_EX>(), a) };
    let input = buf;
    ioctl(h, IOCTL_ATA_PASS_THROUGH, &input, &mut buf)?;
    // the status register: bit 0 is an error
    let back = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<ATA_PASS_THROUGH_EX>()) };
    if back.CurrentTaskFile[6] & 1 != 0 {
        return Err(ERROR_IO_DEVICE);
    }
    buf[HEAD..].try_into().map_err(|_| ERROR_INVALID_DATA)
}

fn health(number: u32, bus: u32) -> Health {
    let nvme = bus == BusTypeNvme as u32;
    let ata = bus == BusTypeAta as u32 || bus == BusTypeSata as u32 || bus == BusTypeAtapi as u32;
    let usb = bus == BusTypeUsb as u32;
    if !(nvme || ata || usb) {
        return Health::None(Missing::Bus);
    }
    let full = open(number, GENERIC_READ | GENERIC_WRITE);
    if nvme {
        // the log is often given without rights
        return match full.or_else(|_| open(number, 0)).and_then(|h| nvme_log(&h)) {
            Ok(n) => Health::Nvme(n),
            Err(ERROR_ACCESS_DENIED) => Health::None(Missing::Rights),
            Err(e) => Health::None(if winrust_common::proc::elevated() { Missing::Failed(e) } else { Missing::Rights }),
        };
    }
    let h = match full {
        Ok(h) => h,
        Err(ERROR_ACCESS_DENIED) => return Health::None(Missing::Rights),
        Err(e) => return Health::None(Missing::Failed(e)),
    };
    match smart_read(&h, 0xD0) {
        Ok(data) => match smart::ata(&data, smart_read(&h, 0xD1).ok().as_ref().map(|t| t.as_slice())) {
            Some(list) => Health::Ata(list),
            None => Health::None(Missing::Failed(ERROR_INVALID_DATA)),
        },
        // most USB adapters do not pass ATA commands this way
        Err(e) => Health::None(if usb { Missing::Bus } else { Missing::Failed(e) }),
    }
}

fn read(number: u32) -> Option<Drive> {
    let h = open(number, 0).ok()?;
    let about = property(&h, StorageDeviceProperty, &[], 1024).ok().and_then(|b| smart::descriptor(&b)).unwrap_or_default();
    let mut geometry = [0u8; 256];
    let bytes = ioctl(&h, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], &mut geometry).ok().filter(|&n| n >= 32).map(|_| u64::from_le_bytes(std::array::from_fn(|i| geometry[24 + i])));
    let spinning = property(&h, StorageDeviceSeekPenaltyProperty, &[], 16).ok().and_then(|b| b.get(8).map(|&p| p != 0));
    let heat = property(&h, StorageDeviceTemperatureProperty, &[], 512).ok();
    let temperature = heat.as_deref().and_then(smart::temperature);
    let limit = heat.as_deref().and_then(smart::temperature_limit);
    let health = health(number, about.bus);
    Some(Drive { number, about, bytes, spinning, temperature, limit, health })
}

/// The physical drives. May take seconds for one that sleeps: not for the window's thread.
pub fn drives() -> Vec<Drive> {
    (0..64).filter_map(read).collect()
}

pub fn bus_name(bus: u32) -> &'static str {
    let is = |b: i32| bus == b as u32;
    match () {
        _ if is(BusTypeNvme) => "NVMe",
        _ if is(BusTypeSata) => "SATA",
        _ if is(BusTypeAta) || is(BusTypeAtapi) => "ATA",
        _ if is(BusTypeUsb) => "USB",
        _ if is(BusTypeScsi) => "SCSI",
        _ if is(BusTypeSas) => "SAS",
        _ if is(BusTypeRAID) => "RAID",
        _ if is(BusTypeSd) || is(BusTypeMmc) => "SD / MMC",
        _ if is(BusTypeVirtual) || is(BusTypeFileBackedVirtual) => "Virtual",
        _ => "?",
    }
}

//! Opens files to read them and nothing else: no link is followed and nothing is fetched from the cloud for it.
use std::{fs, io::{self, Read}, os::windows::{fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle}, ptr, sync::atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};

const CLOUD: u32 = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
const TAG_CLOUD: u32 = 0x9000_001A; // IO_REPARSE_TAG_CLOUD; the providers have 16 tags that differ in the bits 0xF000
const BUF: usize = 1 << 20;

/// Which file it is, whatever it is called: two names with the same key are hard links to one file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Key { pub volume: u64, pub file: [u8; 16] }

/// Times are FILETIME ticks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Seen { pub key: Key, pub size: u64, pub links: u32, pub modified: u64, pub created: u64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skip { Cloud, Link, Unreadable }

/// Why a file with these attributes (and reparse tag) is not opened. What a cloud provider manages is left out also while
/// its data is here: it can be moved out between this look and the reading, and reading would download it again.
pub fn skip(attrs: u32, tag: u32) -> Option<Skip> {
    let link = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    if attrs & CLOUD != 0 || (link && tag & 0xFFFF_0FFF == TAG_CLOUD) { return Some(Skip::Cloud); }
    if link { return Some(Skip::Link); }
    (attrs & FILE_ATTRIBUTE_DIRECTORY != 0).then_some(Skip::Unreadable)
}

fn verbatim(path: &str) -> String { if path.starts_with(r"\\?\") { path.into() } else { format!(r"\\?\{path}") } }

/// Attributes and reparse tag as the folder lists them: some cloud attributes are only there, and nothing is opened for it.
pub fn listed(path: &str) -> Option<(u32, u32)> {
    if path.trim_start_matches(r"\\?\").contains(['*', '?', '\0']) { return None; } // wildcards here, not a name
    let p: Vec<u16> = verbatim(path).encode_utf16().chain([0]).collect();
    unsafe {
        let mut d: WIN32_FIND_DATAW = std::mem::zeroed();
        let h = FindFirstFileW(p.as_ptr(), &mut d);
        if h == INVALID_HANDLE_VALUE { return None; }
        FindClose(h);
        Some((d.dwFileAttributes, d.dwReserved0))
    }
}

pub fn seen(f: &fs::File) -> Option<Seen> {
    unsafe {
        let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(f.as_raw_handle(), &mut i) == 0 { return None; }
        let long = |hi: u32, lo: u32| (hi as u64) << 32 | lo as u64;
        // ReFS has 128-bit file ids, and half of one can belong to two files
        let mut d: FILE_ID_INFO = std::mem::zeroed();
        let key = if GetFileInformationByHandleEx(f.as_raw_handle(), FileIdInfo, ptr::from_mut(&mut d).cast(), size_of::<FILE_ID_INFO>() as u32) != 0 {
            Key { volume: d.VolumeSerialNumber, file: d.FileId.Identifier }
        } else {
            let mut file = [0; 16];
            file[..8].copy_from_slice(&long(i.nFileIndexHigh, i.nFileIndexLow).to_le_bytes());
            Key { volume: i.dwVolumeSerialNumber as u64, file }
        };
        let time = |t: FILETIME| long(t.dwHighDateTime, t.dwLowDateTime);
        Some(Seen { key, size: long(i.nFileSizeHigh, i.nFileSizeLow), links: i.nNumberOfLinks, modified: time(i.ftLastWriteTime), created: time(i.ftCreationTime) })
    }
}

/// Opens a file to read it. `alone`: nobody can change, move or delete it until it is closed (fails while somebody has it
/// open for that); else nobody is disturbed.
pub fn open(path: &str, alone: bool) -> Result<(fs::File, Seen), Skip> {
    let (attrs, tag) = listed(path).ok_or(Skip::Unreadable)?;
    if let Some(s) = skip(attrs, tag) { return Err(s); }
    let share = if alone { FILE_SHARE_READ } else { FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE };
    let f = fs::OpenOptions::new().read(true).share_mode(share).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_SEQUENTIAL_SCAN)
        .open(verbatim(path)).map_err(|_| Skip::Unreadable)?;
    // again, by handle: the name may lead to another file by now
    if let Some(s) = skip(f.metadata().map_err(|_| Skip::Unreadable)?.file_attributes(), 0) { return Err(s); }
    let s = seen(&f).ok_or(Skip::Unreadable)?;
    Ok((f, s))
}

/// Hands `len` bytes from where `f` stands to `take`. Ok(false) when `stop` was set; an error also when the file is shorter.
pub fn read(f: &mut fs::File, mut len: u64, stop: &AtomicBool, mut take: impl FnMut(&[u8])) -> io::Result<bool> {
    let mut buf = vec![0u8; BUF.min(usize::try_from(len).unwrap_or(BUF))];
    while len > 0 {
        if stop.load(Relaxed) { return Ok(false); }
        let n = buf.len().min(usize::try_from(len).unwrap_or(usize::MAX));
        f.read_exact(&mut buf[..n])?;
        take(&buf[..n]);
        len -= n as u64;
    }
    Ok(true)
}

/// Whether two files of `size` bytes hold the same, byte by byte. None when `stop` was set. `done` hears of the bytes read.
pub fn identical(a: &mut fs::File, b: &mut fs::File, size: u64, stop: &AtomicBool, mut done: impl FnMut(u64)) -> io::Result<Option<bool>> {
    let mut other = vec![0u8; BUF];
    let (mut same, mut wrong) = (true, None);
    let halt = AtomicBool::new(false);
    let all = read(a, size, &halt, |part| {
        match b.read_exact(&mut other[..part.len()]) { Ok(()) => same &= other[..part.len()] == *part, Err(e) => wrong = Some(e) }
        done(part.len() as u64);
        if !same || wrong.is_some() || stop.load(Relaxed) { halt.store(true, Relaxed); }
    })?;
    if let Some(e) = wrong { return Err(e); }
    if !same { return Ok(Some(false)); }
    // stopped in the last part: everything was compared all the same
    Ok(all.then_some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_files_links_and_folders_are_not_read() {
        assert_eq!(skip(FILE_ATTRIBUTE_ARCHIVE, 0), None);
        for a in [FILE_ATTRIBUTE_OFFLINE, 0x0004_0000, 0x0040_0000, 0x0040_0000 | FILE_ATTRIBUTE_REPARSE_POINT] { assert_eq!(skip(a, 0), Some(Skip::Cloud), "{a:x}"); }
        for (tag, why) in [(0x9000_001A, Skip::Cloud), (0x9000_701A, Skip::Cloud), (0xA000_000C, Skip::Link), (0xA000_0003, Skip::Link), (0x8000_0013, Skip::Link)] {
            assert_eq!(skip(FILE_ATTRIBUTE_REPARSE_POINT, tag), Some(why), "{tag:x}");
        }
        assert_eq!(skip(FILE_ATTRIBUTE_DIRECTORY, 0), Some(Skip::Unreadable));
    }

    #[test]
    fn files_are_compared_to_the_last_byte() {
        let d = std::env::temp_dir().join(format!("winrust-reader-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let n = BUF + 7;
        let mut data = vec![5u8; n];
        let file = |name: &str, data: &[u8]| { fs::write(d.join(name), data).unwrap(); d.join(name).to_string_lossy().into_owned() };
        let (a, b) = (file("a", &data), file("b", &data));
        data[n - 1] = 6;
        let (c, short) = (file("c", &data), file("d", &data[..10]));
        let run = |x: &str, y: &str, stop: bool| {
            let ((mut f, s), (mut g, _)) = (open(x, false).unwrap(), open(y, true).unwrap());
            identical(&mut f, &mut g, s.size, &AtomicBool::new(stop), |_| {})
        };
        assert_eq!((run(&a, &b, false).unwrap(), run(&a, &c, false).unwrap(), run(&a, &b, true).unwrap()), (Some(true), Some(false), None));
        assert!(run(&a, &short, false).is_err());
        assert_eq!(open(&d.join("no").to_string_lossy(), false).err(), Some(Skip::Unreadable));
        assert_eq!(open(&d.join("*").to_string_lossy(), false).err(), Some(Skip::Unreadable), "not the first file of the folder");
        assert_eq!(open(&d.to_string_lossy(), false).err(), Some(Skip::Unreadable));
        let (_held, s) = open(&a, true).unwrap();
        assert_eq!((s.size, s.links), (n as u64, 1));
        assert_ne!(s.key, open(&b, false).unwrap().1.key);
        assert!(fs::OpenOptions::new().write(true).open(&a).is_err(), "held");
        drop(_held);
        fs::remove_dir_all(&d).unwrap();
    }
}

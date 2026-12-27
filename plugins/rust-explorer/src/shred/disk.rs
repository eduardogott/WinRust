//! Everything is done through a handle that was checked first: what gets written over and deleted is the very file that
//! was looked at, whatever its path leads to by now.
use super::rules::{self, Kind, Why};
use std::{fs, io::{self, Seek, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, ptr};
use windows_sys::Win32::{Foundation::*, Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom}, Storage::FileSystem::*, System::{IO::DeviceIoControl, Ioctl::FSCTL_GET_EXTERNAL_BACKING}};
use winrust_common::disk::reader::{self, Key};

const PIECE: usize = 1 << 20;

/// What was seen at the scan, and has to be there still.
#[derive(Clone, Debug)]
pub(crate) struct Item { pub(crate) path: String, pub(crate) kind: Kind, pub(crate) key: Key, pub(crate) size: u64, pub(crate) modified: u64 }

fn failed(e: io::Error) -> Why { Why::Failed(e.to_string()) }
fn ok(done: i32) -> io::Result<()> { if done != 0 { Ok(()) } else { Err(io::Error::last_os_error()) } }

fn handle(path: &str, access: u32, share: u32) -> io::Result<fs::File> {
    fs::OpenOptions::new().access_mode(access).share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_BACKUP_SEMANTICS).open(path)
}

/// The path Windows itself gives for the open file.
fn final_path(f: &fs::File) -> io::Result<String> {
    let mut buf = vec![0u16; 1024];
    loop {
        let n = unsafe { GetFinalPathNameByHandleW(f.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0) } as usize;
        if n == 0 { return Err(io::Error::last_os_error()); }
        if n < buf.len() { return String::from_utf16(&buf[..n]).map_err(|_| io::ErrorKind::InvalidFilename.into()); }
        buf.resize(n + 1, 0);
    }
}

/// (attributes, reparse tag)
fn tag(f: &fs::File) -> io::Result<(u32, u32)> {
    let mut i: FILE_ATTRIBUTE_TAG_INFO = unsafe { std::mem::zeroed() };
    ok(unsafe { GetFileInformationByHandleEx(f.as_raw_handle(), FileAttributeTagInfo, ptr::from_mut(&mut i).cast(), size_of_val(&i) as u32) })?;
    Ok((i.FileAttributes, i.ReparseTag))
}

fn allocated(f: &fs::File) -> u64 {
    let mut i: FILE_STANDARD_INFO = unsafe { std::mem::zeroed() };
    let got = unsafe { GetFileInformationByHandleEx(f.as_raw_handle(), FileStandardInfo, ptr::from_mut(&mut i).cast(), size_of_val(&i) as u32) };
    if got == 0 { 0 } else { u64::try_from(i.AllocationSize).unwrap_or(0) }
}

/// Compressed the CompactOS way: attributes do not tell, and what is written over it goes somewhere else on the disk.
fn compact(f: &fs::File) -> bool {
    let (mut out, mut n) = ([0u32; 16], 0);
    unsafe { DeviceIoControl(f.as_raw_handle(), FSCTL_GET_EXTERNAL_BACKING, ptr::null(), 0, out.as_mut_ptr().cast(), size_of_val(&out) as u32, &mut n, ptr::null_mut()) != 0 }
}

/// Looks at what `path` is, without following a link at its end.
pub(crate) fn look(path: &str) -> Result<Item, Why> {
    // some cloud attributes show only in the folder's listing
    let listed = reader::listed(path).map_or(0, |l| l.0);
    let f = handle(path, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).map_err(failed)?;
    let (attrs, tag) = tag(&f).map_err(failed)?;
    let seen = reader::seen(&f).ok_or_else(|| failed(io::Error::last_os_error()))?;
    let kind = rules::classify(attrs | listed, tag, seen.links)?;
    if kind == Kind::File && compact(&f) { return Err(Why::Compressed); }
    Ok(Item { path: final_path(&f).map_err(failed)?, kind, key: seen.key, size: if kind == Kind::File { seen.size } else { 0 }, modified: seen.modified })
}

/// Opens `item` again and makes sure it is what was seen: same file, same place, same kind, and a file also unchanged.
fn again(item: &Item, access: u32, share: u32) -> Result<fs::File, Why> {
    let f = handle(&item.path, access, share).map_err(failed)?;
    let (attrs, tag) = tag(&f).map_err(failed)?;
    let seen = reader::seen(&f).ok_or(Why::Changed)?;
    let kind = rules::classify(attrs, tag, seen.links)?;
    let same_place = rules::plain(&final_path(&f).map_err(failed)?) == rules::plain(&item.path);
    let unchanged = item.kind != Kind::File || (seen.size, seen.modified) == (item.size, item.modified);
    if kind != item.kind || seen.key != item.key || !same_place || !unchanged { return Err(Why::Changed); }
    Ok(f)
}

pub(crate) fn random(buf: &mut [u8]) -> io::Result<()> {
    let status = unsafe { BCryptGenRandom(ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status >= 0 { Ok(()) } else { Err(io::Error::other(format!("BCryptGenRandom 0x{status:08X}"))) }
}

/// Random bytes over the first `len`, on the disk before this returns.
fn overwrite(f: &mut fs::File, len: u64, buf: &mut [u8], wrote: &mut dyn FnMut(u64)) -> io::Result<()> {
    f.rewind()?;
    let mut left = len;
    while left > 0 {
        let n = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        random(&mut buf[..n])?;
        f.write_all(&buf[..n])?;
        left -= n as u64;
        wrote(n as u64);
    }
    f.sync_all()
}

/// The names of the further data streams of a file (`:name:$DATA`).
fn streams(f: &fs::File) -> io::Result<Vec<String>> {
    let mut buf = vec![0u64; 8 * 1024];
    loop {
        if unsafe { GetFileInformationByHandleEx(f.as_raw_handle(), FileStreamInfo, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32) } != 0 { break; }
        let e = io::Error::last_os_error();
        match e.raw_os_error().unwrap_or(0) as u32 {
            ERROR_MORE_DATA if buf.len() < 1 << 20 => buf.resize(buf.len() * 2, 0),
            // none, or a drive that has no streams (FAT)
            ERROR_HANDLE_EOF | ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED | ERROR_INVALID_FUNCTION | ERROR_CALL_NOT_IMPLEMENTED => return Ok(Vec::new()),
            _ => return Err(e),
        }
    }
    let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), buf.len() * 8) };
    Ok(stream_names(bytes))
}

/// FILE_STREAM_INFO records: next offset, name length, two sizes, name.
fn stream_names(bytes: &[u8]) -> Vec<String> {
    let (mut at, mut out) = (0, Vec::new());
    let number = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    while let (Some(next), Some(len)) = (number(at), number(at + 4)) {
        let Some(name) = bytes.get(at + 24..(at + 24).saturating_add(len)) else { break };
        let name: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let name = String::from_utf16_lossy(&name);
        if !name.is_empty() && name != "::$DATA" { out.push(name); }
        if next == 0 { break; }
        at += next;
    }
    out
}

/// Gives the open file the path `to`, which must be free.
fn rename(f: &fs::File, to: &str) -> io::Result<()> {
    let name: Vec<u16> = to.encode_utf16().collect();
    let head = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let size = head + (name.len() + 1) * 2;
    let mut buf = vec![0u64; size.div_ceil(8).max(size_of::<FILE_RENAME_INFO>().div_ceil(8))];
    unsafe {
        let info = buf.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        (*info).FileNameLength = (name.len() * 2) as u32;
        ptr::copy_nonoverlapping(name.as_ptr(), buf.as_mut_ptr().cast::<u8>().add(head).cast(), name.len());
        ok(SetFileInformationByHandle(f.as_raw_handle(), FileRenameInfo, buf.as_ptr().cast(), (buf.len() * 8) as u32))
    }
}

/// Gone when the handle closes.
fn mark_deleted(f: &fs::File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    ok(unsafe { SetFileInformationByHandle(f.as_raw_handle(), FileDispositionInfo, ptr::from_ref(&info).cast(), size_of_val(&info) as u32) })
}

/// A name that says nothing, beside `path`.
fn nameless(path: &str) -> io::Result<String> {
    let mut b = [0u8; 12];
    random(&mut b)?;
    let folder = &path[..path.rfind('\\').map_or(0, |i| i + 1)];
    Ok(format!("{folder}{}", b.map(|b| format!("{b:02x}")).concat()))
}

/// Overwrites (a file), takes the name away and deletes. `wrote` hears of the bytes written over the file.
pub(crate) fn destroy(item: &Item, buf: &mut Vec<u8>, wrote: &mut dyn FnMut(u64)) -> Result<(), Why> {
    const SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;
    match item.kind {
        Kind::Link => mark_deleted(&again(item, DELETE | FILE_READ_ATTRIBUTES, SHARE)?).map_err(failed),
        Kind::Folder => {
            // looked at first, so that a folder that stays keeps its name; one that fills up in between is not deleted either
            if fs::read_dir(&item.path).map_err(failed)?.next().is_some() { return Err(Why::NotEmpty); }
            let f = again(item, DELETE | FILE_READ_ATTRIBUTES, SHARE)?;
            let new = nameless(&item.path).map_err(failed)?;
            let renamed = rename(&f, &new).is_ok(); // only the name: a folder that keeps it is deleted all the same
            mark_deleted(&f).map_err(|e| { if renamed { let _ = rename(&f, &item.path); } failed(e) })
        }
        Kind::File => {
            // nobody else may write to it or delete it meanwhile: a file in use is refused here
            let mut f = again(item, GENERIC_READ | GENERIC_WRITE | DELETE, FILE_SHARE_READ)?;
            buf.resize(PIECE, 0);
            for stream in streams(&f).map_err(failed)? {
                let mut s = handle(&format!("{}{stream}", item.path), GENERIC_WRITE, SHARE | FILE_SHARE_DELETE).map_err(failed)?;
                let len = s.metadata().map_err(failed)?.len();
                overwrite(&mut s, len, buf, &mut |_| {}).map_err(failed)?;
            }
            let len = rules::fill_length(item.size, allocated(&f));
            overwrite(&mut f, len, buf, wrote).map_err(failed)?;
            f.set_len(0).map_err(failed)?;
            f.sync_all().map_err(failed)?;
            // the old name is often as telling as the contents
            let new = nameless(&item.path).map_err(failed)?;
            let renamed = rename(&f, &new).is_ok();
            mark_deleted(&f).map_err(|e| Why::Failed(if renamed { format!("{e} ({new})") } else { e.to_string() }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_records_are_read_within_their_bounds() {
        let record = |name: &str, next: u32| {
            let n: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let mut r = [next.to_le_bytes(), (n.len() as u32).to_le_bytes()].concat();
            r.resize(24, 0);
            r.extend(n);
            r.resize(96, 0);
            r
        };
        let mut all = record("::$DATA", 96);
        all.extend(record(":Zone.Identifier:$DATA", 0));
        assert_eq!(stream_names(&all), [":Zone.Identifier:$DATA"]);
        assert!(stream_names(&[0xFF; 30]).is_empty());
        assert!(stream_names(&[]).is_empty());
    }
}

//! The tags inside the file itself, in the NTFS stream `WinRust.Tags`: a header line, then one tag per line. The content and
//! the date of the file stay as they are. And the number Windows gives a file, to find it again after a move.

use super::{index::FileId, names};
use crate::*;
use crate::exact::exact;
use std::{ffi::OsString, io::{self, Read, Write}, os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle}};
use windows_sys::Win32::Storage::FileSystem::*;

const NAME: &str = ":WinRust.Tags";
const HEADER: &str = "WinRust tags 1";
const MAX_BYTES: u64 = 16 << 10;
const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

fn stream(p: &Path) -> PathBuf { let mut s: OsString = exact(p).into_owned().into_os_string(); s.push(NAME); s.into() }

fn encode(tags: &[String]) -> String { format!("{HEADER}\n{}\n", tags.join("\n")) }

/// None: not ours, or from a newer version.
fn decode(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) { return None; }
    let mut tags = Vec::new();
    for t in lines.filter_map(names::clean) { names::add(&mut tags, &t); }
    Some(tags)
}

/// A link is not followed: its target is another file. What a cloud holds is not fetched for this.
pub(super) fn can_hold(attributes: u32) -> bool {
    attributes & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) == 0
}

fn holder(p: &Path) -> io::Result<fs::Metadata> {
    let m = exact::symlink_metadata(p)?;
    if m.file_type().is_symlink() || !can_hold(m.file_attributes()) || p.parent().is_none() { return Err(io::ErrorKind::Unsupported.into()); }
    Ok(m)
}

/// The tags in the file; empty when it has none.
pub(super) fn read(p: &Path) -> io::Result<Vec<String>> {
    let f = match fs::OpenOptions::new().read(true).share_mode(SHARE_ALL).open(stream(p)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        f => f?,
    };
    let mut b = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut b)?;
    let text = String::from_utf8(b).ok().filter(|b| b.len() as u64 <= MAX_BYTES);
    text.and_then(|t| decode(&t)).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Puts `tags` into the file, or takes the stream away when there are none.
pub(super) fn write(p: &Path, tags: &[String]) -> io::Result<()> {
    let before = holder(p)?;
    // without streams the name would make a file of its own
    if !volume_can(p) { return Err(io::ErrorKind::Unsupported.into()); }
    if tags.is_empty() {
        match fs::remove_file(stream(p)) { Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e), _ => {} }
    } else {
        // written over and then cut, not emptied first: a crash leaves the old tags or the new ones
        let mut f = fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE).open(stream(p))?;
        let text = encode(tags);
        f.write_all(text.as_bytes())?;
        f.set_len(text.len() as u64)?;
    }
    // Windows counts it as a change of the file: sorting by date and backups must not see one
    let after = exact::symlink_metadata(p)?;
    if after.last_write_time() != before.last_write_time() && after.file_size() == before.file_size() {
        let f = fs::OpenOptions::new().access_mode(FILE_WRITE_ATTRIBUTES).share_mode(SHARE_ALL).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(exact(p))?;
        f.set_modified(before.modified()?)?;
    }
    Ok(())
}

/// The volume `p` is on can keep streams.
pub(super) fn volume_can(p: &Path) -> bool {
    let (path, mut root, mut flags) = (jobs::long_path(p), [0u16; 261], 0u32);
    let asked = unsafe {
        GetVolumePathNameW(path.as_ptr(), root.as_mut_ptr(), root.len() as u32) != 0
            && GetVolumeInformationW(root.as_ptr(), ptr::null_mut(), 0, ptr::null_mut(), ptr::null_mut(), &mut flags, ptr::null_mut(), 0) != 0
    };
    // FILE_NAMED_STREAMS
    asked && flags & 0x0004_0000 != 0
}

pub(super) fn id_of(p: &Path) -> Option<FileId> { crate::desk::rename_entry(&exact(p)).map(|(_, (volume, id))| (volume, u128::from_le_bytes(id))) }

/// Where the file with this number is now, on the volume of `near`.
pub(super) fn path_of(id: FileId, near: &Path) -> Option<PathBuf> {
    let root: PathBuf = near.components().take(2).collect();
    let (hint, (volume, _)) = crate::desk::rename_entry(&root)?;
    if volume != id.0 { return None; }
    let wanted = FILE_ID_DESCRIPTOR {
        dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32, Type: ExtendedFileIdType,
        Anonymous: FILE_ID_DESCRIPTOR_0 { ExtendedFileId: FILE_ID_128 { Identifier: id.1.to_le_bytes() } },
    };
    unsafe {
        let h = OpenFileById(hint.as_raw_handle() as _, &wanted, FILE_READ_ATTRIBUTES, SHARE_ALL, ptr::null(), FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        if h == INVALID_HANDLE_VALUE { return None; }
        let mut buf = vec![0u16; 1 << 15];
        let n = GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as u32, 0) as usize;
        CloseHandle(h);
        let text = OsString::from_wide(buf.get(..n)?);
        text.to_str()?.strip_prefix(r"\\?\").filter(|t| t.as_bytes().get(1) == Some(&b':')).map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_says_the_tags_and_nothing_else_is_taken_for_them() {
        let tags = ["invoice".to_string(), "Счёт 2026".into()];
        assert_eq!(decode(&encode(&tags)).unwrap(), tags);
        assert_eq!(decode("WinRust tags 1\r\nok\r\nbad\u{202E}\r\nOK\r\n").unwrap(), ["ok"]);
        assert_eq!(decode("WinRust tags 2\nx"), None);
        assert_eq!(decode(""), None);
        let many = (0..500).map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(decode(&encode(&many)).unwrap().len(), names::MAX_TAGS);
    }

    #[test]
    fn tags_travel_with_the_file_and_leave_its_date_and_content() {
        let d = env::temp_dir().join(format!("rx-stream-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.txt"), d.join("b.txt"));
        fs::write(&a, "content").unwrap();
        let old = SystemTimeAt(1_600_000_000).get();
        fs::File::options().write(true).open(&a).unwrap().set_modified(old).unwrap();
        let id = id_of(&a);
        if !volume_can(&a) || write(&a, &["one".to_string()]).is_err() { fs::remove_dir_all(d).unwrap(); return; } // no streams here: nothing to test
        write(&a, &["a longer list".to_string(), "two".into()]).unwrap();
        write(&a, &["one".to_string(), "two".into()]).unwrap();
        fs::rename(&a, &b).unwrap();
        assert_eq!(read(&b).unwrap(), ["one", "two"]);
        assert_eq!((fs::read_to_string(&b).unwrap().as_str(), fs::metadata(&b).unwrap().modified().unwrap()), ("content", old));
        assert_eq!(id_of(&b), id);
        assert_eq!(id.and_then(|id| path_of(id, &d)).map(|p| p.file_name().unwrap().to_owned()), Some("b.txt".into()));
        write(&d, &["folder".to_string()]).unwrap();
        assert_eq!(read(&d).unwrap(), ["folder"]);
        write(&b, &[]).unwrap();
        assert_eq!(read(&b).unwrap(), Vec::<String>::new());
        fs::remove_dir_all(d).unwrap();
    }

    struct SystemTimeAt(u64);
    impl SystemTimeAt { fn get(&self) -> std::time::SystemTime { std::time::UNIX_EPOCH + std::time::Duration::from_secs(self.0) } }
}

//! What may be overwritten, what is only unlinked and what is left alone. No calls to Windows here.
use windows_sys::Win32::Storage::FileSystem::*;

/// Why something is not touched.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Why { ReadOnly, HardLinks(u32), Compressed, Sparse, Encrypted, Cloud, Network, System, Special, Changed, NotEmpty, Failed(String) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    File,
    /// A symlink, junction or mount point: the link goes, what it points to is never looked at.
    Link,
    Folder,
}

const ONLINE: u32 = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
const NAME_SURROGATE: u32 = 0x2000_0000;

/// `links`: how many names the file has.
pub(crate) fn classify(attrs: u32, tag: u32, links: u32) -> Result<Kind, Why> {
    let reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    // the 16 cloud tags differ in the bits 0xF000; a provider keeps its own copies, so overwriting here would be a lie
    if attrs & ONLINE != 0 || (reparse && tag & 0xFFFF_0FFF == 0x9000_001A) { return Err(Why::Cloud); }
    if reparse { return if tag & NAME_SURROGATE != 0 { Ok(Kind::Link) } else { Err(Why::Special) }; }
    // on a folder these flags only say how new files in it are stored
    if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 { return Ok(Kind::Folder); }
    if attrs & FILE_ATTRIBUTE_READONLY != 0 { return Err(Why::ReadOnly); }
    if attrs & FILE_ATTRIBUTE_COMPRESSED != 0 { return Err(Why::Compressed); }
    if attrs & FILE_ATTRIBUTE_SPARSE_FILE != 0 { return Err(Why::Sparse); }
    if attrs & FILE_ATTRIBUTE_ENCRYPTED != 0 { return Err(Why::Encrypted); }
    if links > 1 { return Err(Why::HardLinks(links)); }
    Ok(Kind::File)
}

/// A path as Windows reports it, in the form two of them are compared in.
pub(crate) fn plain(p: &str) -> String { p.strip_prefix(r"\\?\").unwrap_or(p).trim_end_matches('\\').to_lowercase() }

/// `inside`: nothing in these folders (nor they) is touched. `whole`: these, and every folder above them, may not be deleted
/// as a whole, though what is in them may. Drive roots never, and Windows' own folders at the top of any drive.
pub(crate) fn protected(path: &str, inside: &[String], whole: &[String]) -> bool {
    let path = plain(path);
    let under = |p: &str, dir: &str| p.strip_prefix(dir).is_some_and(|r| r.is_empty() || r.starts_with('\\'));
    if path.len() <= 2 { return true; }
    let top = path.split('\\').nth(1).unwrap_or("");
    matches!(top, "$recycle.bin" | "system volume information" | "$winreagent" | "recovery" | "boot" | "efi")
        || inside.iter().any(|d| under(&path, &plain(d)))
        || whole.iter().any(|d| under(&plain(d), &path))
}

/// How many bytes are written over a file of `size` bytes that has `allocated` on the disk: to the end of its last
/// cluster, unless it is so small that NTFS may keep it in its own table, where writing more would move it elsewhere.
pub(crate) fn fill_length(size: u64, allocated: u64) -> u64 {
    if allocated >= 4096 { size.max(allocated) } else { size }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_unlinked_and_what_cannot_be_overwritten_is_left() {
        let a = FILE_ATTRIBUTE_ARCHIVE;
        assert_eq!(classify(a, 0, 1), Ok(Kind::File));
        assert_eq!(classify(a, 0, 3), Err(Why::HardLinks(3)));
        let link = FILE_ATTRIBUTE_REPARSE_POINT;
        for tag in [0xA000_000C, 0xA000_0003] { assert_eq!(classify(link | FILE_ATTRIBUTE_DIRECTORY, tag, 1), Ok(Kind::Link)); }
        assert_eq!(classify(link, 0x8000_0013, 1), Err(Why::Special));
        assert_eq!(classify(link, 0x9000_701A, 1), Err(Why::Cloud));
        assert_eq!(classify(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, 0, 1), Err(Why::Cloud));
        assert_eq!(classify(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_READONLY, 0, 1), Ok(Kind::Folder));
        for (attr, why) in [(FILE_ATTRIBUTE_READONLY, Why::ReadOnly), (FILE_ATTRIBUTE_COMPRESSED, Why::Compressed), (FILE_ATTRIBUTE_SPARSE_FILE, Why::Sparse), (FILE_ATTRIBUTE_ENCRYPTED, Why::Encrypted)] {
            assert_eq!(classify(a | attr, 0, 1), Err(why));
        }
    }

    #[test]
    fn system_folders_and_what_holds_them_are_protected() {
        let inside = [r"C:\Windows".to_string(), r"C:\Program Files".into()];
        let whole = [r"C:\Users\me".to_string()];
        for p in [r"C:\", r"D:", r"\\?\C:\Windows", r"c:\windows\system32\x.dll", r"C:\Program Files\a", r"C:\Users", r"C:\Users\me", r"E:\$RECYCLE.BIN\S-1\x", r"D:\System Volume Information"] {
            assert!(protected(p, &inside, &whole), "{p}");
        }
        for p in [r"C:\Windows.old\x", r"C:\Users\me\Documents", r"\\?\C:\Users\me\a.txt", r"C:\Users\mel", r"D:\data\boot\x"] {
            assert!(!protected(p, &inside, &whole), "{p}");
        }
    }

    #[test]
    fn the_last_cluster_is_filled_but_a_tiny_file_does_not_grow() {
        assert_eq!(fill_length(10, 4096), 4096);
        assert_eq!(fill_length(5000, 8192), 8192);
        assert_eq!(fill_length(100, 104), 100);
        assert_eq!(fill_length(0, 0), 0);
    }
}

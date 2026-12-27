//! "Checksums…": SHA-256, SHA-1, MD5, SHA-512 and CRC32 of files and folders in one pass, compared with a pasted value or
//! saved as a checksum file, and "Verify checksums" for such a file.
mod algo;
mod report;
mod save;
mod sumfile;
mod texts;
mod window;
mod work;

use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::HWND;

pub(crate) use texts::{label, verify_label};

/// A `.sha256`, `.sha1`, `.md5`, `.sha512` or `.sfv` file.
pub(crate) fn is_sum_file(p: &Path) -> bool { p.extension().is_some_and(|e| algo::Algo::of_extension(&e.to_string_lossy()).is_some()) && crate::exact::metadata(p).is_ok_and(|m| m.is_file()) }

pub(crate) fn start(h: HWND, paths: Vec<PathBuf>) { if !paths.is_empty() { window::open(h, paths, false); } }

pub(crate) fn verify(h: HWND, path: PathBuf) { window::open(h, vec![path], true); }

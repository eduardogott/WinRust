//! "Save as…": a `.sha256` (or other) file beside what was read, written whole or not at all.
use super::{algo::{ALL, Algo}, sumfile, texts, work::{Entry, State, base_of}};
use crate::*;
use windows::{core::{HSTRING, PCWSTR, w}, Win32::{System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
    UI::Shell::{Common::COMDLG_FILTERSPEC, FOS_FORCEFILESYSTEM, FileSaveDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH}}};

/// The rows of the file at `to`: every name from its folder. Err: the folder the file has to be in (or above).
pub(super) fn rows(to: &Path, paths: &[PathBuf], entries: &[Entry], algo: Algo) -> Result<Vec<(String, String)>, PathBuf> {
    let folder = to.parent().unwrap_or(Path::new(""));
    entries.iter().filter_map(|e| match &e.state { State::Done(s) => Some((e, s[algo as usize].clone()?)), _ => None })
        .map(|(e, sum)| match e.path.strip_prefix(folder) {
            Ok(rel) => Ok((rel.to_string_lossy().replace('\\', "/"), sum)),
            Err(_) => Err(base_of(paths)),
        }).collect()
}

/// The name the dialog starts with.
fn suggested(paths: &[PathBuf], base: &Path, algo: Algo) -> String {
    let name = match paths { [p] => p.file_name(), _ => base.file_name() };
    format!("{}.{}", name.map_or("checksums".into(), |n| n.to_string_lossy().into_owned()), algo.extension())
}

/// Where the user wants it, and the kind the chosen file type or extension says.
fn ask(h: HWND, folder: &Path, name: &str, algo: Algo) -> Option<(PathBuf, Algo)> {
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM).ok()?; // the overwrite question is on by default
        let patterns: Vec<HSTRING> = ALL.iter().map(|a| HSTRING::from(format!("*.{}", a.extension()))).collect();
        let names: Vec<HSTRING> = ALL.iter().map(|a| HSTRING::from(a.name())).collect();
        let filters: Vec<COMDLG_FILTERSPEC> = names.iter().zip(&patterns).map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }).collect();
        d.SetFileTypes(&filters).ok()?;
        d.SetFileTypeIndex(algo as u32 + 1).ok()?;
        d.SetDefaultExtension(w!("sha256")).ok()?; // with this set, the dialog follows the chosen type
        d.SetFileName(&HSTRING::from(name)).ok()?;
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder.as_os_str()), None) { let _ = d.SetFolder(&item); }
        d.Show(Some(windows::Win32::Foundation::HWND(h as _))).ok()?;
        let got = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = got.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(got.0 as _));
        let path = path?;
        let algo = path.extension().and_then(|e| Algo::of_extension(&e.to_string_lossy()))
            .or_else(|| d.GetFileTypeIndex().ok().and_then(|i| ALL.get(i.wrapping_sub(1) as usize).copied()))?;
        Some((path, algo))
    }
}

pub(super) fn save(h: HWND, paths: &[PathBuf], entries: &[Entry], algo: Algo) {
    let base = base_of(paths);
    let Some((to, algo)) = ask(h, &base, &suggested(paths, &base, algo), algo) else { return };
    // never over one of the files that were read: that would be its end
    if entries.iter().any(|e| jobs::is_itself(&e.path, &to)) { return; }
    let rows = match rows(&to, paths, entries, algo) {
        Ok(rows) => rows,
        Err(folder) => return warn(h, &texts::save_elsewhere(&folder.to_string_lossy())),
    };
    let tmp = to.with_file_name(format!("{}.{}.tmp", to.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    let wrote = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)
        .and_then(|mut f| std::io::Write::write_all(&mut f, sumfile::write(algo, &rows).as_bytes()))
        .and_then(|()| std::fs::rename(&tmp, &to));
    if let Err(e) = wrote {
        let _ = std::fs::remove_file(&tmp);
        warn(h, &format!("{}: {e}", to.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_written_from_the_folder_of_the_checksum_file() {
        let mut sums: super::super::algo::Sums = Default::default();
        sums[Algo::Md5 as usize] = Some("aa".into());
        let paths = [PathBuf::from(r"C:\d\sub"), PathBuf::from(r"C:\d\a.iso")];
        let e = |p: &str, state| Entry { path: p.into(), name: p.into(), size: 0, online: false, want: None, state };
        let entries = [e(r"C:\d\sub\b", State::Done(sums.clone())), e(r"C:\d\a.iso", State::Done(sums)), e(r"C:\d\c", State::Missing)];
        assert_eq!(rows(Path::new(r"C:\d\x.md5"), &paths, &entries, Algo::Md5).unwrap(), [("sub/b".to_string(), "aa".to_string()), ("a.iso".into(), "aa".into())]);
        assert_eq!(rows(Path::new(r"C:\d\sub\x.md5"), &paths, &entries, Algo::Md5), Err(PathBuf::from(r"C:\d")));
        assert_eq!(suggested(&paths, Path::new(r"C:\d"), Algo::Sha256), "d.sha256");
        assert_eq!(suggested(&paths[1..], Path::new(r"C:\d"), Algo::Sha1), "a.iso.sha1");
    }
}

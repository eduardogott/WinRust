//! Finding files: through the index of rust-search, which knows every NTFS disk, and through the one Windows keeps
//! where that is not installed or knows of nothing. Nothing is indexed here.
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// What the service of rust-search finds on all disks, best names first. Empty when it is not running.
pub fn everywhere(query: &str, max: usize) -> Vec<Hit> {
    pick(winrust_common::search::ask_all(query), max).into_iter().map(|path| Hit { name: name(&path), folder: std::path::Path::new(&path).is_dir(), path }).collect()
}
/// Apps are found as apps, and what programs keep for themselves comes after what people keep.
fn pick(found: Vec<String>, max: usize) -> Vec<String> {
    let (own, others): (Vec<_>, Vec<_>) = found.into_iter().filter(|p| !p.contains(OF_NO_USE[1])).partition(|p| !p.contains(OF_NO_USE[0]));
    own.into_iter().chain(others).take(max).collect()
}
fn name(path: &str) -> String {
    let p = path.trim_end_matches('\\');
    p.rsplit('\\').next().unwrap_or(p).to_string()
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| !h.path.is_empty() && !OF_NO_USE.iter().any(|p| h.path.contains(p)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_files_come_before_those_of_programs() {
        let found = [r"C:\Users\a\AppData\Local\x\notes.db", r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Notes.lnk", r"D:\notes.txt", r"C:\Users\a\notes"];
        let picked = |max| pick(found.map(String::from).to_vec(), max);
        assert_eq!(picked(8), [found[2], found[3], found[0]]);
        assert_eq!(picked(1), [found[2]]);
        assert_eq!([name(found[2]), name(r"C:\Users\"), name("C:")], ["notes.txt", "Users", "C:"]);
    }
}

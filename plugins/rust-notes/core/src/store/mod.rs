//! Notes on the disk: notebooks and sections are folders, a page is a `.md` file whose name is its title. Everything stays
//! readable by any other program; the only thing of our own is `.order`, the names of a folder in the order the person gave them.
mod file;
mod names;
mod search;

pub use file::{Ends, Loaded, Stored, Trouble, load, save};
pub use names::{free, safe, title_from};
pub use search::{Hit, search};

use std::path::{Path, PathBuf};

pub const ORDER: &str = ".order";
/// Pictures put into pages of a folder.
pub const PICTURES: &str = "images";
const DEEPEST: usize = 6;
const MOST: usize = 50_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Page { pub title: String, pub path: PathBuf }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder { pub name: String, pub path: PathBuf, pub folders: Vec<Folder>, pub pages: Vec<Page> }

pub fn is_page(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

impl Folder {
    pub fn read(path: &Path) -> std::io::Result<Folder> {
        let mut left = MOST;
        let mut f = Folder { name: name(path), path: path.to_path_buf(), ..Folder::default() };
        std::fs::read_dir(path)?;
        fill(&mut f, 0, &mut left);
        Ok(f)
    }

    /// The folder itself or one within it.
    pub fn find(&self, path: &Path) -> Option<&Folder> {
        if self.path == path { return Some(self) }
        self.folders.iter().filter(|f| path.starts_with(&f.path)).find_map(|f| f.find(path))
    }

    pub fn all_pages(&self) -> Vec<&Page> {
        self.pages.iter().chain(self.folders.iter().flat_map(Folder::all_pages)).collect()
    }
}

fn fill(f: &mut Folder, deep: usize, left: &mut usize) {
    let Ok(all) = std::fs::read_dir(&f.path) else { return };
    let mut empty = None;
    for e in all.flatten() {
        let (p, n) = (e.path(), e.file_name().to_string_lossy().into_owned());
        // `file_type` does not follow links, so a folder cannot hold itself
        let Ok(t) = e.file_type() else { continue };
        if n.starts_with('.') || *left == 0 { continue }
        *left -= 1;
        if t.is_dir() && deep < DEEPEST {
            let mut g = Folder { name: n, path: p, ..Folder::default() };
            fill(&mut g, deep + 1, left);
            if g.name == PICTURES && g.pages.is_empty() && g.folders.is_empty() { empty = Some(()) } else { f.folders.push(g) }
        } else if t.is_file() && is_page(&p) {
            f.pages.push(Page { title: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path: p });
        }
    }
    let _ = empty;
    let order = order(&f.path);
    let rank = |n: &str| order.iter().position(|o| o == n).unwrap_or(usize::MAX);
    f.folders.sort_by_cached_key(|g| (rank(&g.name), natural(&g.name)));
    f.pages.sort_by_cached_key(|p| (rank(&name(&p.path)), natural(&p.title)));
}

/// Numbers in names count as numbers: "Day 2" comes before "Day 10".
fn natural(s: &str) -> Vec<(bool, u64, String)> {
    let mut out: Vec<(bool, u64, String)> = Vec::new();
    for c in s.to_lowercase().chars() {
        match (c.to_digit(10), out.last_mut()) {
            (Some(d), Some((false, n, _))) => *n = n.saturating_mul(10).saturating_add(d as u64),
            (Some(d), _) => out.push((false, d as u64, String::new())),
            (None, Some((true, _, t))) => t.push(c),
            (None, _) => out.push((true, 0, c.into())),
        }
    }
    out
}

fn order(dir: &Path) -> Vec<String> {
    let f = dir.join(ORDER);
    if std::fs::metadata(&f).is_ok_and(|m| m.len() < 4 << 20) { std::fs::read_to_string(f).unwrap_or_default().lines().map(String::from).collect() } else { Vec::new() }
}

/// Remembers the order in which the names of a folder stand.
pub fn set_order(dir: &Path, names: &[String]) -> std::io::Result<()> {
    file::replace(&dir.join(ORDER), (names.join("\n") + "\n").as_bytes())
}

/// Puts `this` before `before`, or at the end. Both are names in `dir`; `now` is the order that is shown.
pub fn arrange(dir: &Path, now: &[String], this: &str, before: Option<&str>) -> std::io::Result<()> {
    let mut v: Vec<String> = now.iter().filter(|n| *n != this).cloned().collect();
    let at = before.and_then(|b| v.iter().position(|n| n == b)).unwrap_or(v.len());
    v.insert(at, this.to_string());
    // names of the other kind (folders for pages) keep their lines
    let rest: Vec<String> = order(dir).into_iter().filter(|n| !v.contains(n)).collect();
    v.extend(rest);
    set_order(dir, &v)
}

fn new_name_in_order(dir: &Path, old: &str, new: Option<&str>) {
    let mut v = order(dir);
    if let Some(i) = v.iter().position(|n| n == old) {
        match new { Some(n) => v[i] = n.into(), None => _ = v.remove(i) }
        let _ = set_order(dir, &v);
    }
}

pub fn new_page(dir: &Path, title: &str) -> std::io::Result<PathBuf> {
    let p = free(dir, &safe(title), "md");
    std::fs::OpenOptions::new().write(true).create_new(true).open(&p)?;
    Ok(p)
}

pub fn new_folder(dir: &Path, title: &str) -> std::io::Result<PathBuf> {
    let p = free(dir, &safe(title), "");
    std::fs::create_dir(&p)?;
    Ok(p)
}

/// Gives a page or a folder another name. The path it has then.
pub fn rename(path: &Path, title: &str) -> std::io::Result<PathBuf> {
    let (Some(dir), title) = (path.parent(), safe(title)) else { return Err(std::io::ErrorKind::InvalidInput.into()) };
    let ext = if path.is_dir() { String::new() } else { path.extension().unwrap_or_default().to_string_lossy().into_owned() };
    let plain = dir.join(names::with(&title, &ext));
    if plain == path { return Ok(plain) }
    // only the case is different: the name is "taken" by the file itself
    let same = name(&plain).to_lowercase() == name(path).to_lowercase();
    let to = if same { plain } else { free(dir, &title, &ext) };
    std::fs::rename(path, &to)?;
    new_name_in_order(dir, &name(path), Some(&name(&to)));
    Ok(to)
}

/// Moves a page or a folder into another folder. Pictures a page shows go with it only as copies: another page may show them, too.
pub fn move_to(path: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    let from = path.parent().unwrap_or(path);
    if from == dir { return Ok(path.to_path_buf()) }
    if dir.starts_with(path) { return Err(std::io::ErrorKind::InvalidInput.into()) }
    let folder = path.is_dir();
    let (stem, ext) = if folder { (name(path), String::new()) } else { (path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path.extension().unwrap_or_default().to_string_lossy().into_owned()) };
    let to = free(dir, &stem, &ext);
    if !folder { pictures(path, from, dir)?; }
    std::fs::rename(path, &to)?;
    new_name_in_order(from, &name(path), None);
    Ok(to)
}

fn pictures(page: &Path, from: &Path, dir: &Path) -> std::io::Result<()> {
    let Ok(l) = load(page) else { return Ok(()) };
    for line in crate::lines::scan(&l.text) {
        for s in crate::inline::spans(&l.text[line.body..line.tail], &|_| None) {
            let crate::inline::What::Picture(u) = s.what else { continue };
            let Some(n) = u.strip_prefix("images/").filter(|n| !n.contains(['/', '\\', ':']) && *n != "..") else { continue };
            let (a, z) = (from.join(PICTURES).join(n), dir.join(PICTURES).join(n));
            if a.is_file() && !z.exists() {
                std::fs::create_dir_all(dir.join(PICTURES))?;
                std::fs::copy(a, z)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

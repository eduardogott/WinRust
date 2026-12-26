//! Which files have a tag now: the list checked against the disk, the rows of a search, and what a folder on screen tells.

use super::{index::{Entry, FileId, Index}, names, store, stream};
use crate::*;
use crate::finding::SearchStep;
use std::{io, sync::Mutex, time::{Duration, Instant}};

const MOST_HITS: usize = 5000;
const MOST_ROWS: usize = 5000; // of a folder on screen, looked at for their tags

/// What became of a file of the list.
#[derive(Debug, PartialEq)]
enum Fate { There(Option<FileId>), Moved(String), Gone, Unseen } // Unseen: its drive is not there

/// `now`: the number of the file at the old path, if there is one. `find`: where the file with the old number is.
fn fate(now: Option<Option<FileId>>, known: Option<FileId>, drive: bool, find: impl FnOnce(FileId) -> Option<PathBuf>) -> Fate {
    if now.is_some_and(|id| id.is_none() || known.is_none() || id == known) { return Fate::There(now.flatten().or(known)); }
    if !drive { return Fate::Unseen; }
    // another file under the old name: an editor that saves by replacing, unless the old one lives on elsewhere
    let elsewhere = known.and_then(find).filter(|p| !finding::in_recycle_bin(&p.to_string_lossy()));
    match (elsewhere.and_then(|p| p.to_str().map(str::to_string)), now) {
        (Some(p), _) => Fate::Moved(p),
        (None, Some(id)) => Fate::There(id),
        (None, None) => Fate::Gone,
    }
}

fn look(e: &Entry) -> (Fate, Option<fs::Metadata>) {
    let p = Path::new(&e.path);
    let far = finding::remote(p);
    let seen = exact::symlink_metadata(p).ok();
    let now = seen.as_ref().map(|_| if far { None } else { stream::id_of(p) });
    let root: PathBuf = p.components().take(2).collect();
    let missing = seen.is_none();
    let fate = fate(now, e.id.filter(|_| !far), !missing || root.exists(), |id| stream::path_of(id, p));
    let seen = match &fate { Fate::Moved(to) => exact::symlink_metadata(to).ok(), _ => seen };
    (fate, seen)
}

/// Looks for each file of `some`. The rows of those that are there, and the entries that have to be written new: (old path, new one).
fn check(some: &[Entry], today: u32, live: impl Fn() -> bool) -> (Vec<Row>, Vec<(String, Entry)>) {
    let (mut rows, mut news) = (Vec::new(), Vec::new());
    for e in some {
        if !live() { break; }
        let (fate, seen) = look(e);
        let mut new = e.clone();
        match fate {
            Fate::There(id) => (new.id, new.gone) = (id, None),
            Fate::Moved(to) => (new.path, new.gone) = (to, None),
            Fate::Gone => new.gone = e.gone.or(Some(today)),
            Fate::Unseen => {}
        }
        if let (None, Some(m)) = (new.gone, seen) {
            let dir = m.is_dir();
            rows.push(Row { name: new.path.clone(), dir, size: if dir { SIZE_UNKNOWN } else { m.len() }, time: m.last_write_time(), icon: -1, thumb: -2, hdr: false, grp: -1 });
        }
        if new != *e { news.push((e.path.clone(), new)); }
    }
    (rows, news)
}

/// Writes what `check` found, except where another window changed the entry meanwhile.
fn settle(before: &Index, news: Vec<(String, Entry)>) {
    if news.is_empty() { return; }
    let done = store::update(|i| {
        let mut changed = false;
        for (old, new) in news {
            if i.get(&old) != before.get(&old) { continue; }
            i.remove(&old);
            if new.path == old || i.get(&new.path).is_none() { i.put(new); }
            changed = true;
        }
        changed
    });
    if done.is_ok() { store::tell(); }
}

/// After the start: reads the list and looks for the files on the drives of this computer.
pub(super) fn first_look() {
    let index = store::fresh();
    store::tell();
    let near: Vec<Entry> = index.iter().filter(|e| !finding::remote(Path::new(&e.path))).cloned().collect();
    settle(&index, check(&near, store::today(), || true).1);
}

fn inside(path: &str, root: &str) -> bool {
    let (path, root) = (path.to_lowercase(), root.trim_end_matches('\\').to_lowercase());
    path.strip_prefix(&root).is_some_and(|rest| rest.starts_with('\\'))
}

/// Shows the files a text with `tag:` asks for. False: it asks for none.
pub(crate) fn search(h: HWND, q: &str) -> bool {
    let Some(query) = names::query(q) else { return false };
    let dir = cur_dir();
    let (root, where_) = match finding::effective_scope(ui::search_scope(), &dir) {
        finding::SearchScope::All => (None, String::new()),
        finding::SearchScope::Drive => (finding::drive_of(&dir).map(|d| format!("{d}:")), format!(" · {}", finding::scope_chip_label(finding::SearchScope::Drive, &dir))),
        finding::SearchScope::Folder => (Some(dir.to_string_lossy().into_owned()), format!(" · {}", finding::scope_chip_label(finding::SearchScope::Folder, &dir))),
    };
    finding::prepare_search_list(h, q, Vec::new(), &where_, "", true);
    let (era, hw, q) = (wm::LISTING.current(), h as isize, q.to_string());
    std::thread::spawn(move || {
        let index = store::fresh();
        let name = |p: &str| p.rsplit('\\').next().unwrap_or(p).to_string();
        let mut hits: Vec<Entry> = index.iter().filter(|e| root.as_ref().is_none_or(|r| inside(&e.path, r)) && query.fits(&name(&e.path), &e.tags)).cloned().collect();
        let cut = hits.len() > MOST_HITS;
        hits.truncate(MOST_HITS);
        // a network that does not answer holds up its own files only
        let (far, near): (Vec<_>, Vec<_>) = hits.into_iter().partition(|e| finding::remote(Path::new(&e.path)));
        for (some, done) in [(near, far.is_empty()), (far, true)] {
            let (rows, news) = check(&some, store::today(), || wm::LISTING.is_live(era));
            settle(&index, news);
            if !wm::LISTING.is_live(era) { return; }
            let _ = wm::SEARCH.post(hw, SearchStep { era, q: q.clone(), where_: where_.clone(), rows, done, cut, flipped: false });
            if done { return; }
        }
    });
    true
}

static LAST: Mutex<Option<(PathBuf, Instant)>> = Mutex::new(None);

/// A folder came on screen: files that brought tags along (from another program, another computer, a backup) join the list.
pub(crate) fn folder_shown(dir: &Path) {
    if desk() || this_pc(dir) || !dir.is_absolute() || in_archive(dir) || finding::drive_of(dir).is_none() { return; }
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_ref().is_some_and(|(d, t)| d == dir && t.elapsed() < Duration::from_secs(3)) { return; } // reloads come in bursts
        *last = Some((dir.to_path_buf(), Instant::now()));
    }
    let dir = dir.to_path_buf();
    super::later(move || learn(&dir));
}

fn in_archive(dir: &Path) -> bool { arc::split(dir).is_some() }

fn learn(dir: &Path) {
    if finding::remote(dir) || !stream::volume_can(dir) { return; }
    let index = store::now();
    let mut news: Vec<Entry> = Vec::new();
    for e in exact::read_dir(dir).into_iter().flatten().flatten().take(MOST_ROWS) {
        let (Ok(m), path) = (e.metadata(), e.path()) else { continue };
        if m.file_type().is_symlink() || !stream::can_hold(m.file_attributes()) { continue; }
        let Some(text) = path.to_str() else { continue };
        let Ok(tags) = stream::read(&path) else { continue };
        news.extend(told(index.get(text), text, tags, |tags| stream::write(&path, tags)).map(|e| Entry { id: stream::id_of(&path), ..e }));
    }
    if news.is_empty() { return; }
    let done = store::update(|i| {
        let mut changed = false;
        for e in news { if i.get(&e.path) == index.get(&e.path) { changed |= i.put(e); } }
        changed
    });
    if done.is_ok() { store::tell(); }
}

/// The new entry of a file whose stream says `tags`; None: nothing to change. Tags that the file could not take yet are tried
/// again. A file without a stream keeps what the list says: a program that saves by replacing the file drops it.
fn told(known: Option<&Entry>, path: &str, tags: Vec<String>, write: impl FnOnce(&[String]) -> io::Result<()>) -> Option<Entry> {
    match known {
        Some(e) if e.only_here || (tags.is_empty() && !e.tags.is_empty()) => {
            let written = write(&e.tags).is_ok();
            (written && e.only_here || e.gone.is_some()).then(|| Entry { only_here: !written, gone: None, ..e.clone() })
        }
        Some(e) if names::equal(&e.tags, &tags) && e.gone.is_none() => None,
        None if tags.is_empty() => None,
        _ => Some(Entry { path: path.to_string(), tags, ..Entry::default() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(tags: &[&str]) -> Entry { Entry { path: r"C:\a".into(), tags: tags.iter().map(|t| t.to_string()).collect(), ..Entry::default() } }

    #[test]
    fn a_file_is_followed_by_its_number() {
        let (one, two) = ((1, 1), (1, 2));
        let nowhere = |_: FileId| None;
        assert_eq!(fate(Some(Some(one)), Some(one), true, nowhere), Fate::There(Some(one)));
        assert_eq!(fate(Some(None), Some(one), true, nowhere), Fate::There(Some(one))); // a drive that has no numbers now
        assert_eq!(fate(Some(Some(two)), Some(one), true, nowhere), Fate::There(Some(two))); // saved by replacing it
        assert_eq!(fate(Some(Some(two)), Some(one), true, |_| Some(r"C:\b".into())), Fate::Moved(r"C:\b".into()));
        assert_eq!(fate(None, Some(one), true, |_| Some(r"C:\b".into())), Fate::Moved(r"C:\b".into()));
        assert_eq!(fate(None, Some(one), true, |_| Some(r"C:\$Recycle.Bin\S-1\$R1".into())), Fate::Gone);
        assert_eq!(fate(None, None, true, nowhere), Fate::Gone);
        assert_eq!(fate(None, Some(one), false, |_| panic!("the drive is not there")), Fate::Unseen);
    }

    #[test]
    fn a_folder_on_screen_teaches_the_list() {
        let v = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let (ok, no) = (|_: &[String]| Ok(()), |_: &[String]| Err(io::ErrorKind::PermissionDenied.into()));
        assert_eq!(told(None, r"C:\a", v(&[]), ok), None);
        assert_eq!(told(None, r"C:\a", v(&["x"]), ok), Some(e(&["x"]))); // it came from another computer
        assert_eq!(told(Some(&e(&["x"])), r"C:\a", v(&["X"]), ok), None);
        assert_eq!(told(Some(&e(&["x"])), r"C:\a", v(&["y"]), ok), Some(e(&["y"])));
        assert_eq!(told(Some(&e(&["x"])), r"C:\a", v(&[]), ok), None); // the stream was lost: it is put back
        let waiting = Entry { only_here: true, ..e(&["new"]) };
        assert_eq!(told(Some(&waiting), r"C:\a", v(&["old"]), no), None);
        assert_eq!(told(Some(&waiting), r"C:\a", v(&["old"]), ok), Some(e(&["new"])));
    }

    #[test]
    fn a_folder_holds_what_is_in_it_and_not_its_neighbour() {
        assert!(inside(r"C:\Work\a", r"c:\work"));
        assert!(inside(r"C:\a", r"C:\"));
        assert!(!inside(r"C:\Workshop\a", r"C:\Work"));
        assert!(!inside(r"C:\Work", r"C:\Work"));
    }

    #[test]
    fn checking_gives_rows_for_files_and_marks_the_missing() {
        let d = env::temp_dir().join(format!("rx-tagcheck-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a"), "abc").unwrap();
        let at = |n: &str| Entry { path: d.join(n).to_string_lossy().into_owned(), ..e(&["x"]) };
        let (rows, news) = check(&[at("a"), at("lost")], 7, || true);
        assert_eq!(rows.iter().map(|r| (Path::new(&r.name).file_name().unwrap().to_owned(), r.size)).collect::<Vec<_>>(), [("a".into(), 3)]);
        assert_eq!(news.iter().find(|n| n.0.ends_with("lost")).unwrap().1.gone, Some(7));
        fs::remove_dir_all(d).unwrap();
    }
}

//! Finding the files and reading each once, away from the window.
use super::{algo::{Algo, Hasher, Sums}, sumfile};
use crate::exact::{self, exact};
use std::{fs, io::{self, Read}, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}}};
use windows_sys::Win32::Storage::FileSystem::*;

pub(crate) const MAX_FILES: usize = 20_000;
const ONLINE: u32 = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

#[derive(Clone, Debug)]
pub(crate) enum State {
    Waiting,
    Done(Sums),
    /// Verifying: the file is there and its value is another.
    Changed,
    Matches,
    Missing,
    Online,
    BadName,
    Failed(String),
}

#[derive(Clone)]
pub(crate) struct Entry { pub(crate) path: PathBuf, pub(crate) name: String, pub(crate) size: u64, pub(crate) online: bool, pub(crate) want: Option<(Algo, String)>, pub(crate) state: State }

impl Entry {
    fn new(path: PathBuf, name: String, m: Option<&fs::Metadata>) -> Entry {
        let online = m.is_some_and(|m| m.file_attributes() & ONLINE != 0);
        Entry { path, name, size: m.map_or(0, |m| m.len()), online, want: None, state: State::Waiting }
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    pub(crate) entries: Mutex<Vec<Entry>>,
    pub(crate) done: AtomicU64,
    pub(crate) total: AtomicU64,
    pub(crate) changed: AtomicU64, // counts up when `entries` changed
    pub(crate) listed: AtomicBool,
    pub(crate) finished: AtomicBool,
    pub(crate) cancel: AtomicBool,
    pub(crate) cut: AtomicBool, // more than MAX_FILES, or lines of a checksum file were left out
    pub(crate) bad_lines: AtomicU64,
    pub(crate) error: Mutex<Option<String>>, // the checksum file itself could not be read
}

impl Shared {
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Entry>> { self.entries.lock().unwrap_or_else(|e| e.into_inner()) }
    fn stopped(&self) -> bool { self.cancel.load(Relaxed) }
    fn touch(&self) { self.changed.fetch_add(1, Relaxed); }
}

/// The folder all of `paths` are in, so names can be told apart.
pub(crate) fn base_of(paths: &[PathBuf]) -> PathBuf {
    let mut base = paths.first().and_then(|p| p.parent()).unwrap_or(Path::new("")).to_path_buf();
    while !paths.iter().all(|p| p.starts_with(&base)) && base.pop() {}
    base
}

fn name_below(base: &Path, p: &Path) -> String { p.strip_prefix(base).unwrap_or(p).to_string_lossy().replace('\\', "/") }

/// The files of the selection, folders with all below them. Links inside folders are not followed.
pub(crate) fn collect(paths: &[PathBuf], limit: usize, stop: &AtomicBool) -> (Vec<Entry>, bool) {
    let base = base_of(paths);
    let (mut out, mut cut) = (Vec::new(), false);
    let mut todo: Vec<(PathBuf, bool)> = paths.iter().rev().map(|p| (p.clone(), true)).collect();
    while let Some((p, chosen)) = todo.pop() {
        if stop.load(Relaxed) { break; }
        // a chosen link to a file is read like the file, as when it is opened
        let m = if chosen { exact::metadata(&p) } else { exact::symlink_metadata(&p) };
        let name = name_below(&base, &p);
        match m {
            Ok(m) if !chosen && m.file_type().is_symlink() => {}
            Ok(m) if m.is_dir() => {
                let mut inside: Vec<PathBuf> = match exact::read_dir(&p) {
                    Ok(rd) => rd.flatten().map(|e| p.join(e.file_name())).collect(),
                    Err(e) => { out.push(Entry { state: State::Failed(e.to_string()), ..Entry::new(p, name, None) }); continue; }
                };
                inside.sort();
                todo.extend(inside.into_iter().rev().map(|p| (p, false)));
            }
            _ if out.len() >= limit => { cut = true; break; }
            Ok(m) => out.push(Entry::new(p, name, Some(&m))),
            Err(e) => out.push(Entry { state: State::Failed(e.to_string()), ..Entry::new(p, name, None) }),
        }
    }
    (out, cut)
}

/// The files a checksum file names, below its own folder.
pub(crate) fn listed(sum_file: &Path) -> io::Result<(Vec<Entry>, usize, bool)> {
    let mut bytes = Vec::new();
    open(sum_file, false)?.take(sumfile::MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > sumfile::MAX_BYTES { return Err(io::Error::from(io::ErrorKind::FileTooLarge)); }
    let sfv = sum_file.extension().is_some_and(|e| e.eq_ignore_ascii_case("sfv"));
    let parsed = sumfile::parse(&sumfile::decode(&bytes), sfv);
    let base = sum_file.parent().unwrap_or(Path::new(""));
    let entries = parsed.lines.into_iter().map(|l| {
        let Some(parts) = sumfile::safe_parts(&l.name) else { return Entry { state: State::BadName, ..Entry::new(PathBuf::new(), l.name.clone(), None) } };
        let path = parts.iter().fold(base.to_path_buf(), |p, part| p.join(part));
        let m = exact::metadata(&path).ok().filter(|m| m.is_file());
        let e = Entry::new(path, l.name.clone(), m.as_ref());
        Entry { state: if m.is_some() { State::Waiting } else { State::Missing }, want: Some((l.algo, l.sum)), ..e }
    }).collect();
    Ok((entries, parsed.bad, parsed.cut))
}

/// `download`: an online-only file may be fetched; else reading it fails instead.
fn open(p: &Path, download: bool) -> io::Result<fs::File> {
    let flags = FILE_FLAG_SEQUENTIAL_SCAN | if download { 0 } else { FILE_FLAG_OPEN_NO_RECALL };
    fs::OpenOptions::new().read(true).custom_flags(flags).open(exact(p))
}

/// None: cancelled.
fn hash(p: &Path, wanted: &[Algo], download: bool, shared: &Shared, buf: &mut [u8]) -> io::Result<Option<Sums>> {
    let mut file = open(p, download)?;
    let mut hasher = Hasher::new(wanted)?;
    loop {
        if shared.stopped() { return Ok(None); }
        let n = match file.read(buf) { Ok(n) => n, Err(e) if e.kind() == io::ErrorKind::Interrupted => continue, Err(e) => return Err(e) };
        if n == 0 { break; }
        hasher.update(&buf[..n])?;
        shared.done.fetch_add(n as u64, Relaxed);
    }
    hasher.finish().map(Some)
}

/// What to read: the selection (all five values), or what a checksum file names (its own value only).
pub(crate) enum Task { Make(Vec<PathBuf>), Verify(PathBuf) }

/// `ask`: the number and bytes of the online-only files; true = fetch them.
pub(crate) fn run(task: Task, shared: &Arc<Shared>, ask: impl FnOnce(usize, u64) -> bool) {
    let entries = match task {
        Task::Make(paths) => {
            let (entries, cut) = collect(&paths, MAX_FILES, &shared.cancel);
            shared.cut.store(cut, Relaxed);
            entries
        }
        Task::Verify(file) => match listed(&file) {
            Ok((entries, bad, cut)) => { shared.bad_lines.store(bad as u64, Relaxed); shared.cut.store(cut, Relaxed); entries }
            Err(e) => { *shared.error.lock().unwrap_or_else(|p| p.into_inner()) = Some(e.to_string()); Vec::new() }
        },
    };
    let waiting = |e: &&Entry| matches!(e.state, State::Waiting);
    let online: Vec<u64> = entries.iter().filter(waiting).filter(|e| e.online).map(|e| e.size).collect();
    let fetch = !online.is_empty() && !shared.stopped() && ask(online.len(), online.iter().sum());
    let todo: Vec<(usize, Entry)> = entries.iter().enumerate().filter(|(_, e)| matches!(e.state, State::Waiting)).map(|(i, e)| (i, e.clone())).collect();
    shared.total.store(todo.iter().filter(|(_, e)| fetch || !e.online).map(|(_, e)| e.size).sum(), Relaxed);
    *shared.lock() = entries;
    shared.listed.store(true, Relaxed);
    shared.touch();
    let mut buf = vec![0u8; 1 << 20];
    for (i, e) in todo {
        if shared.stopped() { break; }
        let wanted: Vec<Algo> = e.want.as_ref().map_or_else(|| super::algo::ALL.to_vec(), |w| vec![w.0]);
        let state = if e.online && !fetch { State::Online } else {
            match hash(&e.path, &wanted, e.online, shared, &mut buf) {
                Ok(Some(sums)) => match &e.want {
                    Some((algo, want)) => if sums[*algo as usize].as_ref() == Some(want) { State::Matches } else { State::Changed },
                    None => State::Done(sums),
                },
                Ok(None) => break,
                Err(err) if err.kind() == io::ErrorKind::NotFound => State::Missing,
                Err(_) if shared.stopped() => break,
                Err(err) => State::Failed(err.to_string()),
            }
        };
        shared.lock()[i].state = state;
        shared.touch();
    }
    shared.finished.store(true, Relaxed);
    shared.touch();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winrust-sum-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::write(d.join("a.txt"), "abc").unwrap();
        fs::write(d.join("sub/b.txt"), "abc").unwrap();
        d
    }

    fn go(task: Task) -> Arc<Shared> {
        let s = Arc::new(Shared::default());
        run(task, &s, |_, _| false);
        s
    }

    #[test]
    fn folders_are_walked_up_to_the_limit() {
        let d = dir("walk");
        let s = go(Task::Make(vec![d.join("sub"), d.join("a.txt")]));
        let e = s.lock().clone();
        assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["sub/b.txt", "a.txt"]);
        assert!(e.iter().all(|e| matches!(&e.state, State::Done(s) if s.iter().all(Option::is_some))));
        assert_eq!((s.done.load(Relaxed), s.total.load(Relaxed)), (6, 6));
        let (some, cut) = collect(std::slice::from_ref(&d), 1, &AtomicBool::new(false));
        assert_eq!((some.len(), cut), (1, true));
        assert!(!collect(std::slice::from_ref(&d), 2, &AtomicBool::new(false)).1);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_checksum_file_tells_ok_changed_and_missing() {
        let d = dir("verify");
        let abc = "900150983cd24fb0d6963f7d28e17f72";
        fs::write(d.join("x.md5"), format!("{abc} *a.txt\n{} *sub/b.txt\n{abc} *gone\n{abc} *../a.txt\njunk\n", "0".repeat(32))).unwrap();
        let s = go(Task::Verify(d.join("x.md5")));
        let states: Vec<String> = s.lock().iter().map(|e| format!("{:?}", e.state)).collect();
        assert_eq!(states, ["Matches", "Changed", "Missing", "BadName"]);
        assert_eq!(s.bad_lines.load(Relaxed), 1);
        assert!(go(Task::Verify(d.join("none.md5"))).error.lock().unwrap().is_some());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_cancelled_run_reads_nothing() {
        let d = dir("cancel");
        let s = Arc::new(Shared::default());
        s.cancel.store(true, Relaxed);
        run(Task::Make(vec![d.join("a.txt")]), &s, |_, _| false);
        assert!(s.finished.load(Relaxed) && s.done.load(Relaxed) == 0);
        fs::remove_dir_all(&d).unwrap();
    }
}

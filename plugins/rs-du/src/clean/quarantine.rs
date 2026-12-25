//! What the cleaner took and can give back. A run of the cleaner moves files to a folder on their own drive, one folder per
//! run, and writes down where each one came from.
use super::*;
use super::files::{Held, Holder, close, erase, move_new, size_of};
use std::os::windows::fs::OpenOptionsExt;
use windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION;

/// Days a run is kept unless the user set another number (`--keep-days`).
const DAYS: u64 = 7;
/// Runs of the versions before the number was written down: they promised this.
const OLD_DAYS: u64 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row { pub(super) stamp: u64, pub(super) from: PathBuf, pub(super) held: PathBuf }

/// One cleaning, over all its drives.
pub(super) struct Run { pub(super) stamp: u64, pub(super) days: u64, pub(super) rows: Vec<(Row, u64)> }

impl Run {
    pub(super) fn bytes(&self) -> u64 { self.rows.iter().map(|r| r.1).sum() }
    pub(super) fn days_left(&self) -> u64 { left(self.stamp, self.days, now()) }
}

fn left(stamp: u64, days: u64, now: u64) -> u64 { days.saturating_sub(now.saturating_sub(stamp) / 86400) }

/// The list of one drive: a line `<unix time> TAB <original path> TAB <quarantined path>` per file or folder, and
/// `#run TAB <unix time> TAB <days>` per run. Older versions skip the second kind.
#[derive(Default, Debug, PartialEq)]
struct List { rows: Vec<Row>, days: HashMap<u64, u64> }

impl List {
    /// Rows whose quarantined path is not inside `root` are dropped: purging deletes that path.
    fn parse(text: &str, root: &Path) -> List {
        let mut l = List::default();
        for line in text.lines() {
            let mut f = line.splitn(3, '\t');
            let (Some(a), Some(b), Some(c)) = (f.next(), f.next(), f.next()) else { continue };
            if a == "#run" {
                if let (Ok(stamp), Ok(days)) = (b.parse(), c.parse()) { l.days.insert(stamp, days); }
            } else if let Ok(stamp) = a.parse() {
                let held = PathBuf::from(c);
                if held.starts_with(root) && held != root && !held.components().any(|c| c == std::path::Component::ParentDir) { l.rows.push(Row { stamp, from: b.into(), held }); }
            }
        }
        l
    }

    fn days(&self, stamp: u64) -> u64 { self.days.get(&stamp).copied().unwrap_or(OLD_DAYS) }

    fn text(&self) -> String {
        let mut s: String = self.days.iter().filter(|(t, _)| self.rows.iter().any(|r| r.stamp == **t)).map(|(t, d)| format!("#run\t{t}\t{d}\n")).collect();
        for r in &self.rows { s += &row_line(r); }
        s
    }
}

fn row_line(r: &Row) -> String { format!("{}\t{}\t{}\n", r.stamp, r.from.display(), r.held.display()) }

/// The quarantine of one drive.
pub(super) struct Depot { list: PathBuf, root: PathBuf, private: bool }

/// Only one rs-du changes the lists at a time: another one would write its older copy over the new rows.
struct Lock(#[allow(dead_code)] fs::File);

impl Depot {
    /// The list lies next to rs-du.exe (Program Files, admin-only), not in the quarantine folder: under a drive root any
    /// user can create and edit files, and a forged row would make this elevated process delete or move any path.
    pub(super) fn of(drive: char) -> Depot {
        let d = drive.to_ascii_uppercase();
        Depot { list: beside_exe(&format!("quarantine-{d}.tsv")), root: PathBuf::from(format!(r"{d}:\.rs-du-quarantine")), private: true }
    }

    fn all() -> impl Iterator<Item = Depot> { ('A'..='Z').map(Depot::of).filter(|d| d.list.is_file() && d.root.is_dir()) }

    fn lock(&self) -> Option<Lock> {
        let p = self.list.with_file_name("quarantine.lock");
        for _ in 0..100 {
            match fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(&p) {
                Ok(f) => return Some(Lock(f)),
                Err(e) if e.raw_os_error() != Some(ERROR_SHARING_VIOLATION as i32) => break, // no rights: waiting will not help
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        eprintln!("{}", tf!("не удалось открыть {} (нужны права администратора, или чистильщик уже работает)", "cannot open {} (run as administrator, or the cleaner is already working)", ja: "{} を開けません (管理者として実行するか、クリーナーの終了を待ってください)", pt: "não foi possível abrir {} (execute como administrador, ou a limpeza já está em andamento)", zh: "无法打开 {}（请以管理员身份运行，或清理程序正在运行）", es: "no se puede abrir {} (ejecuta como administrador, o el limpiador ya está trabajando)", de: "{} kann nicht geöffnet werden (als Administrator ausführen, oder der Reiniger arbeitet bereits)", fr: "impossible d’ouvrir {} (exécutez en tant qu’administrateur, ou le nettoyeur est déjà en cours)", tr: "{} açılamadı (yönetici olarak çalıştırın ya da temizleyici zaten çalışıyor)", tw: "無法開啟 {}（請以系統管理員身分執行，或清理工具正在執行）", uk: "не вдалося відкрити {} (потрібні права адміністратора, або очищувач уже працює)", p.display()));
        None
    }

    /// None when a list exists but cannot be read: treating that as empty would let `save` erase it.
    fn load(&self) -> Option<List> {
        match fs::read_to_string(&self.list) {
            Ok(t) => Some(List::parse(&t, &self.root)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(List::default()),
            Err(e) => { eprintln!("{}: {e}", self.list.display()); None }
        }
    }

    fn save(&self, l: &List) {
        let tmp = self.list.with_extension("tmp"); // a cut-off write must not lose the list
        if let Err(e) = fs::write(&tmp, l.text()).and_then(|_| fs::rename(&tmp, &self.list)) { eprintln!("{}: {e}", self.list.display()); }
    }

    /// Makes the folder of a run, or opens the one this run made, and holds it.
    fn open_run(&self, stamp: u64, made: bool) -> Option<(PathBuf, Held)> {
        fs::create_dir_all(&self.root).ok()?;
        if self.private && !close(&self.root) { return None; } // better not cleaned than open to the other users
        let dir = self.root.join(stamp.to_string());
        // one that is there before its run is not ours: whoever made it may still have access
        if fs::create_dir(&dir).is_err() && !made { return None; }
        let held = Held::new(&dir)?;
        Some((dir, held))
    }

    /// Moves `paths` into the run `stamp`; `done` hears of each (path, whether it is in quarantine now, its size when it was
    /// not in `paths` itself). Of a folder that is in use everything that is not goes.
    pub(super) fn take(&self, stamp: u64, days: u64, paths: Vec<PathBuf>, mut done: impl FnMut(&Path, bool, Option<u64>)) {
        if paths.is_empty() { return; }
        let place = self.lock().and_then(|lock| {
            let list = self.load()?;
            let (dir, held) = self.open_run(stamp, list.days.contains_key(&stamp))?;
            Some((lock, list, dir, held))
        });
        let Some((_lock, list, dir, _held)) = place else { return paths.iter().for_each(|p| done(p, false, None)) };
        // past every number this run has used, on the disk or in the list: a name used twice would mix up two files
        let used = list.rows.iter().filter(|r| r.stamp == stamp).map(|r| r.held.clone()).chain(fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()));
        let mut n = used.filter_map(|p| p.file_name()?.to_str()?.parse::<usize>().ok()).max().unwrap_or(0);
        let mut head = if list.days.contains_key(&stamp) { String::new() } else { format!("#run\t{stamp}\t{days}\n") };
        let mut batch = paths;
        let mut inner = false; // past the first round the paths come from inside folders that would not move
        let mut holder = Holder::default();
        while !batch.is_empty() {
            // a name that a line of the list cannot hold could not be found again
            let (good, bad): (Vec<_>, Vec<_>) = batch.into_iter().partition(|p| p.to_str().is_some_and(|s| !s.chars().any(char::is_control)));
            bad.iter().for_each(|p| done(p, false, None));
            let rows: Vec<Row> = good.into_iter().map(|from| { n += 1; Row { stamp, from, held: dir.join(n.to_string()) } }).collect();
            // the rows go down before the moves: a moved file with no row could never be restored. A row whose move failed
            // is dropped later, its quarantined path does not exist
            // (an empty line first: a write that was cut off once must not swallow the next row)
            let text = format!("\n{}", std::mem::take(&mut head)) + &rows.iter().map(row_line).collect::<String>();
            let noted = fs::OpenOptions::new().append(true).create(true).open(&self.list).and_then(|mut f| f.write_all(text.as_bytes()).and_then(|_| f.sync_all())).is_ok();
            batch = vec![];
            let size = |p: &Path| inner.then(|| size_of(p));
            for r in rows {
                let real = noted && holder.hold(&r.from);
                if real && move_new(&r.from, &r.held).is_ok() { done(&r.from, true, size(&r.held)); continue; }
                let inside: Vec<PathBuf> = if real && r.from.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    fs::read_dir(&r.from).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink())).map(|e| e.path()).collect()
                } else { vec![] };
                if inside.is_empty() { done(&r.from, false, size(&r.from)); } else { batch.extend(inside); }
            }
            inner = true;
        }
    }

    /// Runs `f` on every row that `pick`s and drops the ones it is done with (true).
    fn each(&self, pick: impl Fn(&Row, &List) -> bool, mut f: impl FnMut(&Row) -> bool) {
        let Some(_lock) = self.lock() else { return };
        let Some(mut l) = self.load() else { return };
        let mut gone = vec![false; l.rows.len()];
        for (r, d) in l.rows.iter().zip(&mut gone) {
            // only what is surely not there: without the rights to look every row would seem gone
            *d = matches!(r.held.try_exists(), Ok(false)) || (pick(r, &l) && f(r));
        }
        let mut i = gone.into_iter();
        l.rows.retain(|_| !i.next().unwrap_or(false));
        self.save(&l);
    }

    /// Removes the folders of finished runs, once nothing holds them.
    fn sweep(&self) { for d in subdirs(&self.root, |_| true) { let _ = fs::remove_dir(d); } } // only empty ones go

    fn purge(&self, pick: impl Fn(&Row, &List) -> bool) -> u64 {
        let (mut freed, mut holder) = (0, Holder::default());
        self.each(pick, |r| {
            if !holder.hold(&r.held) { return false; }
            let before = size_of(&r.held);
            erase(&r.held);
            freed += before.saturating_sub(size_of(&r.held));
            matches!(r.held.try_exists(), Ok(false))
        });
        drop(holder);
        self.sweep();
        freed
    }

    fn restore(&self, pick: impl Fn(&Row, &List) -> bool, mut told: impl FnMut(&Row, Option<PathBuf>)) {
        let mut holder = Holder::default();
        self.each(pick, |r| {
            let to = if holder.hold(&r.held) { put_back(r) } else { None };
            let ok = to.is_some();
            told(r, to);
            ok
        });
        drop(holder);
        self.sweep();
    }
}

/// Moves a row's file back, into the real folder it came from and never through a link put in the way. When something newer
/// took its place it goes beside it as `name (2).ext`.
fn put_back(r: &Row) -> Option<PathBuf> {
    let dir = r.from.parent()?;
    let _dir = Held::make(dir)?;
    (1..1000).map(|n| beside(&r.from, n)).find(|to| matches!(to.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound))
        .filter(|to| move_new(&r.held, to).is_ok())
}

pub(super) fn beside(p: &Path, n: usize) -> PathBuf {
    if n < 2 { return p.into(); }
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy(), p.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())));
    p.with_file_name(format!("{stem} ({n}){ext}"))
}

fn beside_exe(name: &str) -> PathBuf { env::current_exe().expect("exe path").with_file_name(name) }

/// How long the next run will be kept.
pub fn keep_days() -> u64 { fs::read_to_string(beside_exe("quarantine-days.txt")).ok().and_then(|t| t.trim().parse().ok()).filter(|d| (1..=365).contains(d)).unwrap_or(DAYS) }

pub fn set_keep_days(days: u64) -> std::io::Result<()> { fs::write(beside_exe("quarantine-days.txt"), days.to_string()) }

fn on(drive: Option<char>) -> impl Fn(&Depot) -> bool { move |d| drive.is_none_or(|c| d.root.to_string_lossy().starts_with(c.to_ascii_uppercase())) }

/// Deletes the runs whose days are over. This is when their space comes back.
pub fn expire() -> u64 { if denied() { 0 } else { Depot::all().filter(|d| d.load().is_some_and(|l| l.rows.iter().any(|r| left(r.stamp, l.days(r.stamp), now()) == 0))).map(|d| d.purge(|r, l| left(r.stamp, l.days(r.stamp), now()) == 0)).sum() } }

/// Everything in quarantine (on one drive), the newest run first.
pub(super) fn runs(drive: Option<char>) -> Vec<Run> {
    let mut v: Vec<Run> = vec![];
    for d in Depot::all().filter(on(drive)) { gather(&d, &mut v); }
    v.sort_by_key(|r| Reverse(r.stamp));
    v
}

fn gather(d: &Depot, v: &mut Vec<Run>) {
    let Some(l) = d.load() else { return };
    for r in &l.rows {
        if matches!(r.held.try_exists(), Ok(false)) { continue; }
        let at = v.iter().position(|x| x.stamp == r.stamp).unwrap_or_else(|| { v.push(Run { stamp: r.stamp, days: l.days(r.stamp), rows: vec![] }); v.len() - 1 });
        v[at].rows.push((r.clone(), size_of(&r.held)));
    }
}

/// `rows` for good. Returns the bytes freed.
pub(super) fn purge(rows: &[&Row]) -> u64 {
    let set: HashSet<&Path> = rows.iter().map(|r| r.held.as_path()).collect();
    Depot::all().map(|d| if set.iter().any(|p| p.starts_with(&d.root)) { d.purge(|r, _| set.contains(r.held.as_path())) } else { 0 }).sum()
}

/// `rows` back to where they were; `told` hears where each one is now (None: it stayed in quarantine).
pub(super) fn restore(rows: &[&Row], mut told: impl FnMut(&Row, Option<PathBuf>)) {
    let set: HashSet<&Path> = rows.iter().map(|r| r.held.as_path()).collect();
    for d in Depot::all().filter(|d| set.iter().any(|p| p.starts_with(&d.root))) { d.restore(|r, _| set.contains(r.held.as_path()), &mut told); }
}

/// The quarantine is there but closed to us: only administrators may look in.
pub(super) fn denied() -> bool { Depot::all().any(|d| fs::read_dir(&d.root).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)) }

#[cfg(test)]
mod tests {
    use super::*;
    use super::files::test_dir;

    fn depot(d: &Path) -> Depot { Depot { list: d.join("list.tsv"), root: d.join("q"), private: false } }

    fn all(d: &Depot) -> Vec<Run> { let mut v = vec![]; gather(d, &mut v); v }

    #[test]
    fn a_run_comes_back_beside_newer_files() {
        let t = test_dir("undo");
        let (q, home) = (depot(&t), t.join("home"));
        fs::create_dir_all(home.join("dir/sub")).unwrap();
        for (p, s) in [("a.txt", "old"), ("b.txt", "bb"), ("dir/sub/c", "ccc")] { fs::write(home.join(p), s).unwrap(); }
        let mut log = vec![];
        q.take(100, 7, ["a.txt", "b.txt", "dir", "missing"].map(|n| home.join(n)).into(), |p, ok, _| log.push((p.file_name().unwrap().to_string_lossy().into_owned(), ok)));
        assert_eq!(log, [("a.txt".into(), true), ("b.txt".into(), true), ("dir".into(), true), ("missing".into(), false)]);
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
        let runs = all(&q);
        assert_eq!((runs.len(), runs[0].stamp, runs[0].days, runs[0].rows.len(), runs[0].bytes()), (1, 100, 7, 3, 8));

        fs::write(home.join("a.txt"), "new").unwrap(); // made after the cleaning
        let mut told = vec![];
        q.restore(|r, _| !r.from.ends_with("b.txt"), |_, to| told.push(to.unwrap()));
        assert_eq!(told, [home.join("a (2).txt"), home.join("dir")]);
        assert_eq!(fs::read_to_string(home.join("a.txt")).unwrap(), "new");
        assert_eq!(fs::read_to_string(home.join("a (2).txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(home.join("dir/sub/c")).unwrap(), "ccc");
        assert_eq!(all(&q)[0].rows.len(), 1);

        fs::remove_dir_all(&home).unwrap(); // the folder it came from is gone: it is made again
        q.restore(|_, _| true, |_, to| assert!(to.is_some()));
        assert!(home.join("b.txt").is_file() && all(&q).is_empty());
        assert_eq!(fs::read_dir(t.join("q")).unwrap().count(), 0, "empty run folders go");
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn a_folder_in_use_loses_the_rest() {
        let t = test_dir("busy");
        let (q, home) = (depot(&t), t.join("home"));
        fs::create_dir_all(home.join("d")).unwrap();
        for n in ["d/open", "d/free"] { fs::write(home.join(n), "x").unwrap(); }
        let open = fs::OpenOptions::new().read(true).share_mode(1).open(home.join("d/open")).unwrap();
        let mut log = vec![];
        q.take(1, 7, vec![home.join("d")], |p, ok, _| log.push((p.file_name().unwrap().to_string_lossy().into_owned(), ok)));
        log.sort();
        drop(open);
        // Wine moves a folder with open files in it, Windows does not
        assert!(log == [("free".into(), true), ("open".into(), false)] || log == [("d".into(), true)], "{log:?}");
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn runs_end_after_their_days_and_free_their_space() {
        let t = test_dir("expire");
        let q = depot(&t);
        let (day, now) = (86400, now());
        for (n, stamp) in [now - 8 * day, now - 6 * day].into_iter().enumerate() {
            let f = t.join(format!("f{n}"));
            fs::write(&f, "12345").unwrap();
            q.take(stamp, 7, vec![f], |_, ok, _| assert!(ok));
        }
        assert_eq!(q.purge(|r, l| left(r.stamp, l.days(r.stamp), now) == 0), 5);
        let runs = all(&q);
        assert_eq!((runs.len(), runs[0].stamp, runs[0].days_left()), (1, now - 6 * day, 1));
        assert_eq!((left(now, 7, now), left(now + 99, 7, now), left(0, 7, now)), (7, 7, 0));
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn list_round_trip_and_old_lists() {
        let root = Path::new(r"C:\.rs-du-quarantine");
        let mut l = List::default();
        l.rows.push(Row { stamp: 5, from: r"C:\a".into(), held: root.join(r"5\1") });
        l.days.insert(5, 7);
        assert_eq!(List::parse(&l.text(), root), l);
        l.rows.clear();
        assert_eq!(l.text(), "", "a run without files is forgotten");
        let old = List::parse("5\tC:\\a\tC:\\.rs-du-quarantine\\5\\1_a\n", root);
        assert_eq!((old.rows.len(), old.days(5)), (1, 30));
    }

    #[test]
    fn rows_outside_the_quarantine_are_dropped() {
        let t = [r"C:\Windows\System32", r"C:\.rs-du-quarantine\..\Windows", r"D:\.rs-du-quarantine\1\a", r"C:\.rs-du-quarantine"].map(|q| format!("0\tC:\\x\t{q}")).join("\n");
        assert!(List::parse(&t, Path::new(r"C:\.rs-du-quarantine")).rows.is_empty());
    }

    #[test]
    fn names_beside() {
        assert_eq!(beside(Path::new(r"C:\a\b.tar.gz"), 1), Path::new(r"C:\a\b.tar.gz"));
        assert_eq!(beside(Path::new(r"C:\a\b.tar.gz"), 2), Path::new(r"C:\a\b.tar (2).gz"));
        assert_eq!(beside(Path::new(r"C:\a\dir"), 3), Path::new(r"C:\a\dir (3)"));
    }
}

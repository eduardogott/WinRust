use super::{disk::Raw, plan::state, table::*, *};
use std::{fs, path::PathBuf};

/// The folders and the registry key of a user that does not exist.
struct Pc(PathBuf, Roots);

impl Pc {
    fn new(name: &str) -> Pc {
        let d = std::env::temp_dir().join(format!("winrust-backup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let user = format!(r"HKCU\Software\winrust-backup-test-{name}-{}", std::process::id());
        let r = Roots { roaming: d.join("roaming"), local: d.join("local"), shared: d.join("shared"), profile: format!(r"C:\Users\{name}"), user };
        for p in [&r.roaming, &r.local, &r.shared] {
            fs::create_dir_all(p).unwrap();
        }
        Pc(d, r)
    }

    fn put(&self, path: &str, text: impl AsRef<[u8]>) {
        let f = self.0.join(path);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, text).unwrap();
    }

    fn get(&self, path: &str) -> Option<String> {
        fs::read(self.0.join(path)).ok().map(|b| String::from_utf8(b).unwrap())
    }

    fn values(&self) -> Vec<(&'static str, Option<String>)> {
        let (v, odd) = state(&self.1, true);
        assert!(odd.is_empty(), "{odd:?}");
        v.into_iter().map(|(r, v)| (r.id, v)).collect()
    }

    /// Everything the file differs in.
    fn take(&self, text: &str) -> Vec<(&'static Row, Option<String>)> {
        offers(&self.1, &parse(text.as_bytes()).unwrap()).0.into_iter().flat_map(|o| o.changes).map(|c| (c.row, c.then)).collect()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let key: Vec<u16> = self.1.user.trim_start_matches(r"HKCU\").encode_utf16().chain([0]).collect();
        unsafe { windows_sys::Win32::System::Registry::RegDeleteTreeW(windows_sys::Win32::System::Registry::HKEY_CURRENT_USER, key.as_ptr()) };
    }
}

/// A value that every rule of the row's kind takes.
fn sample(r: &Row) -> String {
    match r.kind {
        Kind::Num(_, to) | Kind::Dword(_, to) => to.to_string(),
        Kind::Mark => "on".into(),
        Kind::Word(w) => w[w.len() - 1].into(),
        Kind::Lines(1, _) => "Ünïcode текст".into(),
        Kind::Lines(..) => "[a]\n  b = 1\n\n(default)\n| c".into(),
        Kind::Paths(1, _) => "\"%USERPROFILE%\\a b\\x.exe\" /y".into(),
        Kind::Paths(..) => "%USERPROFILE%\\a\n\\\\server\\share\n%USERPROFILE%".into(),
        Kind::LowPaths(..) => "%USERPROFILE%\\a.exe\tFF0000".into(),
        Kind::Keys(k) => k.iter().map(|k| format!("{k}=1")).collect::<Vec<_>>().join("\n"),
        Kind::KeyPaths(k) => format!("{}=%USERPROFILE%\\v", k[0]),
        Kind::Clock => "1 24 2 31".into(),
    }
}

#[test]
fn every_row_is_named_once_and_stays_in_its_folder() {
    let sane = |a: &At| {
        assert!(!a.path.is_empty() && !a.path.starts_with(['\\', '/']) && !a.path.contains(['/', ':', '%', '?', '"', '<', '>', '|']), "{a:?}");
        assert!(a.path.trim_end_matches('\\').split('\\').all(|p| !p.is_empty() && p != "." && p != ".." && p.trim() == p), "{a:?}");
    };
    for (i, r) in ROWS.iter().enumerate() {
        sane(&r.at);
        assert!(!r.at.path.contains('*') && !r.at.path.ends_with('\\'), "{}: a row is one file or value", r.id);
        assert!(r.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-')) && r.id.len() <= 60, "{}", r.id);
        assert!(!["date", "changed"].contains(&r.id), "a word of the file");
        let topic = topics::topic(r.topic).unwrap_or_else(|| panic!("{}: no topic {}", r.id, r.topic));
        assert!(!topic.name().is_empty(), "{}", topic.id);
        assert_eq!(matches!(r.kind, Kind::Dword(..)), r.at.base == Base::User, "{}", r.id);
        assert_ne!(r.at.base, Base::Machine, "{}: needs an administrator", r.id);
        assert_eq!(r.kind.clean(&sample(r)).as_deref(), Some(sample(r).as_str()), "{}", r.id);
        if r.at.base == Base::Shared {
            assert!(crate::style::SHARED_FILES.contains(&r.at.path), "{}: users may not write it", r.id);
        }
        for o in &ROWS[..i] {
            assert_ne!(o.id, r.id);
            if o.at == r.at {
                let (a, b) = (o.kind.keys().expect(r.id), r.kind.keys().expect(r.id));
                assert!(a.iter().all(|k| !b.contains(k)), "{} and {} share a file and a key", o.id, r.id);
            }
        }
    }
    for (i, n) in NEVER.iter().enumerate() {
        sane(&n.at);
        assert!(!NEVER[..i].iter().any(|o| o.at == n.at), "{:?}", n.at);
        assert!(!ROWS.iter().any(|r| r.at == n.at), "{:?} is both kept and not", n.at);
    }
    assert!(TOPICS.iter().all(|t| ROWS.iter().any(|r| r.topic == t.id)));
}

/// Whether `ROWS` or `NEVER` has the file.
fn known(base: Base, name: &str) -> bool {
    ROWS.iter().any(|r| r.at == At { base, path: ROWS.iter().find(|o| o.at.path == name).map_or("", |o| o.at.path) })
        || NEVER.iter().any(|n| n.at.base == base && (n.at.path == name || n.at.path.split_once('*').is_some_and(|(a, b)| name.starts_with(a) && name.ends_with(b))))
}

/// Files named in the sources of the bar and in the list of shared files: a new one was added without a word here.
#[test]
fn every_file_of_the_bar_has_a_row() {
    for f in crate::style::SHARED_FILES {
        assert!(known(Base::Shared, f), "{f}: add a row to common/src/backup/table.rs");
    }
    let mut todo = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../plugins/topbar/src")];
    let (mut seen, mut missing) = (0, vec![]);
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                for name in fs::read_to_string(&p).unwrap_or_default().split('"').filter(|s| s.starts_with("topbar-") && s.ends_with(".txt") && !s.contains(['{', ' ', '\\'])) {
                    seen += 1;
                    if !known(Base::Roaming, name) {
                        missing.push(name.to_string());
                    }
                }
            }
        }
    }
    assert!(missing.is_empty(), "add a row to common/src/backup/table.rs for {missing:?}");
    assert!(seen == 0 || seen > 50, "the scan finds them no more"); // 0: built without the sources next to it
}

#[test]
fn everything_travels_to_another_pc() {
    let (old, new) = (Pc::new("Ann"), Pc::new("Bob"));
    old.put(r"roaming\topbar-shot.txt", "url = https://x/?key=SECRET\r\nheader.Authorization = SECRET\r\n");
    let all: Vec<_> = ROWS.iter().map(|r| (r, Some(sample(r)))).collect();
    restore(&old.1, &all).unwrap();
    for ((id, got), r) in old.values().into_iter().zip(ROWS) {
        assert_eq!((id, got), (r.id, Some(sample(r))));
    }
    assert!(old.get(r"roaming\topbar-start-program.txt").unwrap().contains(r"C:\Users\Ann\a b\x.exe"));
    assert_eq!(old.get(r"roaming\topbar-app-colors.txt").unwrap(), "c:\\users\\ann\\a.exe\tFF0000\n");

    let text = collect(&old.1, true, &[]).text;
    assert!(!text.contains("Ann") && !text.contains("ann") && !text.contains("SECRET") && !text.contains("https"), "{text}");
    new.put(r"roaming\topbar-shot.txt", "url = https://mine\r\n");
    new.put(r"roaming\rtaskmgr\settings.ini", "x=5\ny=6\nview=3\n");
    restore(&new.1, &new.take(&text)).unwrap();
    assert!(new.values() == old.values());
    assert!(new.take(&text).is_empty(), "nothing left to do");
    assert!(new.get(r"roaming\topbar-start-program.txt").unwrap().contains(r"C:\Users\Bob\a b\x.exe"));
    let shot = new.get(r"roaming\topbar-shot.txt").unwrap();
    assert!(shot.contains("url = https://mine") && shot.contains("folder=C:\\Users\\Bob\\v") && shot.contains("name=1"), "{shot}");
    assert!(new.get(r"roaming\rtaskmgr\settings.ini").unwrap().starts_with("x=5\ny=6\n"), "the window stays where it is");
}

#[test]
fn personal_content_is_only_there_when_asked_for() {
    let pc = Pc::new("personal");
    pc.put(r"roaming\topbar-reminders.txt", "2026-12-31 10:00|Врач\n");
    pc.put(r"shared\side.txt", "top\r\n");
    let saved = collect(&pc.1, false, &["a note".into()]);
    assert!(!saved.text.contains("Врач") && !saved.text.contains("reminders") && saved.text.contains("bar.side = top\n") && saved.text.contains("# a note\n"));
    assert_eq!(saved.count, 1);
    assert!(collect(&pc.1, true, &[]).text.contains("Врач"));
}

#[test]
fn a_default_comes_back_as_the_default() {
    let (old, new) = (Pc::new("default-a"), Pc::new("default-b"));
    old.put(r"roaming\topbar-tray.txt", ""); // no icon on the bar: not the same as no choice
    new.put(r"shared\side.txt", "left");
    new.put(r"roaming\rust-explorer\show-hidden", "");
    new.put(r"roaming\WinRust\wallpaper.txt", "volume=5\nvideo=C:\\v.mp4\n");
    restore(&new.1, &new.take(&collect(&old.1, false, &[]).text)).unwrap();
    assert_eq!(new.get(r"shared\side.txt"), None);
    assert_eq!(new.get(r"roaming\rust-explorer\show-hidden"), None);
    assert_eq!(new.get(r"roaming\topbar-tray.txt").as_deref(), Some(""));
    assert_eq!(new.get(r"roaming\WinRust\wallpaper.txt").as_deref(), Some(""), "both parts of the file went back");
    new.put(r"shared\side.txt", " \r\n"); // how a user without the right to delete it leaves it
    assert_eq!(new.1.now(row("bar.side").unwrap()), Now::Is(None));
}

#[test]
fn undo_brings_back_what_the_restore_changed_and_only_that() {
    let pc = Pc::new("undo");
    pc.put(r"shared\side.txt", "top");
    pc.put(r"roaming\topbar-start-program.txt", "\"C:\\old.exe\" /a");
    let before = pc.values();
    assert!(last_undo(&pc.1).is_none());
    for text in ["bar.side = left\nstart-program = C:\\x.exe\nisland.on = 1\n", "bar.side = right\n"] {
        restore(&pc.1, &pc.take(&format!("WinRust settings 1\n{text}"))).unwrap();
    }
    pc.put(r"roaming\topbar-lock.txt", "1"); // changed after it: not the restore's business
    let u = last_undo(&pc.1).unwrap();
    assert_eq!(u.topics(), [topics::topic("bar").unwrap().name()]);
    undo(&pc.1, &u).unwrap();
    assert_eq!(pc.get(r"shared\side.txt").as_deref(), Some("left"));
    undo(&pc.1, &last_undo(&pc.1).unwrap()).unwrap();
    assert!(last_undo(&pc.1).is_none(), "each is taken back once");
    assert_eq!(pc.get(r"roaming\topbar-lock.txt").as_deref(), Some("1"));
    fs::remove_file(pc.0.join(r"roaming\topbar-lock.txt")).unwrap();
    assert_eq!(pc.values(), before);
}

#[test]
fn a_restore_that_fails_changes_nothing() {
    let pc = Pc::new("fail");
    pc.put(r"shared\side.txt", "top");
    let two = |a: &str, b: &str| vec![(row(a).unwrap(), Some(sample(row(a).unwrap()))), (row(b).unwrap(), Some(sample(row(b).unwrap())))];
    fs::create_dir_all(pc.0.join(r"roaming\topbar-lock.txt")).unwrap(); // a folder in place of the file
    assert!(restore(&pc.1, &two("bar.side", "bar.lock")).is_err());
    assert_eq!(pc.get(r"shared\side.txt").as_deref(), Some("top"));
    // the folder of the second one cannot be made: the first one was written already
    pc.put(r"roaming\rust-explorer", "a file");
    assert!(!restore(&pc.1, &two("bar.side", "explorer.show-hidden")).unwrap_err().partly);
    assert!(last_undo(&pc.1).is_none(), "nothing changed, nothing to undo");
    assert_eq!(pc.get(r"shared\side.txt").as_deref(), Some("top"));
    assert_eq!(pc.get(r"roaming\rust-explorer").as_deref(), Some("a file"));
}

#[test]
fn what_cannot_be_kept_is_left_alone() {
    let pc = Pc::new("odd");
    pc.put(r"roaming\topbar-start.txt", b"\xff\xfeC\0:\0"); // UTF-16
    pc.put(r"roaming\topbar-days.txt", vec![b'a'; 2 << 20]);
    pc.put(r"roaming\topbar-lock.txt", "junk");
    let saved = collect(&pc.1, true, &[]);
    assert_eq!(saved.left_out, ["start-pins", "days"]);
    let file = parse(b"WinRust settings 1\nstart-pins = C:\\a.lnk\ndays = x\nbar.lock = 1\n").unwrap();
    let (offers, odd) = offers(&pc.1, &file);
    assert_eq!((offers.len(), offers[0].text(), odd), (1, "lock: — → 1".to_string(), vec!["start-pins", "days"]));
    assert!(restore(&pc.1, &[(row("start-pins").unwrap(), None)]).is_err());
    assert_eq!(pc.1.raw(row("start-pins").unwrap().at).unwrap(), Raw::Bytes(b"\xff\xfeC\0:\0".to_vec()));
}

#[test]
fn the_preview_names_every_program_the_file_adds() {
    let pc = Pc::new("preview");
    pc.put(r"roaming\topbar-start.txt", "C:\\mine.lnk\n");
    let file = parse(b"WinRust settings 1\nstart-pins:\n| C:\\mine.lnk\n| \\\\evil\\x.exe\n|   C:\\y.exe\nstart-program = calc\nisland.speed = 2\nisland.on = 1\n").unwrap();
    let (o, _) = offers(&pc.1, &file);
    assert_eq!(o.iter().map(|o| o.topic.id).collect::<Vec<_>>(), ["island", "start-program", "start-pins"]);
    assert_eq!(o[0].text(), "speed: — → 2 · on: — → 1");
    assert_eq!((o[1].text(), o[2].text()), ("— → calc".to_string(), "C:\\mine.lnk → строк: 3".to_string()));
    assert_eq!(o[2].added(), [r"\\evil\x.exe", r"  C:\y.exe"]);
    assert!(o[1].topic.class.runs() && o[2].topic.class.runs() && !o[0].topic.class.runs());
}

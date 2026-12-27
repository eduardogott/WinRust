use super::{
    files::{self, Roots, Trimmed},
    store::{Since, format, parse, parse_since},
    table::Names,
    *,
};
use std::{fs, os::windows::process::CommandExt};

/// Folders of a user that does not exist.
struct Home(PathBuf, Roots);

impl Home {
    fn new(name: &str) -> Home {
        let d = std::env::temp_dir().join(format!("winrust-records-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let r = Roots { roaming: Some(d.join("roaming")), local: Some(d.join("local")), temp: Some(d.join("temp")), shared: Some(d.join("shared")) };
        for p in [&r.roaming, &r.local, &r.temp, &r.shared] {
            fs::create_dir_all(p.as_ref().unwrap()).unwrap();
        }
        Home(d, r)
    }

    fn put(&self, path: &str, text: &str) -> PathBuf {
        let f = self.0.join(path);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, text).unwrap();
        f
    }

    fn names(&self, id: &str) -> Vec<String> {
        let mut v: Vec<String> = files::find(&self.1, record(id).unwrap()).iter().map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    fn clear(&self, id: &str) -> usize {
        files::find(&self.1, record(id).unwrap()).iter().filter(|f| files::remove(&self.1, f).unwrap()).count()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn set_time(f: &Path, days_ago: u64) {
    let t = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
    fs::OpenOptions::new().write(true).open(f).unwrap().set_modified(t).unwrap();
}

#[test]
fn every_record_has_texts_an_own_id_and_no_way_out_of_its_folder() {
    for (i, r) in RECORDS.iter().enumerate() {
        assert!(!r.name().is_empty() && !r.about().is_empty() && !r.program.is_empty(), "{}", r.id);
        assert!(RECORDS[..i].iter().all(|o| o.id != r.id && o.name() != r.name()), "{} twice", r.id);
        assert!(!r.places.is_empty());
        for p in r.places {
            assert!(!p.dir.contains("..") && !p.dir.contains(':') && !p.dir.starts_with('\\') && !p.dir.contains('/'), "{}", r.id);
            if let Names::Any = p.names {
                assert!([r"WinRust\mods\data", r"WinRust\startup-backup"].contains(&p.dir), "only a folder that holds nothing else");
            }
        }
    }
}

#[test]
fn names_are_matched_whole() {
    let shot = Names::Digits("Screenshot ", ".png");
    assert!(shot.takes("Screenshot 1766600000000.png") && shot.takes("screenshot 1.PNG"));
    for no in ["Screenshot .png", "Screenshot 2026-12-25.png", "My Screenshot 1.png", "Screenshot 1.png.exe", "Screenshot 1"] {
        assert!(!shot.takes(no), "{no}");
    }
    assert!(Names::Like("", "-crash.log").takes("topbar-crash.log") && !Names::Like("", "-crash.log").takes("-crash.log"));
    assert!(Names::Stamped.takes("2026-12-25 19-04-11 Foo Player") && !Names::Stamped.takes("2026-12-25 19-04-11") && !Names::Stamped.takes("2026-12-25 Foo Player 12345") && !Names::Stamped.takes("ключи и другие папки"));
    assert!(Names::Unpacked.takes("1234-0") && !Names::Unpacked.takes("1234") && !Names::Unpacked.takes("1234-0.done") && !Names::Unpacked.takes("-"));
}

#[test]
fn clearing_takes_only_what_the_table_names() {
    let h = Home::new("only");
    h.put(r"local\WinRust\topbar-crash.log", "x");
    h.put(r"roaming\rtaskmgr\crash.log", "x");
    let stay = [h.put(r"local\WinRust\widgets.txt", "x"), h.put(r"roaming\rtaskmgr\settings.ini", "x"), h.put(r"local\WinRust\sub\a-crash.log", "x"),
        h.put(r"local\WinRust\IconLayouts\save-1.layout", "x"), h.put(r"local\WinRust\notepad-session\disabled.txt", "0")];
    h.put(r"local\WinRust\IconLayouts\auto-03.layout", "x");
    h.put(r"local\WinRust\notepad-session\tab-2.txt", "x");
    assert_eq!(h.names("crash"), ["crash.log", "topbar-crash.log"]);
    h.put(r"shared\dock-seen.txt", "");
    assert!(h.names("dock").is_empty(), "an emptied file is no record");
    assert_eq!((h.clear("crash"), h.clear("icon-layouts"), h.clear("notepad"), h.clear("usage")), (2, 1, 1, 0));
    assert!(stay.iter().all(|f| f.exists()));
}

#[test]
fn nothing_behind_a_junction_is_touched() {
    let h = Home::new("link");
    let theirs = h.put(r"theirs\a.log", "x");
    fs::create_dir_all(h.0.join(r"roaming\WinRust\mods")).unwrap();
    let link = h.0.join(r"roaming\WinRust\mods\logs");
    let made = std::process::Command::new("cmd").raw_arg(format!("/c mklink /J \"{}\" \"{}\"", link.display(), h.0.join("theirs").display())).output();
    if !made.is_ok_and(|o| o.status.success()) || !fs::symlink_metadata(&link).is_ok_and(|m| m.is_symlink()) {
        return; // no junctions here (Wine)
    }
    assert!(h.names("mod-logs").is_empty());
    assert!(theirs.exists());
    let _ = fs::remove_dir(&link);
}

#[test]
fn unpacked_files_go_unless_somebody_worked_in_them() {
    let h = Home::new("zip");
    for n in ["10-0", "10-1", "10-2"] {
        h.put(&format!(r"temp\WinRust-zip\{n}\in\a.txt"), "x");
    }
    let (a, b) = (h.put(r"temp\WinRust-zip\10-0.done", ""), h.put(r"temp\WinRust-zip\10-1.done", ""));
    h.put(r"temp\WinRust-zip\notes.txt", "x");
    set_time(&b, 1); // 10-1 was changed after its marker, 10-2 is still being unpacked
    assert_eq!(h.names("archives"), ["10-0", "10-1", "10-2"]);
    assert_eq!(h.clear("archives"), 1);
    assert_eq!(h.names("archives"), ["10-1", "10-2"]);
    assert!(!a.exists() && b.exists() && h.0.join(r"temp\WinRust-zip\notes.txt").exists());
}

#[test]
fn old_files_and_old_lines_go() {
    let h = Home::new("old");
    let trim = |id: &str, days: u32| -> usize {
        files::find(&h.1, record(id).unwrap()).iter().filter(|f| matches!(files::trim(&h.1, f, days).unwrap(), Trimmed::Done)).count()
    };
    let (old, new) = (h.put(r"local\WinRust\regedit-backups\1.reg", "x"), h.put(r"local\WinRust\regedit-backups\2.reg", "x"));
    set_time(&old, 40);
    assert_eq!((trim("regedit-backups", 90), trim("regedit-backups", 30)), (0, 1));
    assert!(!old.exists() && new.exists());

    let now = unix_now();
    let f = h.put(r"local\WinRust\search-history.tsv", &format!("{now}\tC:\\new\n{}\tC:\\old\n", now - 10 * 86_400));
    assert_eq!((trim("search", 30), trim("search", 7)), (0, 1));
    assert_eq!(fs::read_to_string(&f).unwrap(), format!("{now}\tC:\\new\n"));
    set_time(&f, 8); // nothing was written for longer than that
    assert_eq!(trim("search", 7), 1);
    assert!(!f.exists());
}

#[test]
fn where_a_record_is_kept_is_told_once() {
    let h = Home::new("shown");
    let shown = |id: &str| files::shown(&h.1, record(id).unwrap()).iter().map(|p| p.strip_prefix(&h.0).unwrap().display().to_string()).collect::<Vec<_>>();
    assert_eq!(shown("usage"), [r"roaming\topbar-usage.txt"]);
    assert_eq!(shown("screenshots"), [r"temp\Screenshot *.png"]);
    assert_eq!(shown("notepad"), [r"local\WinRust\notepad-session"]);
    assert_eq!(shown("crash"), [r"local\WinRust\*-crash.log", r"roaming\rtaskmgr\crash.log", r"local\WinRust\fallback.txt"]);
}

#[test]
fn choices_survive_a_round_trip_with_keys_of_other_versions() {
    let m = parse("\u{feff}# note\nusage.remember = OFF\nrun.days=30\nfuture.key = 1\nbroken\n");
    assert_eq!((m["usage.remember"].as_str(), m["run.days"].as_str(), m.len()), ("off", "30", 3));
    assert_eq!(parse(&format(&m)), m);
    assert_eq!((parse_since("12"), parse_since("cleared 12"), parse_since("x")), (Some(Since::Counted(12)), Some(Since::Cleared(12)), None));
}

#[test]
fn a_watch_sees_a_file_that_somebody_else_cleared() {
    let h = Home::new("watch");
    let f = h.put(r"roaming\a.txt", "x");
    let w = Watch::new();
    assert!(w.changed(&f, false), "the first look");
    assert!(!w.changed(&f, true));
    fs::remove_file(&f).unwrap();
    assert!(!w.changed(&f, false), "at most once a second");
    assert!(w.changed(&f, true) && !w.changed(&f, true));
    fs::write(&f, "y").unwrap();
    w.wrote(&f);
    assert!(!w.changed(&f, true));
}

#[test]
fn uninstaller_backups_go_folder_by_folder() {
    let h = Home::new("stamped");
    h.put(r"local\WinRust\uninstaller-backup\2026-12-25 19-04-11 Foo Player\registry.reg", "x");
    let stays = h.put(r"local\WinRust\uninstaller-backup\my notes on programs\a.txt", "x");
    assert_eq!(h.names("uninstaller-backup"), ["2026-12-25 19-04-11 Foo Player"]);
    assert_eq!(h.clear("uninstaller-backup"), 1);
    assert!(h.names("uninstaller-backup").is_empty() && stays.exists());
}

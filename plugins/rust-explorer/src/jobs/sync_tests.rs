use super::*;
use std::{env, fs};
use crate::sync::{plan::{self, Preset}, scan};
use std::sync::atomic::AtomicU64;

struct Two { d: PathBuf, a: PathBuf, b: PathBuf }

fn two(name: &str, left: &[(&str, &str)], right: &[(&str, &str)]) -> Two {
    let d = env::temp_dir().join(format!("rx-sync-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    let (a, b) = (d.join("a"), d.join("b"));
    for (root, files) in [(&a, left), (&b, right)] {
        fs::create_dir_all(root).unwrap();
        for (f, text) in files {
            fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            fs::write(root.join(f), text).unwrap();
        }
    }
    Two { d, a, b }
}

fn agreed(t: &Two, preset: Preset) -> Sync {
    let (stop, seen) = (AtomicBool::new(false), AtomicU64::new(0));
    let w = scan::Watch { stop: &stop, seen: &seen };
    let (Ok(l), Ok(r)) = (scan::tree(&t.a, &w), scan::tree(&t.b, &w)) else { panic!() };
    let mut items = plan::compare(&l, &r);
    for i in &mut items { i.act = plan::preset(i, preset); }
    Sync { left: t.a.clone(), right: t.b.clone(), items, bin_left: true, bin_right: true }
}

/// A bin that is a folder beside the two.
fn go(t: &Two, s: &Sync, p: &Progress) -> (Report, usize) {
    let bin = t.d.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let mut n = 0;
    let r = run(s, p, &mut |path| { n += 1; Ok(fs::rename(path, bin.join(format!("{n}")))?) });
    (r, n)
}

fn read(p: PathBuf) -> String { fs::read_to_string(p).unwrap_or_default() }
fn temps(dir: &Path) -> bool { fs::read_dir(dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".tmp")) }

#[test]
fn a_mirror_copies_replaces_and_bins_the_extra() {
    let t = two("mirror", &[("new", "1"), (r"s\upd", "longer")], &[(r"s\upd", "old"), (r"gone\deep\x", "x")]);
    fs::create_dir_all(t.a.join("empty")).unwrap();
    let s = agreed(&t, Preset::MirrorRight);
    let (r, binned) = go(&t, &s, &Progress::new(String::new()));
    assert_eq!(r.left, []);
    assert_eq!((read(t.b.join("new")), read(t.b.join(r"s\upd")), binned), ("1".into(), "longer".into(), 2));
    assert!(t.b.join("empty").is_dir() && !t.b.join("gone").exists() && !temps(&t.b) && !temps(&t.b.join("s")));
    assert!(r.removed && r.copied.len() == 1);
    assert_eq!(read(t.a.join(r"s\upd")), "longer");
    fs::remove_dir_all(t.d).unwrap();
}

#[test]
fn what_changed_after_the_comparison_is_left_and_reported() {
    let t = two("changed", &[("src", "1"), ("dst", "newer text"), ("back", "1")], &[("dst", "old"), ("extra", "e"), ("back", "22")]);
    let s = agreed(&t, Preset::MirrorRight);
    fs::write(t.a.join("src"), "changed source").unwrap();
    fs::write(t.b.join("dst"), "changed destination").unwrap();
    fs::write(t.a.join("extra"), "now on both").unwrap();
    let (r, binned) = go(&t, &s, &Progress::new(String::new()));
    let left: Vec<_> = r.left.iter().map(|(p, why)| (p.to_string_lossy().into_owned(), *why == Left::Changed)).collect();
    assert_eq!(left, [("dst".to_string(), true), ("src".into(), true), ("extra".into(), true)]);
    assert_eq!((read(t.b.join("dst")), read(t.b.join("extra")), read(t.b.join("back")), binned), ("changed destination".into(), "e".into(), "1".into(), 1));
    assert!(!t.b.join("src").exists());
    fs::remove_dir_all(t.d).unwrap();
}

#[test]
fn a_source_that_went_away_deletes_nothing_and_a_cancel_does_nothing() {
    let t = two("away", &[("a", "1")], &[("b", "2")]);
    let s = agreed(&t, Preset::MirrorRight);
    let p = Progress::new(String::new());
    p.cancel.store(true, Relaxed);
    assert_eq!(go(&t, &s, &p).0.done, 0);
    fs::remove_dir_all(&t.a).unwrap();
    let (r, binned) = go(&t, &s, &Progress::new(String::new()));
    assert_eq!((r.done, r.left.len(), binned, read(t.b.join("b"))), (0, 2, 0, "2".into()));
    fs::remove_dir_all(t.d).unwrap();
}

#[test]
fn without_a_bin_the_file_is_replaced_in_one_step() {
    let t = two("nobin", &[("f", "longer")], &[("f", "old"), ("g", "g")]);
    let mut s = agreed(&t, Preset::MirrorRight);
    (s.bin_left, s.bin_right) = (false, false);
    let (r, binned) = go(&t, &s, &Progress::new(String::new()));
    assert_eq!((r.left.len(), binned, read(t.b.join("f")), t.b.join("g").exists()), (0, 0, "longer".into(), false));
    fs::remove_dir_all(t.d).unwrap();
}

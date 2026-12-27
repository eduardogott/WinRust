use super::*;
use super::super::disk::destroy;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("winrust-shred-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("chosen/sub")).unwrap();
    fs::write(d.join("keep.txt"), "keep").unwrap();
    fs::write(d.join("chosen/a.txt"), "secret").unwrap();
    fs::write(d.join("chosen/sub/b.bin"), vec![1u8; 2_000_000]).unwrap();
    d
}

fn open_guard() -> Guard { Guard { inside: vec![], whole: vec![] } }

fn run(plan: &Plan) -> Vec<Why> {
    let mut buf = Vec::new();
    plan.items.iter().filter_map(|i| destroy(i, &mut buf, &mut |_| {}).err()).collect()
}

#[test]
fn the_chosen_folder_goes_and_nothing_else() {
    let d = dir("folder");
    let p = plan(&[d.join("chosen")], &open_guard(), MAX_ITEMS);
    assert_eq!((p.count(Kind::File), p.count(Kind::Folder), p.bytes, p.left.len()), (2, 2, 2_000_006, 0));
    assert!(p.items.last().unwrap().path.ends_with("chosen"), "a folder comes after what is in it");
    assert_eq!(run(&p), Vec::<Why>::new());
    assert!(!d.join("chosen").exists());
    assert_eq!(fs::read(d.join("keep.txt")).unwrap(), b"keep");
    assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no renamed leftovers");
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn what_changed_or_appeared_after_the_question_stays() {
    let d = dir("changed");
    let p = plan(&[d.join("chosen")], &open_guard(), MAX_ITEMS);
    fs::write(d.join("chosen/new.txt"), "not selected").unwrap();
    // another file under the old name
    fs::rename(d.join("chosen/a.txt"), d.join("a.old")).unwrap();
    fs::write(d.join("chosen/a.txt"), "another").unwrap();
    let left = run(&p);
    assert_eq!(left, [Why::Changed, Why::NotEmpty]);
    assert_eq!(fs::read(d.join("chosen/new.txt")).unwrap(), b"not selected");
    assert_eq!(fs::read(d.join("chosen/a.txt")).unwrap(), b"another");
    assert_eq!(fs::read(d.join("a.old")).unwrap(), b"secret");
    assert!(!d.join("chosen/sub").exists());
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn hard_links_read_only_files_and_protected_folders_are_left() {
    let d = dir("left");
    fs::hard_link(d.join("chosen/a.txt"), d.join("second-name")).unwrap();
    let ro = d.join("chosen/sub/b.bin");
    let mut perm = fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&ro, perm.clone()).unwrap();
    let p = plan(&[d.join("chosen")], &open_guard(), MAX_ITEMS);
    let why: Vec<&Why> = p.left.iter().map(|l| &l.1).collect();
    assert!(why.contains(&&Why::ReadOnly), "{why:?}");
    assert!(why.iter().any(|w| matches!(w, Why::HardLinks(2))), "{why:?}");
    assert_eq!(p.count(Kind::File), 0);
    let guard = Guard { inside: vec![d.to_string_lossy().into_owned()], whole: vec![] };
    let p = plan(&[d.join("keep.txt")], &guard, MAX_ITEMS);
    assert_eq!((p.items.len(), &p.left[0].1), (0, &Why::System));
    assert!(plan(&[d.join("chosen")], &open_guard(), 1).too_many);
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    fs::set_permissions(&ro, perm).unwrap();
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_file_in_use_is_left_as_it_was() {
    let d = dir("busy");
    let p = plan(&[d.join("chosen/a.txt")], &open_guard(), MAX_ITEMS);
    let held = fs::OpenOptions::new().write(true).open(d.join("chosen/a.txt")).unwrap();
    let why = run(&p);
    assert!(matches!(why.as_slice(), [Why::Failed(_)]), "{why:?} {} {:?}", p.items.len(), p.left);
    drop(held);
    assert_eq!(fs::read(d.join("chosen/a.txt")).unwrap(), b"secret");
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_link_goes_alone() {
    let d = dir("link");
    let _ = std::os::windows::fs::symlink_dir(d.join("chosen"), d.join("link")); // needs developer mode; Wine makes none
    if !fs::symlink_metadata(d.join("link")).is_ok_and(|m| m.is_symlink()) { return; }
    let p = plan(&[d.join("link")], &open_guard(), MAX_ITEMS);
    assert_eq!((p.count(Kind::Link), p.items.len()), (1, 1), "{:?}", p.left);
    assert_eq!(run(&p), Vec::<Why>::new());
    assert!(fs::symlink_metadata(d.join("link")).is_err());
    assert_eq!(fs::read(d.join("chosen/a.txt")).unwrap(), b"secret");
    fs::remove_dir_all(&d).unwrap();
}

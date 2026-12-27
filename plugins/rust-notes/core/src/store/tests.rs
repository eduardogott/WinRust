use super::*;
use std::fs;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("notes-core-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn titles_become_names_that_windows_takes() {
    assert_eq!(safe("a/b: c?"), "a-b꞉ c？");
    assert_eq!((safe("CON"), safe("nul.txt"), safe("com1"), safe("console")), ("CON_".into(), "nul.txt_".into(), "com1_".into(), "console".into()));
    assert_eq!((safe(" . "), safe("x.. "), safe("..\\..\\evil")), ("-".into(), "x".into(), "-..-evil".into()));
    assert_eq!(safe(&"é".repeat(500)).chars().count(), 100);
    assert_eq!(title_from("\n\n# **Plan** for [May](x)\ntext").unwrap(), "Plan for May");
    assert_eq!(title_from("```\nx\n```\n---\n"), None);
}

#[test]
fn a_notebook_is_a_folder() {
    let d = Dir::new("book");
    let book = new_folder(&d.0, "Work").unwrap();
    let s = new_folder(&book, "Day 10").unwrap();
    new_folder(&book, "Day 2").unwrap();
    let a = new_page(&s, "A").unwrap();
    let a2 = new_page(&s, "A").unwrap();
    assert!(a2.ends_with("A (2).md"));
    fs::create_dir(s.join(PICTURES)).unwrap();
    fs::write(s.join(PICTURES).join("p.png"), "x").unwrap();
    fs::write(s.join("other.txt"), "x").unwrap();
    fs::write(&a, "![x](images/p.png) ![y](../secret)").unwrap();
    let f = Folder::read(&d.0).unwrap();
    assert_eq!(f.folders[0].folders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Day 2", "Day 10"]);
    let t = f.find(&s).unwrap();
    assert_eq!((t.pages.len(), t.folders.len(), f.all_pages().len()), (2, 0, 2));

    // the order the person gives stays through a new name
    arrange(&s, &["A.md".into(), "A (2).md".into()], "A (2).md", Some("A.md")).unwrap();
    let b = rename(&a2, "B").unwrap();
    let t = Folder::read(&s).unwrap();
    assert_eq!(t.pages.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["B", "A"]);
    assert_eq!(rename(&b, "A").unwrap().file_name().unwrap(), "A (2).md");

    // a page takes its pictures along
    let two = book.join("Day 2");
    let moved = move_to(&a, &two).unwrap();
    assert!(moved.is_file() && two.join("images/p.png").is_file() && s.join("images/p.png").is_file() && !a.exists());
    assert!(move_to(&book, &two).is_err());
}

#[test]
fn a_file_is_written_as_it_was_and_not_over_another_change() {
    let d = Dir::new("file");
    let p = d.0.join("a.md");
    for b in [&b"\xEF\xBB\xBFa\r\nb\xC3\xA9"[..], b"a\nb", b"\xFF\xFEa\0\r\0\n\0", b"\xFE\xFF\0a\0\n"] {
        fs::write(&p, b).unwrap();
        let l = load(&p).unwrap();
        save(&p, &l.text.replace("\r\n", "\n"), &l.stored, false).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b);
    }
    let l = load(&p).unwrap();
    fs::write(&p, "somebody else").unwrap();
    assert!(matches!(save(&p, "mine", &l.stored, false), Err(Trouble::Changed)));
    assert_eq!(fs::read_to_string(&p).unwrap(), "somebody else");
    let s = save(&p, "mine", &l.stored, true).unwrap();
    assert!(!s.stale(&p));
    // only the date is new: not a change
    fs::write(&p, fs::read(&p).unwrap()).unwrap();
    assert!(!s.stale(&p));
    // a file that is gone is written again
    fs::remove_file(&p).unwrap();
    save(&p, "x", &s, false).unwrap();
    fs::write(&p, b"\xFF\xE9").unwrap();
    assert!(matches!(load(&p), Err(Trouble::Letters(_))));
    fs::write(&p, b"MZ\0\0").unwrap();
    assert!(matches!(load(&p), Err(Trouble::NotText)));
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
}

#[test]
fn words_are_found_in_all_pages() {
    let d = Dir::new("search");
    fs::write(d.0.join("Milk.md"), "nothing").unwrap();
    fs::write(d.0.join("List.md"), "eggs\r\nand fresh MILK").unwrap();
    fs::write(d.0.join("None.md"), "bread").unwrap();
    let f = Folder::read(&d.0).unwrap();
    let find = |s: &str| {
        let mut v = Vec::new();
        search(&f.pages, s, &|| true, &mut |h| v.push(h));
        v
    };
    let v = find("milk");
    assert_eq!(v.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["Milk", "List"]);
    assert_eq!((&v[1].piece[v[1].mark.0..v[1].mark.1], v[1].at), ("MILK", (15, 19)));
    assert_eq!(find("eggs milk").len(), 1);
    assert!(find("milk bread").is_empty() && find(" ").is_empty());
}

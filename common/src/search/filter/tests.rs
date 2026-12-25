use super::*;
use crate::search::when::tests::clock;

fn q(s: &str) -> Query {
    parse(s, &clock()).unwrap_or_else(|b| panic!("{s}: {b:?}"))
}
fn file(size: u64) -> Meta {
    Meta { dir: false, size, time: clock().now }
}
fn at(time: u64) -> Meta {
    Meta { dir: false, size: 1, time }
}

#[test]
fn plain_text_is_what_it_was() {
    for s in ["report final", "  *.MP3 a-b -draft ", "- --x", "https://x.y/z", "sise:>10", r"C:\src", "text:foo", "3:2", "a:"] {
        let x = q(s);
        assert!(!x.extended && x.without.is_empty() && x.page.is_none(), "{s}");
        assert_eq!(x.terms, s.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>());
    }
    let x = q("PAGE:2 photo page:3");
    assert_eq!((x.page.as_deref(), x.extended, x.terms.join("|").as_str()), (Some("2"), false, "photo|page:3"));
}

#[test]
fn quotes_and_minus() {
    let x = q("\"My Report\" final -\"old draft\" -v2");
    assert!(x.extended);
    assert_eq!((x.terms, x.without), (vec!["my report".to_string(), "final".into(), "-v2".into()], vec!["old draft".to_string()]));
    let x = q("\"size:>1\" \"unclosed text");
    assert_eq!(x.terms, ["size:>1", "unclosed text"], "a quoted word is no filter; an open quote runs to the end");
    assert!(q("\"\"").terms.is_empty() && q("").terms.is_empty());
}

#[test]
fn sizes() {
    const MB: u64 = 1 << 20;
    for (s, yes, no) in [
        ("size:>10mb", &[10 * MB + 1, u64::MAX - 1][..], &[10 * MB, 0][..]),
        ("SIZE:>=10MB", &[10 * MB], &[10 * MB - 1]),
        ("size:<1gb", &[0, 1024 * MB - 1], &[1024 * MB]),
        ("size:<=1k", &[1024], &[1025]),
        ("size:1mb..5mb", &[MB, 5 * MB], &[MB - 1, 5 * MB + 1]),
        ("size:..5mb", &[0, 5 * MB], &[5 * MB + 1]),
        ("size:5mb..", &[5 * MB, u64::MAX - 1], &[5 * MB - 1]),
        ("size:0", &[0], &[1]),
        ("size:10mb", &[10 * MB, 11 * MB - 1], &[10 * MB - 1, 11 * MB]),
        ("size:1,5mb", &[MB * 3 / 2, MB * 3 / 2 + 100_000], &[MB, MB * 8 / 5 + 1]),
        ("tamanho:>1.5kb", &[1537], &[1536]),
        ("-size:>10mb", &[10 * MB], &[10 * MB + 1]),
        ("размер:>1мб", &[MB + 1], &[MB]),
    ] {
        let x = q(s);
        assert!(x.extended && x.needs_meta() && x.terms.is_empty(), "{s}");
        yes.iter().for_each(|&n| assert!(x.fits_meta(&file(n)), "{s} {n}"));
        no.iter().for_each(|&n| assert!(!x.fits_meta(&file(n)), "{s} {n}"));
        assert!(!x.fits_meta(&Meta { dir: true, size: 0, time: 0 }), "{s}: a folder has no size");
    }
}

#[test]
fn dates() {
    let c = clock();
    let day = |d: i64| (c.midnight)(c.today + d);
    for (s, yes, no) in [
        ("modified:today", &[day(0), c.now, day(1) - 1][..], &[day(0) - 1, day(1)][..]),
        ("modified:yesterday", &[day(-1), day(0) - 1], &[day(0), day(-1) - 1]),
        ("modified:>yesterday", &[day(0)], &[day(0) - 1]),
        ("modified:<today", &[0, day(0) - 1], &[day(0)]),
        ("date:7d", &[c.now, c.now - 7 * 86_400], &[c.now - 7 * 86_400 - 1]),
        ("modified:<7d", &[c.now], &[c.now - 8 * 86_400]),
        ("modified:>7d", &[c.now - 8 * 86_400], &[c.now]),
        ("modified:30d..7d", &[c.now - 8 * 86_400], &[c.now, c.now - 31 * 86_400]),
        ("modified:2026-12-24", &[day(-1)], &[day(0)]),
        ("modified:2026-11..2026-12", &[day(0), day(-24), day(-40)], &[day(7), day(-60)]),
        ("modified:>2026-12-24", &[day(0)], &[day(0) - 1]),
        ("modified:>=2026-12-24", &[day(-1)], &[day(-1) - 1]),
        ("modified:<=2026-12-24", &[day(0) - 1], &[day(0)]),
        ("-modified:today", &[day(0) - 1], &[c.now]),
    ] {
        let x = q(s);
        yes.iter().for_each(|&n| assert!(x.fits_meta(&at(n)), "{s} {n}"));
        no.iter().for_each(|&n| assert!(!x.fits_meta(&at(n)), "{s} {n}"));
    }
    assert!(q("modified:week").fits_meta(&Meta { dir: true, size: 0, time: c.now }), "folders have dates");
}

#[test]
fn folders() {
    let inside = |s: &str, drive: char, path: &str| q(s).fits_folder(drive, &path.split('\\').collect::<Vec<_>>());
    assert!(inside("folder:downloads", 'C', r"Users\Ana\Downloads\a\b.zip"));
    assert!(!inside("folder:downloads", 'C', r"Users\Ana\Downloads"), "the folder itself is not in it");
    assert!(!inside("folder:downloads", 'C', r"Users\Ana\Downloads2\b.zip"));
    assert!(inside("folder:\"My Projects\"", 'D', r"My Projects\x.rs"));
    assert!(inside("pasta:MÚSICA", 'D', r"Música\x.mp3"));
    assert!(inside(r"folder:C:\src", 'C', r"src\x.rs") && !inside(r"folder:C:\src", 'C', r"a\src\x.rs"));
    assert!(inside(r"folder:c:/src/app/", 'C', r"SRC\app\x.rs") && inside(r"folder:src\app", 'C', r"a\src\app\x.rs"));
    assert!(inside("folder:D:", 'D', "x.rs") && inside("folder:#x", 'D', r"#x\a"));
    assert!(!inside("-folder:node_modules", 'C', r"a\node_modules\x.js") && inside("-folder:node_modules", 'C', r"a\x.js"));
    assert!(q(r"folder:D:\x").elsewhere('C') && !q(r"folder:D:\x").elsewhere('D') && !q(r"-folder:D:\x").elsewhere('C') && !q("folder:x").elsewhere('C'));
    assert!(q("folder:x").has_folders() && !q("folder:x").needs_meta());
}

#[test]
fn extensions_and_types() {
    let x = q("ext:jpg,.PNG;*.tar.gz");
    assert!(["a.JPG", "a.png", "x.tar.gz", ".jpg"].iter().all(|n| x.fits_name(n)) && !["jpg", "a.jpgx", "a.gz", "é"].iter().any(|n| x.fits_name(n)));
    assert!(!x.needs_meta());
    assert!(q("-ext:tmp").fits_name("a.txt") && !q("-ext:tmp").fits_name("a.TMP"));
    assert!(q("ext:ДОК").fits_name("a.док"));
    assert!(q("type:image").fits_name("a.webp") && !q("tipo:imagem").fits_name("a.mp4"));
    let (dir, f) = (Meta { dir: true, size: 0, time: 0 }, file(0));
    assert!(q("type:folder").fits_meta(&dir) && !q("type:folder").fits_meta(&f) && q("type:file").fits_meta(&f) && q("-type:folder").fits_meta(&f));
}

#[test]
fn a_filter_that_makes_no_sense_says_so() {
    for s in ["size:", "size:>", "size:big", "size:>10xb", "size:5mb..1mb", "size:..", "size:1.2.3", "size:.5", "size:99999999999999999999", "size:9999999999tb", "size:<0", "size:-1",
        "modified:", "modified:soon", "modified:2026-13", "modified:..", "modified:2026-12..2026-11", "folder:", "folder:\"  \"", "folder:\\", "ext:", "ext:,", "type:", "type:thing", "-size:x", "size:é"] {
        let bad = parse(&format!("report {s}"), &clock()).expect_err(s);
        assert_eq!(bad.empty, s.ends_with(':') || s.contains("\" "), "{s}");
        assert!(bad.message().contains(':'));
    }
    assert!(parse(&"-ext:a ".repeat(33), &clock()).is_err() && parse(&"-ext:a ".repeat(32), &clock()).is_ok());
    assert!(parse(&format!("ext:{}", "a,".repeat(101)), &clock()).is_err());
    assert!(parse("size:>10xb", &clock()).unwrap_err().message().contains("size:>10xb"));
}

#[test]
fn a_filter_alone_shows_the_biggest_or_the_newest_first() {
    assert_eq!(q("size:>1gb").order(), Some(Order::Biggest));
    assert_eq!(q("ext:mkv modified:week size:>1gb").order(), Some(Order::Newest));
    assert_eq!((q("a size:>1gb").order(), q("ext:mkv").order(), q("-size:0").order()), (None, None, None));
}

#[test]
fn arguments_get_their_quotes_back() {
    let j = |a: &[&str]| join_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(j(&["report final", "x"]), "report final x");
    assert_eq!(j(&["folder:My Projects", "x"]), "folder:\"My Projects\" x");
    assert_eq!(j(&["-folder:a b size:>1gb x"]), "-folder:\"a b\" size:>1gb x");
    assert_eq!(j(&["folder:src size:>1gb"]), "folder:src size:>1gb");
    assert_eq!(j(&["folder:\"a b\" c"]), "folder:\"a b\" c");
}

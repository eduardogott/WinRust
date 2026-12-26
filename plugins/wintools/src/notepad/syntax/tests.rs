use super::{Kind, Kind::*, of};
use std::path::Path;

/// The coloured parts of a text, line by line, as (text, kind).
fn read(name: &str, text: &str) -> Vec<(String, Kind)> {
    let l = of(Path::new(name)).unwrap();
    let (mut open, mut v) = (0, vec![]);
    for line in text.split('\n') {
        let s: Vec<u16> = line.encode_utf16().collect();
        let mut last = 0;
        let next = l.line(&s, open, true, &mut |a, b, k| {
            assert!(a >= last && a < b && b <= s.len(), "{name}: {a}..{b} in {line:?}");
            last = b;
            v.push((String::from_utf16_lossy(&s[a..b]), k));
        });
        // without the words it must come to the same end
        assert_eq!(l.line(&s, open, false, &mut |_, _, _| {}), next);
        open = next;
    }
    v
}
fn check(name: &str, text: &str, want: &[(&str, Kind)]) {
    let got = read(name, text);
    assert_eq!(got.iter().map(|(s, k)| (s.as_str(), *k)).collect::<Vec<_>>(), want, "{name}");
}

#[test]
fn the_name_says_the_format() {
    let name = |p: &str| of(Path::new(p)).map(|l| l.name());
    assert_eq!([name(r"C:\a\B.JSON"), name("Dockerfile"), name("Cargo.toml"), name(".gitignore"), name("x.tar.md")], [Some("JSON"), Some("Shell"), Some("TOML"), Some("Shell"), Some("Markdown")]);
    assert_eq!([name("notes.txt"), name("json"), name("a."), name("")], [None, Some("JSON"), None, None]);
}

#[test]
fn json() {
    check("a.json", "{\"a\\\"b\" : \"c:\", \"n\": -1.5e3, \"t\": true}", &[("\"a\\\"b\"", Key), ("\"c:\"", Str), ("\"n\"", Key), ("1.5e3", Number), ("\"t\"", Key), ("true", Word)]);
    check("a.json", "/* a\nb */ 1 // 2", &[("/* a", Comment), ("b */", Comment), ("1", Number), ("// 2", Comment)]);
    check("a.json", "\"open\n1", &[("\"open", Str), ("1", Number)]);
}

#[test]
fn code_and_its_long_strings() {
    check("a.rs", "let x1 = r#\"a\n\"b\"# + 0x1F; for_ 'a \"\\\"\"", &[("let", Word), ("r#\"a", Str), ("\"b\"#", Str), ("0x1F", Number), ("\"\\\"\"", Str)]);
    check("a.py", "\"\"\"doc\nend\"\"\" def f(): # no\nа#б", &[("\"\"\"doc", Str), ("end\"\"\"", Str), ("def", Word), ("# no", Comment)]);
    check("a.js", "`a\n${b}` // c", &[("`a", Str), ("${b}`", Str), ("// c", Comment)]);
    check("a.lua", "--[[ x\ny ]] -- z", &[("--[[ x", Comment), ("y ]]", Comment), ("-- z", Comment)]);
    check("a.c", "https://x 'a'", &[("'a'", Str)]);
}

#[test]
fn scripts() {
    check("a.ps1", "IF ($a) { \"`\"b\" } <# c\n#> # d", &[("IF", Word), ("\"`\"b\"", Str), ("<# c", Comment), ("#>", Comment), ("# d", Comment)]);
    check("a.bat", "@REM hi\nremove x\n:: c\nEcho %1", &[("REM hi", Comment), (":: c", Comment), ("Echo", Word), ("1", Number)]);
    check("a.sh", "echo $# 'a\nb' # c", &[("echo", Word), ("'a", Str), ("b'", Str), ("# c", Comment)]);
}

#[test]
fn settings_files() {
    check("a.ini", "[one two]\n key = \"v\" 5\n; no\nplain words 5", &[("[one two]", Word), ("key", Key), ("\"v\"", Str), ("5", Number), ("; no", Comment)]);
    check("a.toml", "[[a.b]] # c\nx = [1, 'a']\n[1, 2]\ny = \"\"\"\nk = 1\n\"\"\"", &[("[[a.b]]", Word), ("# c", Comment), ("x", Key), ("1", Number), ("'a'", Str), ("1", Number), ("2", Number), ("y", Key), ("\"\"\"", Str), ("k = 1", Str), ("\"\"\"", Str)]);
    check("a.yml", "- name: http://a:b # c\n  at: 12:30\nk:\n  - on", &[("name", Key), ("# c", Comment), ("at", Key), ("12", Number), ("30", Number), ("k", Key), ("on", Word)]);
}

#[test]
fn markup() {
    check("a.xml", "<?xml v=\"1\"?><!-- a\nb --><a:b c='d\ne' f>x < y</a:b>", &[("<?xml", Word), ("v", Key), ("\"1\"", Str), ("?>", Word), ("<!-- a", Comment), ("b -->", Comment), ("<a:b", Word), ("c", Key), ("'d", Str), ("e'", Str), ("f", Key), (">", Word), ("</a:b", Word), (">", Word)]);
    check("a.md", "# Head\n- a `b` **c** [d](e)\n```rs\n# no\n~~~\n```\n#tag > \n1. x", &[("# Head", Word), ("-", Number), ("`b`", Str), ("**c**", Type), ("[d]", Key), ("(e)", Str), ("```rs", Str), ("# no", Str), ("~~~", Str), ("```", Str), ("1.", Number)]);
    check("a.diff", "--- a\n+x\n-y\n@@ 1\n z", &[("--- a", Word), ("+x", Comment), ("-y", Str), ("@@ 1", Key)]);
}

#[test]
fn garbage_ends_in_every_format() {
    let bits = ["<", "<!--", "-->", "\"", "'", "`", "\\", "#", "[", "]](", "**", "```", "/*", "*/", "=", ": ", "- ", "9.", "а", "🙂", "@\"", "<#", "\n", "\n", " "];
    let mut n = 7usize;
    let mut text = String::new();
    for _ in 0..3000 {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12345) & 0x7FFF_FFFF;
        text.push_str(bits[(n >> 8) % bits.len()]);
    }
    for l in super::LANGS {
        read(&format!("a.{}", l.files.split(' ').next().unwrap()), &text);
    }
}

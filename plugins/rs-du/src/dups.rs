//! `rs-du --dup <path>`: files with the same contents. A list only, nothing is deleted here (WinRust Disk can do that).
use crate::*;
use std::{io::IsTerminal, os::windows::fs::MetadataExt, sync::atomic::{AtomicBool, Ordering::Relaxed}};
use winrust_common::disk::{reader::{self, Skip}, same::{self, Candidate, Found, Progress, Skipped}};

const LEAST: u64 = 1 << 20;
/// Paths of one group in the text; `--json` has them all.
const SHOWN: usize = 20;

/// "1M", "500k", "2GB" or bytes.
pub fn size(s: &str) -> Option<u64> {
    let low = s.trim().to_ascii_lowercase();
    let low = low.strip_suffix('b').unwrap_or(&low);
    let at = low.find(|c: char| !c.is_ascii_digit()).unwrap_or(low.len());
    let shift = match &low[at..] { "" => 0, "k" => 10, "m" => 20, "g" => 30, "t" => 40, _ => return None };
    low[..at].parse::<u64>().ok()?.checked_mul(1 << shift)
}

/// The folder meant by an argument: `D:` is the drive, not whatever folder is current on it.
pub fn folder(arg: &str) -> Option<String> {
    let drive = matches!(arg.as_bytes(), [c, b':'] if c.is_ascii_alphabetic());
    let p = std::path::absolute(if drive { format!("{arg}\\") } else { arg.into() }).ok()?;
    let s = p.to_str()?;
    if s.starts_with(r"\\") { return None; } // shares: other rules for links and cloud files, and the network
    let s = s.trim_end_matches('\\');
    Some(if s.len() == 2 { format!("{s}\\") } else { s.into() })
}

/// Every file below `root` that can be read here, with its size. Links are not followed.
fn walk(root: &str, skipped: &mut Skipped) -> Vec<(u64, String)> {
    let (mut dirs, mut out, left) = (vec![PathBuf::from(format!(r"\\?\{root}"))], vec![], same::left_out(root));
    while let Some(d) = dirs.pop() {
        let Ok(rd) = fs::read_dir(&d) else { skipped.unreadable += 1; continue };
        for e in rd.flatten() {
            let (Ok(m), Ok(t)) = (e.metadata(), e.file_type()) else { skipped.unreadable += 1; continue };
            let path = e.path();
            let Some(name) = path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) else { skipped.unreadable += 1; continue };
            if t.is_symlink() {
                skipped.links += 1;
            } else if m.is_dir() {
                // a cloud folder that was never opened would be listed from the cloud
                let away = matches!(reader::skip(m.file_attributes() & !FILE_ATTRIBUTE_REPARSE_POINT, 0), Some(Skip::Cloud));
                if away { skipped.cloud += 1; }
                else if !left.iter().any(|l| same::inside(name, l)) { dirs.push(path); }
            } else {
                out.push((m.len(), name.to_string()));
            }
        }
    }
    out
}

/// Tells a person at a console how far it is.
fn watched<T>(p: &Progress, f: impl FnOnce() -> T) -> T {
    if !std::io::stderr().is_terminal() { return f(); }
    let end = AtomicBool::new(false);
    std::thread::scope(|s| {
        let t = s.spawn(|| while !end.load(Relaxed) {
            std::thread::park_timeout(std::time::Duration::from_millis(500));
            let (done, all) = (p.done.load(Relaxed), p.all.load(Relaxed));
            if p.reading.load(Relaxed) { eprint!("\r{} / {}          ", human(done), human(all)); } else { eprint!("\r{done} / {all}          "); }
        });
        let r = f();
        end.store(true, Relaxed);
        t.thread().unpark();
        let _ = t.join();
        eprint!("\r{:40}\r", "");
        r
    })
}

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

fn json(root: &str, f: &Found, top: usize) -> String {
    let groups: Vec<String> = f.groups.iter().take(top).map(|g| {
        let paths: Vec<String> = g.copies.iter().map(|c| format!("\"{}\"", json_escape(&c.path))).collect();
        format!("{{\"bytes\":{},\"wasted\":{},\"files\":[{}]}}", g.size, g.wasted(), paths.join(","))
    }).collect();
    let (s, wasted) = (&f.skipped, f.groups.iter().map(|g| g.wasted()).fold(0, u64::saturating_add));
    format!("{{\"path\":\"{}\",\"count\":{},\"wasted\":{wasted},\"groups\":[{}],\"skipped\":{{\"cloud\":{},\"links\":{},\"changed\":{},\"unreadable\":{}}}}}",
        json_escape(root), f.groups.len(), groups.join(","), s.cloud, s.links, s.changed, s.unreadable)
}

/// False when `root` cannot be read.
pub fn list(root: &str, least: Option<u64>, top: usize, as_json: bool) -> bool {
    let least = least.unwrap_or(LEAST);
    if let Err(e) = fs::read_dir(format!(r"\\?\{root}")) { eprintln!("{root}: {e}"); return false; }
    let mut skipped = Skipped::default();
    let files = walk(root, &mut skipped);
    let sizes = same::same_size(files.into_iter(), least).into_iter().map(|(n, v)| (n, v.into_iter().map(|path| Candidate { id: 0, path }).collect())).collect();
    let p = Progress::default();
    let mut f = watched(&p, || same::find(sizes, &p));
    let s = &mut f.skipped;
    (s.cloud, s.links, s.unreadable) = (s.cloud + skipped.cloud, s.links + skipped.links, s.unreadable + skipped.unreadable);
    if as_json { println!("{}", json(root, &f, top)); return true; }
    let wasted = f.groups.iter().map(|g| g.wasted()).fold(0, u64::saturating_add);
    println!("{}", tf!("{root}: групп одинаковых файлов (от {0}): {1}, лишнее занимает {2}", "{root}: groups of identical files ({0} or more): {1}, the extra copies take {2}", pt: "{root}: grupos de arquivos idênticos (a partir de {0}): {1}, as cópias extras ocupam {2}", es: "{root}: grupos de archivos idénticos (desde {0}): {1}, las copias de más ocupan {2}", de: "{root}: Gruppen gleicher Dateien (ab {0}): {1}, die überzähligen Kopien belegen {2}", fr: "{root} : groupes de fichiers identiques (à partir de {0}) : {1}, les copies en trop occupent {2}", tw: "{root}：相同檔案的群組（{0} 以上）：{1}，多餘的複本佔用 {2}", uk: "{root}: груп однакових файлів (від {0}): {1}, зайве займає {2}", human(least), f.groups.len(), human(wasted)));
    for g in f.groups.iter().take(top) {
        println!("\n{:>10}  {} x {}", human(g.wasted()), g.copies.len(), human(g.size));
        for c in g.copies.iter().take(SHOWN) { println!("{:>10}  {}", "", c.path); }
        if g.copies.len() > SHOWN { println!("{:>10}  … +{}", "", g.copies.len() - SHOWN); }
    }
    if f.groups.len() > top { println!("\n… +{} (--top N)", f.groups.len() - top); }
    let s = &f.skipped;
    if *s != Skipped::default() {
        println!("\n{}", tf!("Не сравнивались: в облаке {0}, ссылки {1}, изменились {2}, не прочитать {3}", "Not compared: cloud {0}, links {1}, changed {2}, not readable {3}", pt: "Não comparados: na nuvem {0}, links {1}, alterados {2}, ilegíveis {3}", es: "Sin comparar: en la nube {0}, vínculos {1}, modificados {2}, ilegibles {3}", de: "Nicht verglichen: Cloud {0}, Verknüpfungen {1}, geändert {2}, nicht lesbar {3}", fr: "Non comparés : cloud {0}, liens {1}, modifiés {2}, illisibles {3}", tw: "未比較：雲端 {0}、連結 {1}、已變更 {2}、無法讀取 {3}", uk: "Не порівнювалися: у хмарі {0}, посилання {1}, змінилися {2}, не прочитати {3}", s.cloud, s.links, s.changed, s.unreadable));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_folders_as_people_type_them() {
        for (s, n) in [("1M", Some(1 << 20)), ("500k", Some(500 << 10)), ("2GB", Some(2 << 30)), ("77", Some(77)), ("0", Some(0)), ("", None), ("M", None), ("1.5M", None), ("-1", None), ("1X", None), ("99999999999T", None), ("1й", None)] {
            assert_eq!(size(s), n, "{s}");
        }
        assert_eq!((folder("d:").as_deref(), folder(r"D:\").as_deref(), folder("D:/a/b/").as_deref(), folder(r"D:\a\..\b").as_deref()), (Some(r"d:\"), Some(r"D:\"), Some(r"D:\a\b"), Some(r"D:\b")));
        assert_eq!((folder(r"\\server\share"), folder("")), (None, None));
    }

    #[test]
    fn duplicates_of_a_folder_are_listed_as_json() {
        let d = env::temp_dir().canonicalize().unwrap().join(format!("rs-du-dup-{}", std::process::id()));
        fs::create_dir_all(d.join("sub")).unwrap();
        for n in ["a", r"sub\b", "c"] { fs::write(d.join(n), if n == "c" { "yyy" } else { "xxx" }).unwrap(); }
        let root = folder(d.to_str().unwrap().trim_start_matches(r"\\?\")).unwrap();
        let mut skipped = Skipped::default();
        let mut v = walk(&root, &mut skipped);
        v.sort();
        assert_eq!(v, [(3, format!(r"{root}\a")), (3, format!(r"{root}\c")), (3, format!(r"{root}\sub\b"))]);
        let sizes = same::same_size(v.into_iter(), 1).into_iter().map(|(n, v)| (n, v.into_iter().map(|path| Candidate { id: 0, path }).collect())).collect();
        let j = json(&root, &same::find(sizes, &Progress::default()), 9);
        assert!(j.contains(r#""count":1,"wasted":3,"groups":[{"bytes":3,"wasted":3,"files":["#) && j.contains(r"\\sub\\b") && !j.contains(r"\\c") && j.ends_with(r#""unreadable":0}}"#), "{j}");
        assert!(list(&root, Some(1), 9, true) && !list(&format!(r"{root}\none"), None, 9, true));
        fs::remove_dir_all(&d).unwrap();
    }
}

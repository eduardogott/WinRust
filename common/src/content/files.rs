//! Which files a search reads: the service's list (or, for a named folder it does not serve, a walk), what the filters and
//! exclusions leave of it, and of those the ones that are there, not huge and not only in the cloud.
use super::{LIST, Query};
use crate::search::{self, Exclude, filter::Meta, hidden, parse_excludes, when::from_filetime};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};

// shortcut: bigger files are skipped (logs, dumps); stream them if that ever matters.
const MAX_SIZE: u64 = 16 << 20;
/// Documents that are mostly pictures and packing may be bigger.
const PACKED: &[&str] = &["pdf", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "eml"];
// OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS: reading a cloud placeholder would download it
const IN_CLOUD: u32 = 0x1000 | 0x40000 | 0x400000;
const EXTS: &str = "txt,md,log,csv,tsv,json,xml,yaml,yml,toml,ini,cfg,conf,env,html,htm,xhtml,css,scss,sass,less,js,mjs,cjs,ts,jsx,tsx,vue,svelte,rs,c,h,cpp,hpp,cc,cxx,cs,java,kt,py,go,rb,php,pl,swift,lua,sql,sh,ps1,psm1,bat,cmd,vbs,ahk,reg,rhai,tex,srt,vtt,gradle,properties,org,rst,adoc,asm,vb,pas,r,dart,scala,clj,ex,exs,hs,ml,zig,nim,jl,m,proto,cmake,mk,sln,csproj,vcxproj,xaml,plist,resx,po,rc,iss,nsi,inf,diff,patch,graphql,tf,jsonc,vcf,ics,nfo,ipynb,eml,rtf,odt,ods,odp,epub,pdf,doc,docx,xls,xlsx,ppt,pptx";
// for a walk of our own
const WALK_MAX: usize = 200_000;
const WALK_DEPTH: usize = 64;

/// What is not searched. A folder the user names is searched as asked, but for the version stores; without one, Windows,
/// the programs and the caches stay out. A rule that would hide the named folder itself is dropped.
fn skipped(drive: char, folder: Option<&str>, named: bool) -> Vec<Exclude> {
    let mut text = String::from(".git\nnode_modules\n");
    if !named {
        text += "AppData\n$Recycle.Bin\nSystem Volume Information\n";
        for top in ["Windows", "Windows.old", "Program Files", "Program Files (x86)", "ProgramData"] {
            text += &format!("{drive}:\\{top}\n");
        }
    }
    let inside: Vec<&str> = folder.map_or_else(Vec::new, |f| f.split('\\').skip(1).filter(|c| !c.is_empty()).collect());
    parse_excludes(&text).into_iter().filter(|r| !r.hides(drive, &inside)).collect()
}

fn drive_of(path: &str) -> Option<char> {
    let mut c = path.chars();
    let d = c.next().filter(char::is_ascii_alphabetic)?;
    (c.next() == Some(':')).then_some(d.to_ascii_uppercase())
}

/// The path passes the rules and the filters that go by the name and the folder.
fn wanted(path: &str, rules: &[Exclude], query: &Query) -> bool {
    let comps: Vec<&str> = path.split('\\').skip(1).filter(|c| !c.is_empty()).collect();
    // a share has no drive: nothing anchored to one applies to it
    let placed = drive_of(path).is_none_or(|d| !hidden(rules, path) && query.filters.fits_folder(d, &comps));
    placed && comps.last().is_some_and(|name| query.filters.fits_name(name))
}

fn extensions(query: &Query) -> Vec<String> {
    if !query.exts.is_empty() {
        query.exts.clone()
    } else if let Some(list) = query.filters.wanted_exts() {
        list.into_iter().map(String::from).collect()
    } else {
        EXTS.split(',').map(String::from).collect()
    }
}

/// The service's files under `folder`. None: no service there, or one too old to list.
fn listed(drive: char, folder: &str, exts: &str, rules: &[Exclude]) -> Option<String> {
    let mine: Vec<&Exclude> = rules.iter().filter(|r| r.drive.is_none_or(|d| d == drive)).collect();
    let head = format!("{LIST}{folder}{LIST}{exts}");
    let reply = search::ask(drive, &search::request(&head, &mine))?.ok()?;
    reply.strip_prefix("\u{2}ok").map(|r| r.trim_start_matches('\n').to_string())
}

fn walk(folder: &str, exts: &[String], rules: &[Exclude], alive: &impl Fn() -> bool) -> Option<Vec<String>> {
    let root = format!("{}\\", folder.trim_end_matches('\\'));
    let mut out = vec![];
    let mut stack = vec![(fs::read_dir(&root).ok()?, root, 0)];
    while let Some((entries, dir, depth)) = stack.pop() {
        for e in entries.flatten() {
            if !alive() || out.len() >= WALK_MAX {
                return Some(out);
            }
            let (Ok(kind), name) = (e.file_type(), e.file_name()) else { continue };
            let path = format!("{dir}{}", name.to_string_lossy());
            // a link or junction may lead anywhere, also back up
            if kind.is_symlink() || hidden(rules, &path) {
                continue;
            }
            if kind.is_dir() {
                if depth < WALK_DEPTH {
                    if let Ok(sub) = fs::read_dir(&path) {
                        stack.push((sub, format!("{path}\\"), depth + 1));
                    }
                }
            } else if path.rsplit_once('.').is_some_and(|(_, x)| exts.iter().any(|e| x.eq_ignore_ascii_case(e))) {
                out.push(path);
            }
        }
    }
    Some(out)
}

/// The candidates in the order they are read: what is in the user's profile, then the rest. None: nobody could list them.
pub(super) fn candidates(query: &Query, alive: &(impl Fn() -> bool + Sync)) -> Option<Vec<Vec<String>>> {
    let exts = extensions(query);
    let list = exts.join(",");
    let user = search::excludes();
    let named = query.folder.is_some() || query.filters.names_a_drive();
    let of_drive = |drive: char| -> Vec<Exclude> {
        let mut rules = skipped(drive, query.folder.as_deref(), named);
        rules.extend(user.iter().filter(|r| r.drive.is_none_or(|d| d == drive)).cloned());
        rules
    };
    if let Some(folder) = &query.folder {
        let drive = drive_of(folder);
        let rules = drive.map_or_else(|| skipped('?', None, true), of_drive);
        if drive.is_some_and(|d| rules.iter().any(|r| r.hides_drive(d)) || query.filters.elsewhere(d)) {
            return Some(vec![]);
        }
        // nothing listed may also mean the folder is reached through a junction, which the index files elsewhere: look ourselves
        let files: Vec<String> = match drive.and_then(|d| listed(d, folder, &list, &rules)).filter(|r| !r.trim().is_empty()) {
            Some(reply) => reply.lines().filter(|p| wanted(p, &rules, query)).map(String::from).collect(),
            None => walk(folder, &exts, &rules, alive)?.into_iter().filter(|p| wanted(p, &rules, query)).collect(),
        };
        return Some(vec![files]);
    }
    let drives: Vec<char> = search::drive_letters().into_iter().filter(|&d| !query.filters.elsewhere(d) && !user.iter().any(|r| r.hides_drive(d))).collect();
    let replies: Vec<Option<Vec<String>>> = std::thread::scope(|s| {
        let asked: Vec<_> = drives.iter().map(|&d| {
            let (list, of_drive) = (&list, &of_drive);
            s.spawn(move || {
                let rules = of_drive(d);
                listed(d, &format!("{d}:"), list, &rules).map(|r| r.lines().filter(|p| wanted(p, &rules, query)).map(String::from).collect())
            })
        }).collect();
        asked.into_iter().map(|t| t.join().unwrap_or(None)).collect()
    });
    if !drives.is_empty() && replies.iter().all(Option::is_none) {
        return None;
    }
    let home = std::env::var("USERPROFILE").map(|p| format!("{}\\", p.trim_end_matches('\\').to_lowercase())).unwrap_or_default();
    let (mine, rest): (Vec<String>, Vec<String>) = replies.into_iter().flatten().flatten()
        .partition(|p| !home.is_empty() && p.to_lowercase().starts_with(&home));
    Some(vec![mine, rest])
}

pub(super) struct Candidate {
    pub(super) path: String,
    pub(super) stamp: (u64, u64), // last write, size
}

/// The files worth reading (there, not huge, not only in the cloud, fitting `size:` and `modified:`), newest first.
pub(super) fn stat(paths: &[String], query: &Query, alive: &(impl Fn() -> bool + Sync)) -> Vec<Candidate> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(paths.len())));
    each_thread(|| {
        let mut local = Vec::new();
        while alive() {
            let Some(path) = paths.get(next.fetch_add(1, Relaxed)) else { break };
            let Ok(m) = fs::metadata(path) else { continue };
            let packed = path.rsplit_once('.').is_some_and(|(_, x)| PACKED.iter().any(|e| x.eq_ignore_ascii_case(e)));
            if m.is_dir() || m.len() > MAX_SIZE * if packed { 4 } else { 1 } || m.file_attributes() & IN_CLOUD != 0 {
                continue;
            }
            let meta = Meta { dir: false, size: m.len(), time: from_filetime(m.last_write_time()) };
            if query.filters.fits_meta(&meta) {
                local.push(Candidate { path: path.clone(), stamp: (m.last_write_time(), m.len()) });
            }
        }
        if !local.is_empty() {
            out.lock().unwrap_or_else(|e| e.into_inner()).extend(local);
        }
    });
    let mut out = out.into_inner().unwrap_or_else(|e| e.into_inner());
    out.sort_unstable_by(|a, b| b.stamp.0.cmp(&a.stamp.0).then_with(|| a.path.cmp(&b.path)));
    out
}

pub(super) fn each_thread(f: impl Fn() + Sync) {
    // more threads than cores: they mostly wait for the disk
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() * 2).min(32);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(&f);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(line: &str) -> Query {
        super::super::parse(line).unwrap().unwrap()
    }

    #[test]
    fn system_folders_stay_out_unless_named() {
        let q = query("text:a");
        let whole = skipped('C', None, false);
        for p in [r"C:\Windows\a.txt", r"c:\program files\x\a.txt", r"C:\ProgramData\a.txt", r"C:\Users\u\AppData\a.txt", r"C:\p\node_modules\a.js", r"C:\$Recycle.Bin\s\a.txt"] {
            assert!(!wanted(p, &whole, &q), "{p}");
        }
        for p in [r"C:\Users\u\a.txt", r"C:\src\Windows\a.txt", r"C:\ProgramDataX\a.txt"] {
            assert!(wanted(p, &whole, &q), "{p}");
        }
        let named = skipped('C', Some(r"C:\Windows\Logs"), true);
        assert!(wanted(r"C:\Windows\Logs\a.log", &named, &q) && !wanted(r"C:\Windows\Logs\.git\a", &named, &q));
        let inside = skipped('C', Some(r"C:\p\node_modules\lib"), true);
        assert!(wanted(r"C:\p\node_modules\lib\a.js", &inside, &q), "asked for by name");
    }

    #[test]
    fn filters_and_extensions_pick_the_files() {
        let q = query("text:a folder:src -ext:log");
        assert!(wanted(r"C:\x\src\a.txt", &[], &q) && !wanted(r"C:\x\src\a.log", &[], &q) && !wanted(r"C:\x\a.txt", &[], &q));
        assert_eq!(extensions(&query("text:a *.RS")), ["rs"]);
        assert_eq!(extensions(&query("text:a ext:md,txt")), ["md", "txt"]);
        assert!(extensions(&query("text:a")).len() > 100);
        // the service reads 4 KB of a request: the list must leave room for the exclusions
        assert!(EXTS.len() < 1500);
    }

    #[test]
    fn a_folder_no_service_serves_is_walked() {
        let dir = std::env::temp_dir().join(format!("winrust-walk-{}", std::process::id()));
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("sub")).unwrap();
        for f in ["a.txt", "b.bin", r"sub\c.TXT", r".git\d.txt"] {
            fs::write(dir.join(f), "x").unwrap();
        }
        let root = dir.to_str().unwrap();
        let mut got = walk(root, &["txt".into()], &skipped('C', Some(root), true), &|| true).unwrap();
        got.sort();
        assert_eq!(got, [format!(r"{root}\a.txt"), format!(r"{root}\sub\c.TXT")]);
        assert_eq!(walk(&format!(r"{root}\gone"), &[], &[], &|| true), None);
        fs::remove_dir_all(dir).unwrap();
    }
}

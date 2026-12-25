//! Files grouped by extension: how much space each kind takes and which files of it are the biggest.
use crate::wide;
use std::{cmp::Reverse, collections::{HashMap, HashSet}};
use winrust_common::{mft::{ROOT, Rec}, t, tf};

/// The biggest files kept for one type. The rest is only counted: a list of a million rows helps nobody.
pub(crate) const BIGGEST: usize = 1000;
/// Types whose name Windows is asked for; below that they are tiny leftovers.
const NAMED: usize = 300;

#[derive(Debug, PartialEq, Eq, Default)]
pub(crate) struct Type { pub(crate) ext: String, pub(crate) bytes: u64, pub(crate) count: usize, pub(crate) files: Vec<u32>, pub(crate) label: String }

/// What a file is grouped, and coloured on the map, by.
pub(crate) fn ext_of(name: &str) -> &str { name.rsplit_once('.').map_or("", |e| e.1) }

/// All types, the biggest first. `tot` has the sizes; files without one there (kept in the MFT itself) count with 0 bytes.
pub(crate) fn group(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>) -> Vec<Type> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut all: Vec<(Type, Vec<(Reverse<u64>, u32)>)> = vec![];
    let mut key = String::new(); // reused: most files find their type without a new string
    for (&id, r) in recs {
        if r.dir || id == ROOT { continue; }
        key.clear();
        key.push_str(ext_of(&r.name));
        key.make_ascii_lowercase();
        let n = match at.get(key.as_str()) {
            Some(&n) => n,
            None => {
                at.insert(key.clone(), all.len());
                all.push((Type { ext: key.clone(), ..Default::default() }, vec![]));
                all.len() - 1
            }
        };
        let size = tot.get(&id).copied().unwrap_or(0);
        let (ty, files) = &mut all[n];
        (ty.bytes, ty.count) = (ty.bytes.saturating_add(size), ty.count + 1);
        if size > 0 { files.push((Reverse(size), id)); }
    }
    let mut out: Vec<Type> = all.into_iter().map(|(mut ty, mut files)| {
        if files.len() > BIGGEST {
            files.select_nth_unstable(BIGGEST);
            files.truncate(BIGGEST);
        }
        files.sort_unstable();
        ty.files = files.into_iter().map(|f| f.1).collect();
        ty
    }).collect();
    order(&mut out);
    out
}

fn order(v: &mut [Type]) {
    v.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| b.count.cmp(&a.count)).then_with(|| a.ext.cmp(&b.ext)));
}

/// Takes deleted files out: (id, name, size) of each.
pub(crate) fn forget(types: &mut Vec<Type>, gone: &[(u32, String, u64)]) {
    if gone.is_empty() { return; }
    let ids: HashSet<u32> = gone.iter().map(|g| g.0).collect();
    let mut sums: HashMap<String, (u64, usize)> = HashMap::new();
    for (_, name, size) in gone {
        let s = sums.entry(ext_of(name).to_ascii_lowercase()).or_default();
        *s = (s.0.saturating_add(*size), s.1 + 1);
    }
    types.retain_mut(|ty| {
        let Some(&(bytes, count)) = sums.get(&ty.ext) else { return true };
        (ty.bytes, ty.count) = (ty.bytes.saturating_sub(bytes), ty.count.saturating_sub(count));
        ty.files.retain(|id| !ids.contains(id));
        ty.count > 0
    });
    order(types);
}

/// `.mkv`, or a word for the files that have no extension.
pub(crate) fn shown(ext: &str) -> String {
    if ext.is_empty() { return t!("без расширения", "no extension", ja: "拡張子なし", pt: "sem extensão", zh: "无扩展名", es: "sin extensión", de: "ohne Endung", fr: "sans extension", tr: "uzantısız", tw: "無副檔名", ko: "확장명 없음", uk: "без розширення").into(); }
    format!(".{ext}")
}

/// Windows' own names for the biggest types ("MKV Video File"). For the scan thread: every one is looked up in the registry.
pub(crate) fn name_types(types: &mut [Type]) {
    use windows_sys::Win32::{Storage::FileSystem::FILE_ATTRIBUTE_NORMAL, UI::Shell::{SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW}};
    for (n, ty) in types.iter_mut().enumerate() {
        // real extensions only: the text after the last dot of a name can be anything
        if n < NAMED && !ty.ext.is_empty() && ty.ext.chars().count() <= 16 && ty.ext.chars().all(char::is_alphanumeric) {
            let mut i: SHFILEINFOW = unsafe { std::mem::zeroed() };
            let ok = unsafe { SHGetFileInfoW(wide(&format!("x.{}", ty.ext)).as_ptr(), FILE_ATTRIBUTE_NORMAL, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES) } != 0;
            let name = i.szTypeName; // packed struct: a copy, not a reference
            if ok { ty.label = String::from_utf16_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())]); }
        }
        if ty.label.is_empty() {
            ty.label = if ty.ext.is_empty() { t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", ko: "파일", uk: "Файл").into() }
                else { tf!("Файл {}", "{} file", ja: "{} ファイル", pt: "Arquivo {}", zh: "{} 文件", es: "Archivo {}", de: "{}-Datei", fr: "Fichier {}", tr: "{} dosyası", tw: "{} 檔案", ko: "{} 파일", uk: "Файл {}", ty.ext.to_uppercase()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (HashMap<u32, Rec>, HashMap<u32, u64>) {
        let f = |name: &str, dir, alloc| Rec { parent: ROOT, name: name.into(), dir, alloc, logical: 0 };
        let recs: HashMap<u32, Rec> = [(ROOT, f(".", true, 0)), (10, f("a.MKV", false, 700)), (11, f("b.mkv", false, 900)), (12, f("c.txt", false, 0)), (13, f("d.txt", false, 5)),
            (14, f("readme", false, 40)), (15, f("folder.mkv", true, 0)), (16, f(".profile", false, 1)), (17, f("end.", false, 2))].into_iter().collect();
        let tot = recs.iter().filter(|(_, r)| r.alloc > 0).map(|(&i, r)| (i, r.alloc)).collect();
        (recs, tot)
    }

    #[test]
    fn groups_by_extension_biggest_first() {
        let (recs, tot) = tree();
        let v = group(&recs, &tot);
        let s: Vec<_> = v.iter().map(|t| (t.ext.as_str(), t.bytes, t.count, t.files.clone())).collect();
        assert_eq!(s, [("mkv", 1600, 2, vec![11, 10]), ("", 42, 2, vec![14, 17]), ("txt", 5, 2, vec![13]), ("profile", 1, 1, vec![16])]);
        assert_eq!((shown("mkv").as_str(), shown("").as_str()), (".mkv", "без расширения"));
    }

    #[test]
    fn deleted_files_leave_their_types() {
        let (mut recs, mut tot) = tree();
        let mut v = group(&recs, &tot);
        let gone: Vec<_> = [10, 11, 12, 16].map(|i| (i, recs.remove(&i).unwrap().name, tot.remove(&i).unwrap_or(0))).into();
        forget(&mut v, &gone);
        assert_eq!(v, group(&recs, &tot));
        forget(&mut v, &[]);
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn only_the_biggest_files_are_listed_but_all_are_counted() {
        let n = BIGGEST as u32 + 50;
        let recs: HashMap<u32, Rec> = (0..n).map(|i| (100 + i, Rec { parent: ROOT, name: format!("{i}.log"), dir: false, alloc: u64::from(i) + 1, logical: 0 })).collect();
        let tot = recs.iter().map(|(&i, r)| (i, r.alloc)).collect();
        let v = group(&recs, &tot);
        assert_eq!((v.len(), v[0].count, v[0].files.len()), (1, n as usize, BIGGEST));
        assert_eq!((v[0].files[0], v[0].files[BIGGEST - 1]), (100 + n - 1, 100 + 50));
        assert_eq!(v[0].bytes, (1..=u64::from(n)).sum::<u64>());
    }

    #[test]
    fn every_type_gets_a_name() {
        let mut v = ["txt", "", "weird ext", "zzqq"].map(|e| Type { ext: e.into(), ..Default::default() });
        name_types(&mut v);
        assert!(v.iter().all(|t| !t.label.is_empty()), "{v:?}");
        assert_eq!((v[1].label.as_str(), v[2].label.as_str()), ("Файл", "Файл WEIRD EXT"));
    }

    /// By hand: a drive of 1.5M files.
    #[test]
    #[ignore]
    fn bench_group() {
        let recs: HashMap<u32, Rec> = (100..1_500_100u32).map(|i| (i, Rec { parent: ROOT, name: format!("file number {i}.e{}", i % 7919), dir: false, alloc: u64::from(i.wrapping_mul(2_654_435_761)), logical: 0 })).collect();
        let tot = recs.iter().map(|(&i, r)| (i, r.alloc)).collect();
        let t = std::time::Instant::now();
        println!("{} types in {:?}", group(&recs, &tot).len(), t.elapsed());
    }
}

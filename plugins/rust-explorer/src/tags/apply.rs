//! Changes of tags: on the files that were selected, of one tag everywhere, and after a rename, a move or a copy.

use super::{index::{Entry, Index, renamed}, names, store, stream};
use crate::*;

pub(crate) struct Change { pub(crate) add: Vec<String>, pub(crate) remove: Vec<String> }

impl Change {
    /// `tags` after it; None: the file would have too many.
    fn on(&self, tags: &[String]) -> Option<Vec<String>> {
        let mut out: Vec<String> = tags.iter().filter(|t| !names::has(&self.remove, t)).cloned().collect();
        self.add.iter().all(|t| names::add(&mut out, t)).then_some(out)
    }
}

fn unsupported() -> String { t!("на этот объект нельзя поставить метку", "this item can't have tags", ja: "この項目にはタグを付けられません", pt: "este item não pode ter etiquetas", zh: "此项目无法添加标签", es: "este elemento no puede tener etiquetas", de: "dieses Element kann keine Tags haben", fr: "cet élément ne peut pas avoir d'étiquettes", tr: "bu öğeye etiket eklenemez", tw: "此項目無法加上標籤", uk: "на цей об'єкт не можна поставити мітку").into() }
fn too_many() -> String { tf!("не больше {} меток на файл", "no more than {} tags per file", ja: "タグは 1 ファイルにつき {} 個までです", pt: "no máximo {} etiquetas por arquivo", zh: "每个文件最多 {} 个标签", es: "no más de {} etiquetas por archivo", de: "höchstens {} Tags je Datei", fr: "pas plus de {} étiquettes par fichier", tr: "dosya başına en fazla {} etiket", tw: "每個檔案最多 {} 個標籤", uk: "не більше {} міток на файл", names::MAX_TAGS) }
fn list_full() -> String { t!("список меток заполнен", "the list of tags is full", ja: "タグの一覧がいっぱいです", pt: "a lista de etiquetas está cheia", zh: "标签列表已满", es: "la lista de etiquetas está llena", de: "die Liste der Tags ist voll", fr: "la liste des étiquettes est pleine", tr: "etiket listesi dolu", tw: "標籤清單已滿", uk: "список міток заповнено").into() }

/// Puts the change on one file: its new entry, or why not.
fn one(index: &Index, p: &Path, change: &Change) -> Result<Entry, String> {
    let path = p.to_str().filter(|_| p.is_absolute() && p.parent().is_some()).ok_or_else(unsupported)?;
    exact::symlink_metadata(p).map_err(|e| e.to_string())?;
    let known = index.get(path);
    // the file itself knows best, unless it could not be told the last change
    let own = if known.is_some_and(|e| e.only_here) { None } else { stream::read(p).ok().filter(|t| !t.is_empty()) };
    let tags = change.on(&own.or_else(|| known.map(|e| e.tags.clone())).unwrap_or_default()).ok_or_else(too_many)?;
    let had_stream = stream::read(p).map_or(true, |t| !t.is_empty());
    let written = stream::write(p, &tags).is_ok();
    // the list alone holds them when the file cannot; "no tags" has to be remembered only against a stream that is still there
    let only_here = !written && (!tags.is_empty() || had_stream && stream::volume_can(p));
    Ok(Entry { path: path.to_string(), id: if finding::remote(p) { None } else { stream::id_of(p) }, gone: None, only_here, tags })
}

/// Changes the tags of `paths`. `step`: before each one; false stops. Returns what could not be done.
pub(crate) fn set(paths: &[PathBuf], change: &Change, mut step: impl FnMut(&Path, u64) -> bool) -> Result<Vec<String>, String> {
    let index = store::fresh();
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for (n, p) in paths.iter().enumerate() {
        if !step(p, n as u64) { break; }
        match one(&index, p, change) {
            Ok(e) => done.push(e),
            Err(why) => failed.push(format!("{}: {why}", p.display())),
        }
    }
    store::update(|i| {
        for e in done { let path = e.path.clone(); if !i.put(e) { failed.push(format!("{path}: {}", list_full())); } }
        true
    }).map_err(|e| e.to_string())?;
    store::tell();
    Ok(failed)
}

/// Gives the tag `from` the name `to` on every file, or takes it away (None). A file that cannot be written now, or whose drive is
/// not there, is told when it is seen again (`only_here`).
pub(crate) fn rename(from: &str, to: Option<&str>, mut step: impl FnMut(&Path, u64) -> bool) -> Result<(), String> {
    let index = store::fresh();
    let having: Vec<&Entry> = index.iter().filter(|e| names::has(&e.tags, from)).collect();
    let mut done = Vec::new();
    for (n, e) in having.iter().enumerate() {
        let p = Path::new(&e.path);
        if !step(p, n as u64) { break; }
        let tags = renamed(&e.tags, from, to);
        let written = e.gone.is_none() && stream::write(p, &tags).is_ok();
        done.push(((*e).clone(), Entry { only_here: !written, tags, ..(*e).clone() }));
    }
    store::update(|i| {
        for (old, mut new) in done {
            let Some(now) = i.get(&old.path) else { continue }; // moved or untagged by another window meanwhile
            if *now != old { new = Entry { tags: renamed(&now.tags, from, to), only_here: true, ..now.clone() }; }
            i.put(new);
        }
        true
    }).map_err(|e| e.to_string())?;
    store::tell();
    Ok(())
}

pub(super) fn moved(pairs: &[(PathBuf, PathBuf)]) {
    let pairs: Vec<(&str, &str)> = pairs.iter().filter_map(|(a, b)| Some((a.to_str()?, b.to_str()?))).collect();
    if store::now().len() == 0 { return; } // nothing is tagged, or the list is not read yet: then the check after the start finds them
    let mut any = false;
    let done = store::update(|i| { any = i.moved(&pairs); any });
    if any && done.is_ok() { store::tell(); }
}

/// Windows copies the stream of a file; that of a folder, and tags only the list knows, are for us.
pub(super) fn copied(pairs: &[(PathBuf, PathBuf)]) {
    let index = store::now();
    let copies = pairs.iter().filter_map(|(a, b)| Some(index.copies(a.to_str()?, b.to_str()?))).flatten();
    let new: Vec<Entry> = copies.filter_map(|(path, tags)| {
        let p = Path::new(&path);
        exact::symlink_metadata(p).ok()?;
        let only_here = stream::write(p, &tags).is_err();
        let id = if finding::remote(p) { None } else { stream::id_of(p) };
        Some(Entry { id, gone: None, only_here, tags, path })
    }).collect();
    if new.is_empty() { return; }
    if store::update(|i| { for e in new { i.put(e); } true }).is_ok() { store::tell(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(t: &[&str]) -> Vec<String> { t.iter().map(|t| t.to_string()).collect() }

    #[test]
    fn a_change_leaves_the_other_tags_alone() {
        let c = Change { add: v(&["new", "A"]), remove: v(&["old"]) };
        assert_eq!(c.on(&v(&["a", "OLD", "b"])), Some(v(&["a", "b", "new"])));
        let full: Vec<String> = (0..names::MAX_TAGS).map(|n| n.to_string()).collect();
        assert_eq!(c.on(&full), None);
        assert_eq!(Change { add: v(&["new"]), remove: v(&["3"]) }.on(&full).unwrap().len(), names::MAX_TAGS);
    }

    #[test]
    fn a_file_without_streams_or_not_there_gets_an_entry_or_a_reason() {
        let d = env::temp_dir().join(format!("rx-tagset-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("a.txt");
        fs::write(&p, "x").unwrap();
        let add = Change { add: v(&["one"]), remove: vec![] };
        let e = one(&Index::default(), &p, &add).unwrap();
        assert_eq!((e.path.as_str(), e.gone, &e.tags), (p.to_str().unwrap(), None, &v(&["one"])));
        let mut i = Index::default();
        i.put(e);
        let e = one(&i, &p, &Change { add: v(&["two"]), remove: vec![] }).unwrap();
        assert_eq!(e.tags, ["one", "two"]);
        i.put(e);
        assert!(one(&i, &p, &Change { add: vec![], remove: v(&["one", "two"]) }).unwrap().tags.is_empty());
        assert!(one(&i, &d.join("no such file"), &add).is_err());
        assert!(one(&i, Path::new(r"C:\"), &add).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "x");
        fs::remove_dir_all(d).unwrap();
    }
}

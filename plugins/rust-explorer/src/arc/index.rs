//! What is inside an archive: read once, asked per folder.
use crate::zipx;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub(super) const ENTRIES_MAX: usize = 1_000_000;
const NAMES_MAX: usize = 200 << 20; // bytes of all names together

pub(super) struct Entry {
    pub(super) name: String, // parts joined by '/', nothing odd left in it
    pub(super) dir: bool,
    pub(super) size: u64,
    pub(super) time: u64, // FILETIME ticks, 0 = none
    pub(super) at: u64,   // which entry of the archive has the data
    pub(super) plain: bool, // false: stored in a way we cannot unpack
}

#[derive(Default)]
pub(super) struct Index {
    entries: Vec<Entry>,    // by name
    left_out: Vec<String>,  // links and devices
    refused: Option<String>, // why the archive cannot be unpacked whole: a name that leads out of the folder
}

/// One row of an archive's folder.
pub(crate) struct Item { pub(crate) name: String, pub(crate) dir: bool, pub(crate) size: u64, pub(crate) time: u64 }

/// Collects the entries in the archive's order.
#[derive(Default)]
pub(super) struct Builder { ix: Index, links: Vec<(String, String)>, names: usize, count: usize }

impl Builder {
    /// Room for one more entry. The caps are on what a hostile archive makes us keep.
    fn count(&mut self, bytes: usize) -> Result<(), String> {
        (self.names, self.count) = (self.names + bytes, self.count + 1);
        if self.count > ENTRIES_MAX || self.names > NAMES_MAX { return Err(winrust_common::t!("В архиве слишком много файлов", "there are too many files in the archive", ja: "アーカイブ内のファイルが多すぎます", pt: "há arquivos demais no arquivo compactado", zh: "压缩文件中的文件过多", es: "hay demasiados archivos en el archivo comprimido", de: "das Archiv enthält zu viele Dateien", fr: "l’archive contient trop de fichiers", tr: "arşivde çok fazla dosya var", tw: "壓縮檔中的檔案過多", uk: "в архіві забагато файлів").into()); }
        Ok(())
    }

    /// The name as we keep it; None for the root itself and for one that is refused.
    fn clean(&mut self, raw: &str) -> Option<String> {
        match zipx::safe_path(Path::new(""), raw) {
            Ok(Some(_)) => Some(raw.split(['/', '\\']).filter(|p| !matches!(*p, "" | ".")).collect::<Vec<_>>().join("/")),
            Ok(None) => None,
            Err(e) => { self.ix.refused.get_or_insert(e); None }
        }
    }

    pub(super) fn add(&mut self, raw: &str, dir: bool, (size, time): (u64, u64), at: u64, plain: bool) -> Result<(), String> {
        self.count(raw.len())?;
        if let Some(name) = self.clean(raw) { self.ix.entries.push(Entry { name, dir, size, time, at, plain }); }
        Ok(())
    }

    /// A hard link: another name of the file `target`.
    pub(super) fn link(&mut self, raw: &str, target: &str) -> Result<(), String> {
        self.count(raw.len() + target.len())?;
        if let (Some(name), Some(target)) = (self.clean(raw), self.clean(target)) { self.links.push((name, target)); }
        Ok(())
    }

    /// Something no file is made of.
    pub(super) fn leave_out(&mut self, raw: &str) -> Result<(), String> {
        self.count(raw.len())?;
        if let Some(name) = self.clean(raw) { self.ix.left_out.push(name); }
        Ok(())
    }

    pub(super) fn finish(self) -> Index {
        let Builder { mut ix, links, .. } = self;
        // a name that comes again replaces what it was before, as when the archive was added to
        ix.entries.sort_by(|a, b| a.name.cmp(&b.name).then(b.at.cmp(&a.at)));
        ix.entries.dedup_by(|b, a| a.name == b.name);
        let mut known: HashMap<String, usize> = HashMap::new();
        let mut made: Vec<Entry> = Vec::new();
        for (name, target) in links { // in the archive's order: a link can only name what came before it
            let of = ix.entries.binary_search_by(|e| e.name.as_str().cmp(&target)).ok().map(|i| &ix.entries[i]).or_else(|| known.get(&target).map(|&i| &made[i]));
            let taken = ix.entries.binary_search_by(|e| e.name.as_str().cmp(&name)).is_ok() || known.contains_key(&name);
            match of {
                _ if taken => {}
                Some(e) if !e.dir => {
                    let e = Entry { name: name.clone(), dir: false, size: e.size, time: e.time, at: e.at, plain: e.plain };
                    known.insert(name, made.len());
                    made.push(e);
                }
                _ => ix.left_out.push(name),
            }
        }
        if !made.is_empty() {
            ix.entries.append(&mut made);
            ix.entries.sort_by(|a, b| a.name.cmp(&b.name));
        }
        ix
    }
}

/// Where one file goes.
pub(super) struct Dest { pub(super) path: PathBuf, pub(super) name: String, pub(super) time: u64, pub(super) size: u64 }

/// What to unpack.
pub(super) struct Plan {
    pub(super) dirs: Vec<(PathBuf, u64)>,
    pub(super) files: HashMap<u64, Vec<Dest>>, // by the entry that has the data: hard links share one
    pub(super) total: u64,
    pub(super) left_out: usize,
}

impl Index {
    pub(super) fn len(&self) -> usize { self.entries.len() + self.left_out.len() }

    /// What is directly inside `inner` ("" = the top). Folders that exist only as a part of a file's path are listed too, and
    /// a folder has the size of what is in it.
    pub(super) fn list(&self, inner: &str) -> Vec<Item> {
        let prefix = if inner.is_empty() { String::new() } else { format!("{}/", inner.trim_matches('/')) };
        let from = self.entries.partition_point(|e| e.name.as_str() < prefix.as_str());
        let mut rows = BTreeMap::<&str, (bool, u64, u64)>::new();
        for e in &self.entries[from..] {
            let Some(rest) = e.name.strip_prefix(&prefix) else { break };
            match rest.split_once('/') {
                Some((first, _)) => {
                    let row = rows.entry(first).or_default();
                    (row.0, row.1) = (true, row.1.saturating_add(e.size));
                }
                None => {
                    let row = rows.entry(rest).or_default();
                    *row = (row.0 || e.dir, row.1.saturating_add(e.size), e.time);
                }
            }
        }
        rows.into_iter().map(|(name, (dir, size, time))| Item { name: name.into(), dir, size, time }).collect()
    }

    /// Everything, or the chosen `names` (files or folders) with the path above them cut off, to go under `out`.
    pub(super) fn plan(&self, out: &Path, names: Option<&[String]>) -> Result<Plan, String> {
        if let (None, Some(why)) = (names, &self.refused) { return Err(why.clone()); }
        let chosen = names.map(zipx::picker);
        let pick = |name: &str| match &chosen { Some(pick) => pick(name), None => Some(name.to_string()) };
        let mut plan = Plan { dirs: vec![], files: HashMap::new(), total: 0, left_out: self.left_out.iter().filter(|n| pick(n).is_some()).count() };
        for e in &self.entries {
            let Some(rel) = pick(&e.name) else { continue };
            let Some(path) = zipx::safe_path(out, &rel)? else { continue };
            if e.dir { plan.dirs.push((path, e.time)); continue; }
            if !e.plain { return Err(format!("{}: {}", e.name, winrust_common::t!("Разреженные файлы не поддерживаются", "sparse files are not supported", ja: "スパースファイルはサポートされていません", pt: "arquivos esparsos não são aceitos", zh: "不支持稀疏文件", es: "los archivos dispersos no se admiten", de: "Sparse-Dateien werden nicht unterstützt", fr: "les fichiers creux ne sont pas pris en charge", tr: "seyrek dosyalar desteklenmiyor", tw: "不支援疏鬆檔案", uk: "розріджені файли не підтримуються"))); }
            plan.total = plan.total.saturating_add(e.size);
            plan.files.entry(e.at).or_default().push(Dest { path, name: e.name.clone(), time: e.time, size: e.size });
        }
        Ok(plan)
    }
}

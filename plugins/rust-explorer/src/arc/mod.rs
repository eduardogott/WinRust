//! Archives that open like folders, read only: one front for ZIP (`zipx`), 7z and .tar with its compressions. The list of a ZIP
//! is at its end and read each time; the others are read through once and their list is kept while the file stays the same.
use crate::*;
use std::{cell::Cell, sync::{Arc, Mutex}, time::SystemTime};

mod index;
mod sevenz;
mod streams;
mod tar;
#[cfg(test)]
mod tests;
mod unpack;
pub(crate) use index::Item;
pub(crate) use sevenz::password;
use index::Index;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind { Zip, SevenZip, Tar(Pack) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pack { None, Gz, Bz2, Xz, Zst }

const ENDINGS: [(&str, Kind); 13] = [
    (".zip", Kind::Zip), (".7z", Kind::SevenZip), (".tar", Kind::Tar(Pack::None)),
    (".tar.gz", Kind::Tar(Pack::Gz)), (".tgz", Kind::Tar(Pack::Gz)),
    (".tar.bz2", Kind::Tar(Pack::Bz2)), (".tbz2", Kind::Tar(Pack::Bz2)), (".tbz", Kind::Tar(Pack::Bz2)),
    (".tar.xz", Kind::Tar(Pack::Xz)), (".txz", Kind::Tar(Pack::Xz)),
    (".tar.zst", Kind::Tar(Pack::Zst)), (".tzst", Kind::Tar(Pack::Zst)), (".tar.zstd", Kind::Tar(Pack::Zst)),
];

fn ending(name: &str) -> Option<(usize, Kind)> {
    ENDINGS.iter().find_map(|&(e, k)| {
        let stem = name.len().checked_sub(e.len()).filter(|&n| n > 0)?;
        name.get(stem..).filter(|t| t.eq_ignore_ascii_case(e)).map(|_| (stem, k))
    })
}

/// By the name alone.
pub(crate) fn kind(p: &Path) -> Option<Kind> { ending(&p.file_name()?.to_string_lossy()).map(|e| e.1) }

/// The name of the folder an archive is unpacked into: "photos" for photos.tar.gz.
pub(crate) fn stem(p: &Path) -> String {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    let n = ending(&name).map_or(name.len(), |e| e.0);
    name[..n].to_string()
}

/// `C:\a\b.zip\x\y` -> (`C:\a\b.zip`, "x/y"): a path that goes into an archive FILE (so it is no real folder path). The
/// archive itself gives ("", ...).
pub(crate) fn split(p: &Path) -> Option<(PathBuf, String)> {
    let anc: Vec<&Path> = p.ancestors().collect();
    let a = anc.iter().rev().find(|a| kind(a).is_some() && a.is_file())?;
    let inner = p.strip_prefix(a).ok()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
    Some((a.to_path_buf(), inner))
}

fn damaged_text() -> &'static str { t!("Архив повреждён", "the archive is damaged", ja: "アーカイブが破損しています", pt: "o arquivo compactado está danificado", zh: "压缩文件已损坏", es: "el archivo comprimido está dañado", de: "das Archiv ist beschädigt", fr: "l’archive est endommagée", tr: "arşiv bozuk", tw: "壓縮檔已損毀", uk: "архів пошкоджено") }

// ---------- the lists that were read ----------

type Stamp = (Option<SystemTime>, u64);
struct Known { archive: PathBuf, stamp: Stamp, index: Arc<Index> }

static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new()); // the last one used is at the end
const KNOWN_MAX: usize = 6;

fn known() -> std::sync::MutexGuard<'static, Vec<Known>> { KNOWN.lock().unwrap_or_else(|e| e.into_inner()) }

fn stamp(archive: &Path) -> Result<Stamp, String> {
    fs::metadata(archive).map(|m| (m.modified().ok(), m.len())).map_err(|e| e.to_string())
}

fn remembered(archive: &Path) -> Option<Arc<Index>> {
    let stamp = stamp(archive).ok()?;
    let mut all = known();
    let k = all.iter().position(|k| k.archive == archive && k.stamp == stamp)?;
    let k = all.remove(k);
    let index = k.index.clone();
    all.push(k);
    Some(index)
}

static GAVE_UP: Mutex<Option<PathBuf>> = Mutex::new(None); // the user was asked for this one's password and gave none

/// The list of `archive` (no ZIP), read now if it is not known yet. `go`: false = stop.
fn index_of(archive: &Path, kind: Kind, go: &dyn Fn(u64) -> bool) -> Result<Arc<Index>, String> {
    if let Some(ix) = remembered(archive) { return Ok(ix); }
    let stamp = stamp(archive)?;
    let read = unpack::index(archive, kind, go);
    *GAVE_UP.lock().unwrap_or_else(|e| e.into_inner()) = read.as_ref().is_err_and(|e| e.is_empty()).then(|| archive.to_path_buf());
    let index = Arc::new(read?);
    let mut all = known();
    all.retain(|k| k.archive != archive);
    all.push(Known { archive: archive.to_path_buf(), stamp, index: index.clone() });
    while all.len() > KNOWN_MAX || (all.len() > 1 && all.iter().map(|k| k.index.len()).sum::<usize>() > index::ENTRIES_MAX) { all.remove(0); }
    Ok(index)
}

thread_local! { static LIVE: Cell<Option<(&'static wm::Epoch, u32)>> = const { Cell::new(None) }; }

/// Runs `f`, a worker's reading of a folder. A long list in it is dropped as soon as nobody waits for it any more.
pub(crate) fn while_live<T>(epoch: &'static wm::Epoch, era: u32, f: impl FnOnce() -> T) -> T {
    LIVE.set(Some((epoch, era)));
    let r = f();
    LIVE.set(None);
    r
}

/// The rows of the folder `inner` of `archive`.
pub(crate) fn list_dir(archive: &Path, inner: &str) -> Result<Vec<Item>, String> {
    match kind(archive) {
        Some(Kind::Zip) => Ok(zipx::list_dir(archive, inner)?.into_iter().map(|i| Item { name: i.name, dir: i.dir, size: i.size, time: zipx::dos_to_filetime(i.time) }).collect()),
        Some(kind) => Ok(index_of(archive, kind, &|_| LIVE.get().is_none_or(|(e, era)| e.is_live(era)))?.list(inner)),
        None => Err(damaged_text().into()),
    }
}

/// `dir` is in an archive whose list has to be read through first, which can take long.
pub(crate) fn slow(dir: &Path) -> Option<PathBuf> {
    split(dir).map(|s| s.0).filter(|a| kind(a) != Some(Kind::Zip) && remembered(a).is_none())
}

/// Reads that list before the window asks for its rows on its own thread. False = it is not to be had.
pub(crate) fn make_ready(dir: &Path) -> bool {
    let Some(a) = slow(dir) else { return true };
    let Some(kind) = kind(&a) else { return true };
    jobs::wait_for(reading_label(&a), |p| index_of(&a, kind, &|_| p.wait()).map(drop)).is_ok()
}

pub(crate) fn reading_label(archive: &Path) -> String {
    tf!("Чтение архива «{}»…", "Reading {}…", ja: "{} を読み込み中…", pt: "Lendo {}…", zh: "正在读取 {}…", es: "Leyendo {}…", de: "{} wird gelesen…", fr: "Lecture de {}…", tr: "{} okunuyor…", tw: "正在讀取 {}…", uk: "Читання архіву «{}»…", archive.file_name().unwrap_or_default().to_string_lossy())
}

/// The user wanted into an archive that we cannot read (a 7z with a rare compression): the program Windows has for it may.
pub(crate) fn hand_on(h: HWND, dir: &Path) {
    if let Some((a, inner)) = split(dir) {
        let gave_up = GAVE_UP.lock().unwrap_or_else(|e| e.into_inner()).take().is_some_and(|g| g == a);
        if inner.is_empty() && kind(&a) != Some(Kind::Zip) && !gave_up { actions::shell_open(h, a); }
    }
}

// ---------- unpacking ----------

/// Unpacks `archive` into `out` (created): the chosen `names`, each without the path above it, or everything. `total` gets the
/// unpacked size once, `step` every chunk (false cancels). Gives how many links and devices were left out.
pub(crate) fn extract(archive: &Path, out: &Path, names: Option<&[String]>, total: impl FnOnce(u64), step: impl Fn(u64) -> bool) -> Result<usize, String> {
    let kind = match kind(archive) {
        Some(Kind::Zip) => return match names { None => zipx::extract(archive, out, total, step), Some(n) => zipx::extract_some_with(archive, n, out, total, step) }.map(|_| 0),
        Some(k) => k,
        None => return Err(damaged_text().into()),
    };
    let index = index_of(archive, kind, &step)?;
    let mut plan = index.plan(out, names)?;
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    room(out, plan.total)?;
    total(plan.total);
    for (d, _) in &plan.dirs { fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?; }
    unpack::extract(archive, kind, &mut plan, &step)?;
    for (d, t) in plan.dirs.iter().rev() { // last and deepest first: writing into a folder changes its time
        if let Some(t) = unpack::moment(*t) { zipx::set_mtime(d, t); }
    }
    Ok(plan.left_out)
}

/// An archive that announces more than the disk has is refused before anything is written.
pub(crate) fn room(dir: &Path, need: u64) -> Result<(), String> {
    let Some((free, _)) = ui::capacity(&format!("{}\\", dir.display())).filter(|c| c.0 < need) else { return Ok(()) };
    Err(tf!("Недостаточно места на диске: нужно {}, свободно {}", "Not enough space on the disk: {} needed, {} free", ja: "ディスクの空き容量が不足しています：必要 {}、空き {}", pt: "Espaço insuficiente no disco: são necessários {}, livres {}", zh: "磁盘空间不足：需要 {}，可用 {}", es: "No hay espacio suficiente en el disco: se necesitan {}, libres {}", de: "Nicht genug Platz auf dem Datenträger: {} benötigt, {} frei", fr: "Espace disque insuffisant : {} nécessaires, {} libres", tr: "Diskte yeterli yer yok: gereken {}, boş {}", tw: "磁碟空間不足：需要 {}，可用 {}", uk: "Недостатньо місця на диску: потрібно {}, вільно {}", size_text(need), size_text(free)))
}

pub(crate) fn left_out_text(n: usize) -> String {
    tf!("Ссылки и устройства не извлечены: {}. Остальное извлечено.", "Links and devices that were not extracted: {}. Everything else was.", ja: "リンクとデバイス {} 個は展開されませんでした。それ以外は展開されました。", pt: "Links e dispositivos não extraídos: {}. O restante foi extraído.", zh: "未解压的链接和设备：{} 个。其余内容均已解压。", es: "Enlaces y dispositivos no extraídos: {}. Todo lo demás se extrajo.", de: "Nicht entpackte Links und Geräte: {}. Alles andere wurde entpackt.", fr: "Liens et périphériques non extraits : {}. Tout le reste a été extrait.", tr: "Çıkarılmayan bağlantı ve aygıt sayısı: {}. Geri kalan her şey çıkarıldı.", tw: "未解壓縮的連結和裝置：{} 個。其餘內容均已解壓縮。", uk: "Посилання та пристрої не розпаковано: {}. Решту розпаковано.", n)
}

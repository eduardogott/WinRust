//! The "growth" view: which folders grew or shrank since an earlier scan of the drive. Every scan leaves the sizes of its big
//! folders behind (`disk::shots`, at most once a day); the one of about a week ago is compared, or the one the user picks.
pub(crate) mod draw;
#[cfg(test)]
mod tests;

use crate::{layout::{APP, App, Tree}, toolbar::{Cmd, Item}, ui::WM_GREW, wide};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
use winrust_common::{disk::{folders::Folders, growth::{self, Change, Now}, shots::{self, Saved}}, mft::ROOT, t};

#[derive(Default)]
pub(crate) struct State {
    volume: u32,
    /// When the drive was scanned, and the earlier scans it can be compared with, the newest first.
    now: u64,
    times: Vec<u64>,
    saved: Saved,
    base: Option<Folders>,
    pub(crate) rows: Vec<Change>,
    /// The tree changed since `rows`.
    pub(crate) stale: bool,
    /// The user has just deleted the kept sizes.
    cleared: bool,
    said: String,
}

pub(crate) enum Msg { Loaded { time: u64, sizes: Option<Folders> }, Cleared(Result<(), String>) }

impl Now for Tree {
    fn size(&self, id: u32) -> u64 { Tree::size(self, id) }
    fn folders(&self, id: u32) -> Vec<(u32, &str)> {
        self.kids.get(&id).into_iter().flatten().filter_map(|k| self.recs.get(k).filter(|r| r.dir).map(|r| (*k, r.name.as_str()))).collect()
    }
}

impl State {
    /// On the scan's thread: finds the sizes to compare with, and keeps the ones of this scan.
    pub(crate) fn of(drive: char, t: &Tree) -> State {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut s = State { now, saved: Saved::Failed, stale: true, ..Default::default() };
        let Some(volume) = shots::volume(drive) else { return s };
        s.volume = volume;
        let Some(times) = shots::times(volume, now) else { return State { saved: Saved::Off, ..s } };
        s.times = times;
        s.base = shots::best(volume, &mut s.times, now);
        s.saved = shots::save(volume, &Folders::of(&t.recs, &t.tot, now));
        s.renew(t);
        s
    }

    /// Compares again after the tree changed.
    pub(crate) fn renew(&mut self, t: &Tree) {
        if !std::mem::take(&mut self.stale) { return; }
        self.rows = self.base.as_ref().map_or_else(Vec::new, |b| growth::compare(b, t, ROOT));
    }
}

fn post(hwnd: isize, scan: usize, m: Msg) {
    let m = Box::into_raw(Box::new(m));
    if unsafe { PostMessageW(hwnd as HWND, WM_GREW, scan, m as isize) } == 0 { drop(unsafe { Box::from_raw(m) }); }
}

/// WM_GREW: a thread is done.
pub(crate) fn done(scan: usize, m: Msg) {
    APP.with_borrow_mut(|a| {
        let g = &mut a.grew;
        match m {
            Msg::Loaded { .. } if scan != a.scan => return,
            Msg::Loaded { time, sizes: None } => {
                g.times.retain(|t| *t != time);
                g.said = t!("Эти размеры не удалось прочитать", "These sizes could not be read", pt: "Não foi possível ler esses tamanhos", es: "No se pudieron leer esos tamaños", de: "Diese Größen konnten nicht gelesen werden", fr: "Impossible de lire ces tailles", tw: "無法讀取這些大小", uk: "Ці розміри не вдалося прочитати").into();
            }
            Msg::Loaded { sizes, .. } => {
                (g.base, g.stale, g.said) = (sizes, true, String::new());
                if let Some(t) = &a.tree { g.renew(t); }
            }
            Msg::Cleared(Ok(())) => {
                *g = State { volume: g.volume, now: g.now, cleared: true, ..Default::default() };
            }
            Msg::Cleared(Err(e)) => g.said = format!("{} ({e})", t!("Не всё удалось удалить", "Not everything could be deleted", pt: "Nem tudo pôde ser excluído", es: "No se pudo eliminar todo", de: "Nicht alles konnte gelöscht werden", fr: "Tout n’a pas pu être supprimé", tw: "部分項目無法刪除", uk: "Не все вдалося видалити").to_string()).replace('\n', "; "),
        }
        if a.view == crate::layout::View::Grew { (a.row, a.top) = (0, 0); }
    });
}

fn other_text() -> &'static str { t!("Сравнить с другим днём…", "Compare with another day…", pt: "Comparar com outro dia…", es: "Comparar con otro día…", de: "Mit einem anderen Tag vergleichen…", fr: "Comparer avec un autre jour…", tw: "與其他日期比較…", uk: "Порівняти з іншим днем…") }
fn forget_text() -> &'static str { t!("Удалить сохранённые размеры…", "Delete the kept sizes…", pt: "Excluir os tamanhos guardados…", es: "Eliminar los tamaños guardados…", de: "Gespeicherte Größen löschen…", fr: "Supprimer les tailles conservées…", tw: "刪除已保存的大小…", uk: "Видалити збережені розміри…") }

/// Something is on the disk that could be deleted.
fn kept(g: &State) -> bool { !g.cleared && (!g.times.is_empty() || matches!(g.saved, Saved::Yes | Saved::Already | Saved::Off)) }

pub(crate) fn buttons(a: &App) -> Vec<(Cmd, String)> {
    let Some(b) = a.grew.base.as_ref().filter(|_| a.tree.is_some()) else { return vec![] };
    vec![(Cmd::BaseMenu, format!("{} \u{25BC}", draw::since(b.time, a.grew.now)))]
}

pub(crate) fn menu(a: &App) -> Vec<Item> {
    let mut v = vec![];
    if a.tree.is_none() { return v; }
    if a.grew.times.len() > 1 { v.push(Item::new(Cmd::BaseMenu, other_text())); }
    if kept(&a.grew) { v.push(Item::new(Cmd::Forget, forget_text())); }
    v
}

/// The scans to choose from, and the way to delete them all.
pub(crate) fn bases(a: &App) -> Vec<Item> {
    let g = &a.grew;
    let on = g.base.as_ref().map(|b| b.time);
    g.times.iter().map(|&t| Item { on: on == Some(t), ..Item::new(Cmd::Base(t), &draw::day(t, g.now)) }).chain([Item::new(Cmd::Forget, forget_text())]).collect()
}

pub(crate) fn run(hwnd: HWND, cmd: Cmd) {
    let (h, scan, volume) = APP.with_borrow(|a| (hwnd as isize, a.scan, a.grew.volume));
    match cmd {
        Cmd::Base(time) => { std::thread::spawn(move || post(h, scan, Msg::Loaded { time, sizes: shots::load(volume, time) })); }
        Cmd::Forget => {
            let ask = t!("Удалить размеры папок, сохранённые при прошлых чтениях всех дисков?\n\nСами папки не изменятся. Сравнивать будет не с чем, пока диск не будет прочитан снова.", "Delete the folder sizes kept from earlier scans of all drives?\n\nThe folders themselves are not touched. There will be nothing to compare with until a drive is scanned again.", pt: "Excluir os tamanhos de pastas guardados das leituras anteriores de todas as unidades?\n\nAs pastas em si não mudam. Não haverá com o que comparar até uma unidade ser examinada de novo.", es: "¿Eliminar los tamaños de carpetas guardados de los análisis anteriores de todas las unidades?\n\nLas carpetas no se tocan. No habrá con qué comparar hasta que se vuelva a analizar una unidad.", de: "Die Ordnergrößen aus früheren Einlesevorgängen aller Laufwerke löschen?\n\nDie Ordner selbst bleiben unverändert. Bis ein Laufwerk wieder eingelesen wird, gibt es nichts zu vergleichen.", fr: "Supprimer les tailles de dossiers conservées des analyses précédentes de tous les lecteurs ?\n\nLes dossiers eux-mêmes ne changent pas. Il n’y aura rien à comparer jusqu’à la prochaine analyse d’un lecteur.", tw: "要刪除先前掃描所有磁碟機時保存的資料夾大小嗎？\n\n資料夾本身不會變動。在再次掃描磁碟機之前，將沒有可比較的資料。", uk: "Видалити розміри папок, збережені під час минулих читань усіх дисків?\n\nСамі папки не зміняться. Порівнювати буде ні з чим, доки диск не буде прочитано знову.");
            let yes = unsafe { MessageBoxW(hwnd, wide(ask).as_ptr(), wide("WinRust Disk").as_ptr(), MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2) } == IDOK;
            if yes { std::thread::spawn(move || post(h, scan, Msg::Cleared(shots::clear()))); }
        }
        _ => {}
    }
}

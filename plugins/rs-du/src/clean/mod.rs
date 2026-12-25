// Cleaner for ordinary users: every item says what it is, how risky it is and how it goes away.
// Safe/Rebuild items regenerate on their own and are picked by default; Ask items (old files, recycle bin, Windows.old)
// are only removed when chosen. What could be missed (`Item::undo`) goes to a quarantine on its own drive and can be brought
// back for some days; large caches and what is thrown away already are deleted at once, and the list says which is which.
// The component store and the hibernation file are Windows' own: DISM and powercfg shrink them, no file is touched here.
// shortcuts: Windows.old/SoftwareDistribution may need ownership rights (reported as "partly kept");
// leftovers of uninstalled programs in AppData are not detected; no restore point is created (quarantine instead).
use crate::*;
use std::{cmp::Reverse, time::{Duration, SystemTime, UNIX_EPOCH}};
use winrust_common::folders::linked;

mod files;
mod finds;
mod quarantine;
mod rules;
mod show;
mod system;
mod undo;
use files::{Holder, contents, erase, older, size_of};
use finds::{big_old, old_downloads, projects};
use show::{Log, line, list, paths};
use system::{free_space, records_access, system_items, system_tool};

pub use quarantine::{expire, keep_days, set_keep_days};
pub use undo::{print_runs, purge, restore, screen};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Risk { Safe, Rebuild, Ask }
/// Wipe: what is in the paths goes, the folders stay. Remove: the paths themselves go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How { Wipe, Remove, Components, Hibernation }

/// `entries` are the exact files and folders that go, with sizes; `undo`: to the quarantine and not for good.
struct Item { risk: Risk, how: How, label: String, note: &'static str, paths: Vec<PathBuf>, bytes: u64, min_age: Duration, undo: bool, entries: Vec<(PathBuf, u64)> }

impl Item {
    fn new(risk: Risk, how: How, label: String, note: &'static str, paths: Vec<PathBuf>) -> Item {
        let paths = paths.into_iter().map(|p| p.components().collect()).collect(); // one kind of slash
        Item { risk, how, label, note, paths, bytes: 0, min_age: Duration::ZERO, undo: false, entries: vec![] }
    }

    /// Finds out what cleaning the item takes. Links are left out: they could lead this elevated process anywhere.
    fn measure(&mut self) {
        self.paths.retain(|p| p.symlink_metadata().is_ok() && !linked(p));
        match self.how {
            How::Hibernation => self.bytes = self.paths.iter().map(|p| size_of(p) / 2).sum(), // a full file is 40% of the RAM, a reduced one 20%
            How::Components => {} // only DISM knows, and asking it takes minutes
            How::Wipe => {
                for p in &self.paths { contents(p, self.min_age, &mut self.entries); }
                self.bytes = self.entries.iter().map(|e| e.1).sum();
            }
            How::Remove => {
                if self.entries.is_empty() { self.entries = self.paths.iter().map(|p| (p.clone(), if self.bytes > 0 { self.bytes } else { size_of(p) })).collect(); }
                self.entries.retain(|e| self.paths.contains(&e.0));
                self.bytes = self.entries.iter().map(|e| e.1).sum();
            }
        }
    }
}

/// What the command line asked of the cleaner.
#[derive(Clone, Copy, Default)]
pub struct Options { pub apply: bool, pub ask: bool, pub all: bool, pub safe: bool, pub paths: bool }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// True when nothing touched the file (written, read, created) for `days`.
pub(super) fn quiet_for(m: &fs::Metadata, days: u64) -> bool {
    [m.modified(), m.accessed(), m.created()].into_iter().flatten().max()
        .is_some_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(days * 86400)))
}

/// A dir is idle when it and its direct children (release/, debug/, .package-lock.json...) are quiet for `days`.
pub(super) fn idle(p: &Path, days: u64) -> bool {
    p.metadata().is_ok_and(|m| quiet_for(&m, days)) && fs::read_dir(p).into_iter().flatten().flatten().all(|e| e.metadata().is_ok_and(|m| quiet_for(&m, days)))
}

pub(super) fn subdirs(base: &Path, pred: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    fs::read_dir(base).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && pred(&e.file_name().to_string_lossy())).map(|e| e.path()).collect()
}

/// Enter = defaults, "a" = everything, "n" = nothing, numbers (1-based, any separator) = defaults plus those.
fn select(s: &str, sel: &mut [bool]) {
    match s.trim().to_lowercase().as_str() {
        "" => {}
        "a" => sel.fill(true),
        t if t.chars().all(|c| c.is_ascii_digit() || " ,;".contains(c)) => for n in t.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<usize>().ok()) {
            if let Some(x) = sel.get_mut(n.wrapping_sub(1)) { *x = true; }
        },
        _ => sel.fill(false), // "n", "no", a typo: nothing is deleted unless the answer is understood
    }
}

/// Everything that can be cleaned, the safest first and the biggest first within that.
fn items(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char) -> Vec<Item> {
    let mut items = rules::rules();
    // Portable programs ship node_modules next to package.json too and cannot be told from a project: never picked by default.
    let (node, target): (Vec<_>, Vec<_>) = projects(recs, tot, drive).into_iter().partition(|(p, _)| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("node_modules")));
    for (risk, list, label, note) in [
        (Risk::Rebuild, target, t!("Папки сборки Rust (target)", "Rust build folders (target)", tw: "Rust 建置資料夾 (target)", uk: "Теки збірки Rust (target)", es: "Carpetas de compilación de Rust (target)"), t!("Пересоберутся при следующей сборке.", "They are rebuilt on the next build.", tw: "下次建置時會自動重新產生。", uk: "Перезберуться під час наступної збірки.", es: "Se reconstruyen en la siguiente compilación.")),
        (Risk::Ask, node, t!("Папки node_modules", "node_modules folders", tw: "node_modules 資料夾", uk: "Теки node_modules", es: "Carpetas node_modules"), t!("Проекты восстановят их через npm install, а переносные программы с такими папками перестанут работать.", "Projects get them back with npm install, portable programs that carry such folders stop working.", tw: "專案可透過 npm install 還原，但內含此資料夾的可攜式程式將會無法運作。", uk: "Проєкти відновлять їх через npm install, а портативні програми з такими теками перестануть працювати.", es: "Los proyectos las recuperan con npm install; los programas portátiles que llevan esas carpetas dejan de funcionar.")),
    ] {
        let (bytes, paths) = (list.iter().map(|x| x.1).sum(), list.iter().map(|x| x.0.clone()).collect());
        items.push(Item { bytes, undo: risk == Risk::Ask, entries: list, ..Item::new(risk, How::Remove, label.into(), note, paths) });
    }
    items.push(Item::new(Risk::Ask, How::Wipe, t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик").into(), t!("Файлы, которые вы уже удалили.", "Files you have already deleted.", ja: "すでに削除したファイルです。", pt: "Arquivos que você já excluiu.", zh: "你已经删除的文件。", es: "Archivos que ya eliminaste.", de: "Dateien, die Sie bereits gelöscht haben.", fr: "Fichiers que vous avez déjà supprimés.", tr: "Zaten silmiş olduğun dosyalar.", tw: "您已經刪除的檔案。", uk: "Файли, які ви вже видалили."), subdirs(Path::new(&format!("{drive}:\\$Recycle.Bin")), |_| true))); // one per user, the others' need admin
    let dl = old_downloads();
    let skip = dl.as_ref().map(|d| d.paths.clone()).unwrap_or_default();
    items.extend(dl);
    items.extend(big_old(recs, tot, drive, &skip));
    items.extend(system_items(drive));
    items.iter_mut().for_each(Item::measure);
    items.retain(|i| i.how == How::Components || i.bytes >= 1 << 20); // crumbs (an "empty" recycle bin is 987 bytes) are noise
    items.sort_by_key(|i| (i.risk as u8, Reverse(i.bytes)));
    items
}

pub fn clean(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char, o: Options) {
    let items = items(recs, tot, drive);
    let mut sel: Vec<bool> = items.iter().map(|i| o.all || if o.safe { i.risk == Risk::Safe } else { i.risk != Risk::Ask }).collect();
    list(&items, &sel);
    if o.paths { for i in &items { paths(i, usize::MAX); } }
    if !o.apply && !o.ask { println!("{}", t!("(только просмотр; --apply удалит безопасное, --apply --all всё, --apply --safe только зелёное)", "(preview only; --apply deletes the safe items, --apply --all everything, --apply --safe only the green ones)", ja: "(プレビューのみ。--apply で安全な項目を削除、--apply --all ですべて、--apply --safe で緑の項目のみ)", pt: "(apenas visualização; --apply exclui os itens seguros, --apply --all tudo, --apply --safe só os verdes)", zh: "（仅预览；--apply 删除安全项，--apply --all 删除全部，--apply --safe 只删除绿色项）", es: "(solo vista previa; --apply elimina lo seguro, --apply --all todo, --apply --safe solo lo verde)", de: "(nur Vorschau; --apply löscht die sicheren Elemente, --apply --all alles, --apply --safe nur die grünen)", fr: "(aperçu uniquement ; --apply supprime les éléments sans risque, --apply --all supprime tout, --apply --safe supprime uniquement les éléments verts)", tr: "(yalnızca önizleme; --apply güvenli öğeleri, --apply --all hepsini, --apply --safe yalnızca yeşilleri siler)", tw: "（僅供預覽；--apply 刪除安全項目，--apply --all 刪除全部，--apply --safe 僅刪除綠色項目）", uk: "(лише перегляд; --apply видалить безпечні, --apply --all — усе, --apply --safe — лише зелені)")); return; }
    if !o.apply { loop {
        let l = line(t!("Enter = безопасное (зелёное и жёлтое), a = всё, 12,13 = безопасное + эти номера, ?3 = какие файлы в пункте 3, u = карантин, n = отмена: ", "Enter = the safe items (green and yellow), a = everything, 12,13 = safe + these numbers, ?3 = the files of item 3, u = quarantine, n = cancel: ", ja: "Enter = 安全な項目 (緑と黄)、a = すべて、12,13 = 安全な項目 + 指定番号、?3 = 項目 3 のファイル一覧、u = 隔離、n = キャンセル: ", pt: "Enter = itens seguros (verdes e amarelos), a = tudo, 12,13 = seguros + esses números, ?3 = arquivos do item 3, u = quarentena, n = cancelar: ", zh: "Enter = 安全项（绿色和黄色），a = 全部，12,13 = 安全项 + 这些编号，?3 = 第 3 项的文件，u = 隔离区，n = 取消：", es: "Enter = lo seguro (verde y amarillo), a = todo, 12,13 = lo seguro + esos números, ?3 = archivos del punto 3, u = cuarentena, n = cancelar: ", de: "Enter = sichere Elemente (grün und gelb), a = alles, 12,13 = sichere + diese Nummern, ?3 = Dateien von Punkt 3, u = Quarantäne, n = abbrechen: ", fr: "Entrée = sans risque (verts et jaunes), a = tout, 12,13 = sans risque + ces numéros, ?3 = fichiers du point 3, u = quarantaine, n = annuler : ", tr: "Enter = güvenliler (yeşil ve sarı), a = hepsi, 12,13 = güvenliler + bu numaralar, ?3 = 3. maddenin dosyaları, u = karantina, n = iptal: ", tw: "Enter = 安全項目（綠色與黃色）、a = 全部、12,13 = 安全項目 + 指定編號、?3 = 第 3 項的檔案、u = 隔離區、n = 取消：", uk: "Enter = безпечне (зелене й жовте), a = усе, 12,13 = безпечне + ці номери, ?3 = які файли в пункті 3, u = карантин, n = скасувати: "));
        match l.trim() {
            "u" | "U" => { screen(None); list(&items, &sel); }
            t if t.starts_with('?') => if let Some(i) = t[1..].trim().parse::<usize>().ok().and_then(|n| items.get(n.wrapping_sub(1))) { paths(i, 300); },
            t => { select(t, &mut sel); break; }
        }
    } }
    let chosen: Vec<&Item> = items.iter().zip(&sel).filter(|(_, s)| **s).map(|(i, _)| i).collect();
    if !chosen.is_empty() { println!("{}", show::plan(&chosen)); }
    let go = !chosen.is_empty() && (!o.ask || line(t!("Enter = начать, n = отмена: ", "Enter = start, n = cancel: ", ja: "Enter = 開始、n = キャンセル: ", pt: "Enter = começar, n = cancelar: ", zh: "Enter = 开始，n = 取消：", es: "Enter = empezar, n = cancelar: ", de: "Enter = starten, n = abbrechen: ", fr: "Entrée = commencer, n = annuler : ", tr: "Enter = başla, n = iptal: ", tw: "Enter = 開始、n = 取消：", uk: "Enter = почати, n = скасувати: ")).trim().is_empty());
    if !go { if o.ask { line(t!("Ничего не удалено. Нажмите Enter, чтобы закрыть.", "Nothing was deleted. Press Enter to close.", ja: "何も削除されませんでした。Enter キーを押すと閉じます。", pt: "Nada foi excluído. Pressione Enter para fechar.", zh: "未删除任何内容。按 Enter 关闭。", es: "No se eliminó nada. Pulsa Enter para cerrar.", de: "Es wurde nichts gelöscht. Drücken Sie Enter zum Schließen.", fr: "Aucun élément n’a été supprimé. Appuyez sur Entrée pour fermer.", tr: "Hiçbir şey silinmedi. Kapatmak için Enter'a bas.", tw: "未刪除任何項目。按 Enter 鍵關閉。", uk: "Нічого не видалено. Натисніть Enter, щоб закрити.")); } return; }

    let stamp = now();
    let (freed, held) = run(&chosen, drive, stamp);
    let days = keep_days();
    println!("{}", tf!("\nОсвобождено: {}. В карантине: {} (это место ещё занято, оно освободится через {days} дн. или после удаления из карантина).", "\nFreed: {}. In quarantine: {} (this space is still taken; it is freed in {days} days or when you delete it from the quarantine).", ja: "\n解放: {}。隔離中: {} (この容量はまだ使用中です。{days} 日後、または隔離から削除すると解放されます)。", pt: "\nLiberado: {}. Em quarentena: {} (esse espaço ainda está ocupado; será liberado em {days} dias ou ao excluir da quarentena).", zh: "\n已释放：{}。隔离区中：{}（这部分空间仍被占用，{days} 天后或从隔离区删除后释放）。", es: "\nLiberado: {}. En cuarentena: {} (ese espacio sigue ocupado; se libera en {days} días o al eliminarlo de la cuarentena).", de: "\nFreigegeben: {}. In Quarantäne: {} (dieser Platz ist noch belegt; er wird in {days} Tagen oder beim Löschen aus der Quarantäne frei).", fr: "\nEspace libéré : {}. En quarantaine : {} (cet espace est encore occupé ; il sera libéré dans {days} jours ou en le supprimant de la quarantaine).", tr: "\nAçılan alan: {}. Karantinada: {} (bu alan hâlâ dolu; {days} gün sonra ya da karantinadan silinince açılır).", tw: "\n已釋放：{}。隔離區中：{}（這部分空間仍被佔用，{days} 天後或從隔離區刪除後才會釋放）。", uk: "\nЗвільнено: {}. У карантині: {} (це місце ще зайняте, воно звільниться через {days} дн. або після видалення з карантину).", human(freed), human(held)));
    if Log::path().exists() { println!("{}", tf!("Список: {}", "List: {}", ja: "一覧: {}", pt: "Lista: {}", zh: "列表：{}", es: "Lista: {}", de: "Liste: {}", fr: "Liste : {}", tr: "Liste: {}", tw: "清單：{}", uk: "Список: {}", Log::path().display())); }
    if o.ask { undo::after(stamp, held); }
}

/// Cleans the chosen items. Returns (bytes freed, bytes now in quarantine).
fn run(chosen: &[&Item], drive: char, stamp: u64) -> (u64, u64) {
    let (mut freed, mut held, days, mut log) = (0u64, 0u64, keep_days(), Log::new());
    for i in chosen {
        if matches!(i.how, How::Components | How::Hibernation) {
            let before = free_space(drive);
            let ok = if i.how == How::Components {
                system_tool("dism.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
            } else {
                // a size somebody set by hand keeps the file full until it is reset
                system_tool("powercfg.exe", &["/h", "/type", "reduced"]) || (system_tool("powercfg.exe", &["/h", "/size", "0"]) && system_tool("powercfg.exe", &["/h", "/type", "reduced"]))
            };
            if ok { freed += free_space(drive).saturating_sub(before); } else { println!("{}", tf!("не удалось убрать: {}", "could not remove: {}", ja: "削除できませんでした: {}", pt: "não foi possível remover: {}", zh: "无法移除：{}", es: "no se pudo eliminar: {}", de: "konnte nicht entfernt werden: {}", fr: "impossible de supprimer : {}", tr: "kaldırılamadı: {}", tw: "無法移除：{}", uk: "не вдалося прибрати: {}", i.label)); }
            continue;
        }
        // the answer may have taken minutes: what a program has touched since stays
        let now: Vec<&(PathBuf, u64)> = i.entries.iter().filter(|e| i.min_age.is_zero() || older(&e.0, i.min_age)).collect();
        let mut left = 0;
        if i.undo {
            let sizes: HashMap<&Path, u64> = now.iter().map(|e| (e.0.as_path(), e.1)).collect();
            let mut drives: Vec<char> = now.iter().filter_map(|e| e.0.to_string_lossy().chars().next()).collect();
            drives.sort_unstable();
            drives.dedup();
            for d in drives {
                let mine = now.iter().filter(|e| e.0.to_string_lossy().starts_with(d)).map(|e| e.0.clone()).collect();
                quarantine::Depot::of(d).take(stamp, days, mine, |p, ok, size| {
                    let size = size.or(sizes.get(p).copied()).unwrap_or(0);
                    if ok { held += size } else { left += size }
                    log.add(if ok { "quarantine" } else { "kept" }, size, p);
                });
            }
        } else {
            let mut holder = Holder::default();
            for (p, size) in now {
                if holder.hold(p) { erase(p); }
                let rest = size_of(p);
                freed += size.saturating_sub(rest);
                left += rest;
                log.add(if p.symlink_metadata().is_ok() { "kept" } else { "deleted" }, *size, p);
            }
        }
        if left > 0 { println!("{}", tf!("частично осталось {} (занято программой или нет прав): {}", "partially left {} (in use by a program or no rights): {}", ja: "{} が残りました (プログラムが使用中、または権限がありません): {}", pt: "{} restaram parcialmente (em uso por um programa ou sem permissão): {}", zh: "部分残留 {}（被程序占用或没有权限）：{}", es: "quedó en parte {} (en uso por un programa o sin permisos): {}", de: "teilweise übrig geblieben: {} (von einem Programm verwendet oder keine Rechte): {}", fr: "{} partiellement conservé (utilisé par un programme ou droits insuffisants) : {}", tr: "{} kısmen kaldı (program kullanıyor veya izin yok): {}", tw: "部分殘留 {}（正被程式使用中或權限不足）：{}", uk: "частково залишилося {} (зайнято програмою або немає прав): {}", human(left), i.label)); }
    }
    (freed, held)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_defaults_all_none_and_numbers() {
        let mut s = [true, true, false, false];
        select("", &mut s); assert_eq!(s, [true, true, false, false]);
        select("4", &mut s); assert_eq!(s, [true, true, false, true]);
        select("3, 99,0", &mut s); assert_eq!(s, [true, true, true, true]);
        select("n", &mut s); assert_eq!(s, [false; 4]);
        for no in ["no", "q", "нет", "exit", "1 no"] { let mut s = [true; 4]; select(no, &mut s); assert_eq!(s, [false; 4], "{no}"); }
        select("a", &mut s); assert_eq!(s, [true; 4]);
    }

    #[test]
    fn big_files_are_looked_for_inside_the_profile_only() {
        let me = r"c:\users\me\";
        assert!(finds::in_profile(r"c:\users\me\videos\a.mkv", me));
        for other in [r"c:\users\other\a.mkv", r"c:\users\me2\a.mkv", r"c:\a.mkv", r"c:\"] { assert!(!finds::in_profile(other, me), "{other}"); }
    }

    #[test]
    fn last_access_setting() {
        for (value, on) in [(None, true), (Some(0), true), (Some(2), true), (Some(0x8000_0002), true), (Some(1), false), (Some(3), false), (Some(0x8000_0001), false), (Some(0x8000_0003), false)] {
            assert_eq!(records_access(value), on, "{value:x?}");
        }
    }

    #[test]
    fn windows_items_are_offered_only_on_its_own_drive_and_never_by_default() {
        let win = env::var("SystemRoot").unwrap().chars().next().unwrap();
        assert!(system_items(win).iter().all(|i| i.risk == Risk::Ask) && !system_items(win).is_empty());
        assert!(system_items(if win.eq_ignore_ascii_case(&'Z') { 'Y' } else { 'Z' }).is_empty());
    }

    #[test]
    fn rule_paths_are_absolute() {
        // a missing env var must never turn into a relative path that wipes something in the current dir
        for i in rules::rules() { for p in &i.paths { assert!(p.is_absolute() && !p.to_string_lossy().contains('/'), "{}", p.display()); } }
    }
}

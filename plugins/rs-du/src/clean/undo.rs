//! Bringing a cleaning back, or ending it for good: as commands and as a small dialogue in the console.
use super::*;
use super::{quarantine::{Row, Run, denied, runs}, show::more};
use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Storage::FileSystem::FileTimeToLocalFileTime, System::Time::FileTimeToSystemTime};

/// Rows shown at once; the numbers of the others can be used all the same.
const SHOWN: usize = 100;

/// Local date and time of a Unix time.
fn date(unix: u64) -> String {
    let t = unix.saturating_mul(10_000_000).saturating_add(116_444_736_000_000_000);
    let (utc, mut local, mut s) = (FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }, unsafe { std::mem::zeroed::<SYSTEMTIME>() });
    if unsafe { FileTimeToLocalFileTime(&utc, &mut local) == 0 || FileTimeToSystemTime(&local, &mut s) == 0 } { return "?".into(); }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute)
}

/// "1, 3-5" as indexes from 0, each once and in order. None unless every part is a number of the list.
fn numbers(s: &str, count: usize) -> Option<Vec<usize>> {
    let mut v = vec![];
    for part in s.split([',', ';', ' ']).filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
        if a == 0 || a > b || b > count { return None; }
        v.extend(a - 1..b);
    }
    v.sort_unstable();
    v.dedup();
    (!v.is_empty()).then_some(v)
}

fn describe(r: &Run) -> String {
    tf!("{}  {:>9}  файлов и папок: {}, осталось дней: {}", "{}  {:>9}  files and folders: {}, days left: {}", ja: "{}  {:>9}  ファイルとフォルダー: {}、残り日数: {}", pt: "{}  {:>9}  arquivos e pastas: {}, dias restantes: {}", zh: "{}  {:>9}  文件和文件夹：{}，剩余天数：{}", es: "{}  {:>9}  archivos y carpetas: {}, días restantes: {}", de: "{}  {:>9}  Dateien und Ordner: {}, Tage übrig: {}", fr: "{}  {:>9}  fichiers et dossiers : {}, jours restants : {}", tr: "{}  {:>9}  dosya ve klasör: {}, kalan gün: {}", tw: "{}  {:>9}  檔案與資料夾：{}，剩餘天數：{}", uk: "{}  {:>9}  файлів і папок: {}, залишилося днів: {}", date(r.stamp), human(r.bytes()), r.rows.len(), r.days_left())
}

fn print_items(r: &Run, max: usize) {
    for (n, (row, size)) in r.rows.iter().enumerate().take(max) { println!("{:>4}. {:>9}  {}", n + 1, human(*size), row.from.display()); }
}

/// False, with a message, when there is nothing to list or the rights to look are missing.
fn any(v: &[Run]) -> bool {
    if denied() {
        eprintln!("{}", t!("Карантин открыт только администраторам: запустите от имени администратора.", "Only administrators can open the quarantine: run as administrator.", ja: "隔離は管理者のみ開けます。管理者として実行してください。", pt: "Só administradores podem abrir a quarentena: execute como administrador.", zh: "只有管理员可以打开隔离区：请以管理员身份运行。", es: "Solo los administradores pueden abrir la cuarentena: ejecuta como administrador.", de: "Nur Administratoren können die Quarantäne öffnen: als Administrator ausführen.", fr: "Seuls les administrateurs peuvent ouvrir la quarantaine : exécutez en tant qu’administrateur.", tr: "Karantinayı yalnızca yöneticiler açabilir: yönetici olarak çalıştırın.", tw: "只有系統管理員可以開啟隔離區：請以系統管理員身分執行。", uk: "Карантин відкритий лише адміністраторам: запустіть від імені адміністратора."));
        return false;
    }
    if v.is_empty() { println!("{}", t!("Карантин пуст.", "The quarantine is empty.", ja: "隔離は空です。", pt: "A quarentena está vazia.", zh: "隔离区是空的。", es: "La cuarentena está vacía.", de: "Die Quarantäne ist leer.", fr: "La quarantaine est vide.", tr: "Karantina boş.", tw: "隔離區是空的。", uk: "Карантин порожній.")); }
    !v.is_empty()
}

fn put_back(rows: &[&Row]) -> bool {
    let mut all = true;
    quarantine::restore(rows, |r, to| {
        all &= to.is_some();
        match to {
            Some(p) if p == r.from => println!("{} {}", t!("восстановлено", "restored", ja: "復元しました", pt: "restaurado", zh: "已恢复", es: "restaurado", de: "wiederhergestellt", fr: "restauré", tr: "geri yüklendi", tw: "已還原", uk: "відновлено"), p.display()),
            Some(p) => println!("{}", tf!("место уже занято другим файлом, восстановлено рядом: {}", "something else is there now, restored beside it: {}", ja: "元の場所が使われているため、隣に復元しました: {}", pt: "já há outro item no local; restaurado ao lado: {}", zh: "原位置已有其他文件，已恢复到旁边：{}", es: "ya hay otro elemento allí; restaurado al lado: {}", de: "dort liegt inzwischen etwas anderes, daneben wiederhergestellt: {}", fr: "l’emplacement est occupé, restauré à côté : {}", tr: "yerinde başka bir öge var, yanına geri yüklendi: {}", tw: "原位置已有其他檔案，已還原到旁邊：{}", uk: "місце вже зайняте іншим файлом, відновлено поруч: {}", p.display())),
            None => println!("{} {}", t!("ОШИБКА, осталось в карантине", "FAILED, still in quarantine", ja: "失敗、隔離に残っています", pt: "FALHOU, continua em quarentena", zh: "失败，仍在隔离区", es: "FALLÓ, sigue en cuarentena", de: "FEHLER, noch in Quarantäne", fr: "ÉCHEC, toujours en quarantaine", tr: "BAŞARISIZ, hâlâ karantinada", tw: "失敗，仍在隔離區", uk: "ПОМИЛКА, залишилося в карантині"), r.from.display()),
        }
    });
    all
}

fn end(rows: &[&Row]) {
    println!("{}", tf!("Удалено из карантина навсегда, освобождено {}", "Deleted from the quarantine for good, {} freed", ja: "隔離から完全に削除し、{} を解放しました", pt: "Excluído da quarentena para sempre, {} liberados", zh: "已从隔离区永久删除，释放 {}", es: "Eliminado de la cuarentena para siempre, {} liberados", de: "Endgültig aus der Quarantäne gelöscht, {} freigegeben", fr: "Supprimé définitivement de la quarantaine, {} libérés", tr: "Karantinadan kalıcı olarak silindi, {} açıldı", tw: "已從隔離區永久刪除，釋放 {}", uk: "Видалено з карантину назавжди, звільнено {}", human(quarantine::purge(rows))));
}

fn sure() -> bool {
    let l = line(t!("Удалить навсегда, без возможности вернуть? y = да: ", "Delete for good, with no way back? y = yes: ", ja: "完全に削除しますか? 元に戻せません。y = はい: ", pt: "Excluir para sempre, sem volta? y = sim: ", zh: "永久删除且无法恢复？y = 是：", es: "¿Eliminar para siempre, sin vuelta atrás? y = sí: ", de: "Endgültig löschen, ohne Weg zurück? y = ja: ", fr: "Supprimer définitivement, sans retour possible ? y = oui : ", tr: "Geri dönüşü olmadan kalıcı silinsin mi? y = evet: ", tw: "要永久刪除且無法還原嗎？y = 是：", uk: "Видалити назавжди, без можливості повернути? y = так: "));
    matches!(l.trim().to_lowercase().as_str(), "y" | "yes" | "д" | "да")
}

fn rows(r: &Run) -> Vec<&Row> { r.rows.iter().map(|x| &x.0).collect() }

/// `--runs [N]`: the runs, or the files of run N (1 = the newest).
pub fn print_runs(drive: Option<char>, n: Option<usize>) -> bool {
    let v = runs(drive);
    if !any(&v) { return !denied(); }
    match n {
        None => for (n, r) in v.iter().enumerate() { println!("{:>3}. {}", n + 1, describe(r)); },
        Some(n) => match v.get(n.wrapping_sub(1)) { Some(r) => print_items(r, usize::MAX), None => return no_run(n) },
    }
    true
}

fn no_run(n: usize) -> bool {
    eprintln!("{}", tf!("нет запуска с номером {n} (список: rs-du --runs)", "there is no run number {n} (list them: rs-du --runs)", ja: "番号 {n} の実行はありません (一覧: rs-du --runs)", pt: "não há execução número {n} (lista: rs-du --runs)", zh: "没有编号为 {n} 的清理记录（列表：rs-du --runs）", es: "no hay ejecución número {n} (lista: rs-du --runs)", de: "es gibt keinen Lauf Nummer {n} (Liste: rs-du --runs)", fr: "aucune exécution numéro {n} (liste : rs-du --runs)", tr: "{n} numaralı çalıştırma yok (liste: rs-du --runs)", tw: "沒有編號 {n} 的清理紀錄（清單：rs-du --runs）", uk: "немає запуску з номером {n} (список: rs-du --runs)"));
    false
}

/// The rows a command means: run `n` (all runs without it), and of that only the `items` ("1,3-5"). None: a wrong number.
fn picked<'a>(v: &'a [Run], n: Option<usize>, items: Option<&str>) -> Option<Vec<&'a Row>> {
    let Some(n) = n else { return items.is_none().then(|| v.iter().flat_map(rows).collect()) };
    let Some(r) = v.get(n.wrapping_sub(1)) else { no_run(n); return None };
    let all = rows(r);
    match items { None => Some(all), Some(s) => Some(numbers(s, all.len())?.into_iter().map(|i| all[i]).collect()) }
}

/// `--restore [N] [--items 1,3-5]`. False when something could not be done.
pub fn restore(drive: Option<char>, n: Option<usize>, items: Option<&str>) -> bool {
    let v = runs(drive);
    any(&v) && picked(&v, n, items).is_some_and(|r| put_back(&r))
}

/// `--purge [N] [--items 1,3-5]`: for good.
pub fn purge(drive: Option<char>, n: Option<usize>, items: Option<&str>) -> bool {
    let v = runs(drive);
    any(&v) && picked(&v, n, items).map(|r| end(&r)).is_some()
}

/// The dialogue: the list of runs, and in each one its files.
pub fn screen(drive: Option<char>) {
    loop {
        let v = runs(drive);
        println!();
        if !any(&v) { return; }
        for (n, r) in v.iter().enumerate() { println!("{:>3}. {}", n + 1, describe(r)); }
        println!("{}", tf!("Всего занято карантином: {}", "Taken by the quarantine in total: {}", ja: "隔離の合計使用容量: {}", pt: "Total ocupado pela quarentena: {}", zh: "隔离区共占用：{}", es: "Total ocupado por la cuarentena: {}", de: "Von der Quarantäne insgesamt belegt: {}", fr: "Total occupé par la quarantaine : {}", tr: "Karantinanın kapladığı toplam yer: {}", tw: "隔離區共佔用：{}", uk: "Усього зайнято карантином: {}", human(v.iter().map(Run::bytes).sum())));
        let l = line(t!("Номер = открыть запуск, d = удалить всё навсегда, Enter = назад: ", "Number = open a run, d = delete all for good, Enter = back: ", ja: "番号 = 開く、d = すべて完全に削除、Enter = 戻る: ", pt: "Número = abrir uma execução, d = excluir tudo para sempre, Enter = voltar: ", zh: "编号 = 打开该次清理，d = 全部永久删除，Enter = 返回：", es: "Número = abrir una ejecución, d = eliminar todo para siempre, Enter = volver: ", de: "Nummer = Lauf öffnen, d = alles endgültig löschen, Enter = zurück: ", fr: "Numéro = ouvrir une exécution, d = tout supprimer définitivement, Entrée = retour : ", tr: "Numara = çalıştırmayı aç, d = hepsini kalıcı sil, Enter = geri: ", tw: "編號 = 開啟該次清理、d = 全部永久刪除、Enter = 返回：", uk: "Номер = відкрити запуск, d = видалити все назавжди, Enter = назад: "));
        match l.trim() {
            "d" | "D" => if sure() { end(&v.iter().flat_map(rows).collect::<Vec<_>>()) },
            t => match numbers(t, v.len()).as_deref() { Some(&[n]) => one(&v[n]), _ => return },
        }
    }
}

fn one(r: &Run) {
    println!("\n{}", describe(r));
    print_items(r, SHOWN);
    more(r.rows.len(), SHOWN, "rs-du --runs N");
    let l = line(t!("a = вернуть всё, 1,3-5 = вернуть эти, d = удалить запуск навсегда, Enter = назад: ", "a = restore all, 1,3-5 = restore these, d = delete the run for good, Enter = back: ", ja: "a = すべて復元、1,3-5 = 指定を復元、d = この実行分を完全に削除、Enter = 戻る: ", pt: "a = restaurar tudo, 1,3-5 = restaurar estes, d = excluir a execução para sempre, Enter = voltar: ", zh: "a = 全部恢复，1,3-5 = 恢复这些，d = 永久删除该次清理，Enter = 返回：", es: "a = restaurar todo, 1,3-5 = restaurar estos, d = eliminar la ejecución para siempre, Enter = volver: ", de: "a = alles wiederherstellen, 1,3-5 = diese, d = Lauf endgültig löschen, Enter = zurück: ", fr: "a = tout restaurer, 1,3-5 = restaurer ceux-ci, d = supprimer l’exécution définitivement, Entrée = retour : ", tr: "a = hepsini geri yükle, 1,3-5 = bunları, d = çalıştırmayı kalıcı sil, Enter = geri: ", tw: "a = 全部還原、1,3-5 = 還原這些、d = 永久刪除該次清理、Enter = 返回：", uk: "a = повернути все, 1,3-5 = повернути ці, d = видалити запуск назавжди, Enter = назад: "));
    let all = rows(r);
    match l.trim() {
        "a" | "A" => { put_back(&all); }
        "d" | "D" => if sure() { end(&all) },
        t => if let Some(v) = numbers(t, all.len()) { put_back(&v.into_iter().map(|i| all[i]).collect::<Vec<_>>()); },
    }
}

fn close() -> &'static str { t!("Нажмите Enter, чтобы закрыть.", "Press Enter to close.", ja: "Enter キーを押すと閉じます。", pt: "Pressione Enter para fechar.", zh: "按 Enter 关闭。", es: "Pulsa Enter para cerrar.", de: "Drücken Sie Enter zum Schließen.", fr: "Appuyez sur Entrée pour fermer.", tr: "Kapatmak için Enter'a bas.", tw: "按 Enter 鍵關閉。", uk: "Натисніть Enter, щоб закрити.") }

/// The end of a cleaning the user watched: the last word on what it put aside.
pub(super) fn after(stamp: u64, held: u64) {
    if held == 0 {
        line(close());
        return;
    }
    let l = line(t!("Enter = закрыть, u = вернуть файлы этой чистки, d = удалить их навсегда и освободить место: ", "Enter = close, u = bring the files of this cleaning back, d = delete them for good and free the space: ", ja: "Enter = 閉じる、u = 今回のファイルを元に戻す、d = 完全に削除して容量を解放: ", pt: "Enter = fechar, u = restaurar os arquivos desta limpeza, d = excluí-los para sempre e liberar o espaço: ", zh: "Enter = 关闭，u = 恢复本次清理的文件，d = 永久删除并释放空间：", es: "Enter = cerrar, u = restaurar los archivos de esta limpieza, d = eliminarlos para siempre y liberar el espacio: ", de: "Enter = schließen, u = Dateien dieser Bereinigung zurückholen, d = endgültig löschen und Platz freigeben: ", fr: "Entrée = fermer, u = restaurer les fichiers de ce nettoyage, d = les supprimer définitivement et libérer l’espace : ", tr: "Enter = kapat, u = bu temizliğin dosyalarını geri getir, d = kalıcı sil ve yer aç: ", tw: "Enter = 關閉、u = 還原本次清理的檔案、d = 永久刪除並釋放空間：", uk: "Enter = закрити, u = повернути файли цієї чистки, d = видалити їх назавжди та звільнити місце: "));
    let v = runs(None);
    let Some(r) = v.iter().find(|r| r.stamp == stamp) else { return };
    match l.trim() {
        "u" | "U" => { put_back(&rows(r)); }
        "d" | "D" => if sure() { end(&rows(r)) } else { return },
        _ => return,
    }
    line(close());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_ranges() {
        assert_eq!(numbers("1, 3-5 4", 5), Some(vec![0, 2, 3, 4]));
        for bad in ["", "0", "6", "5-3", "1-6", "a", "1,x", "-", "1-", "99999999999999999999999"] { assert_eq!(numbers(bad, 5), None, "{bad}"); }
    }

    #[test]
    fn a_command_names_a_run_and_its_items() {
        let row = |n: u64| (Row { stamp: 9, from: format!(r"C:\{n}").into(), held: format!(r"C:\q\{n}").into() }, n);
        let v = [Run { stamp: 9, days: 7, rows: (1..4).map(row).collect() }, Run { stamp: 5, days: 7, rows: (8..9).map(row).collect() }];
        let names = |n, items| picked(&v, n, items).map(|r| r.iter().map(|r| r.from.to_string_lossy()[3..].to_string()).collect::<Vec<_>>().join(","));
        assert_eq!(names(None, None).as_deref(), Some("1,2,3,8"));
        assert_eq!(names(Some(1), Some("2-3")).as_deref(), Some("2,3"));
        assert_eq!(names(Some(2), None).as_deref(), Some("8"));
        for (n, items) in [(Some(3), None), (Some(0), None), (Some(2), Some("2")), (None, Some("1"))] { assert_eq!(names(n, items), None); }
    }

    #[test]
    fn dates_are_written_in_full() {
        let d = date(1_766_620_800); // 2025-12-25 UTC, a day around it in any time zone
        assert!(d.starts_with("2025-12-2") && d.len() == 16, "{d}");
        assert_eq!(date(u64::MAX), "?");
    }
}

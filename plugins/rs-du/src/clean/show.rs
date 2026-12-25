//! What the console shows: the list of items, their files, and the log of what was done.
use super::*;
use windows_sys::Win32::{System::Console::{ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE, SetConsoleMode}, UI::Shell::FOLDERID_LocalAppData};

fn vt() -> bool {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut m = 0;
        GetConsoleMode(h, &mut m) != 0 && SetConsoleMode(h, m | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

/// Asks and waits for the answer. A closed input means no.
pub(super) fn line(p: &str) -> String {
    print!("{p}");
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    if std::io::stdin().read_line(&mut l).unwrap_or(0) == 0 { l.push('n'); }
    l
}

fn restorable() -> String {
    tf!(" Уйдёт в карантин: {} дн. можно вернуть, всё это время место занято.", " Goes to quarantine: can be brought back for {} days, the space stays taken until then.", ja: " 隔離します: {} 日間は元に戻せますが、その間は容量を使用します。", pt: " Vai para a quarentena: pode ser restaurado por {} dias, e o espaço fica ocupado até lá.", zh: " 移入隔离区：{} 天内可以恢复，期间仍占用空间。", es: " Va a la cuarentena: se puede restaurar durante {} días y el espacio sigue ocupado hasta entonces.", de: " Kommt in Quarantäne: {} Tage lang wiederherstellbar, so lange bleibt der Platz belegt.", fr: " Mis en quarantaine : récupérable pendant {} jours, l’espace reste occupé jusque-là.", tr: " Karantinaya gider: {} gün boyunca geri alınabilir, o zamana kadar yer kaplar.", tw: " 移至隔離區：{} 天內可還原，期間仍佔用空間。", uk: " Піде в карантин: {} дн. можна повернути, увесь цей час місце зайняте.", keep_days())
}

pub(super) fn list(items: &[Item], sel: &[bool]) {
    if let Some(p) = winrust_common::folders::refused_temp() {
        println!("{}", tf!("Папка %TEMP% ({}) не похожа на временную, её содержимое не очищается.", "The %TEMP% folder ({}) does not look like a temp folder; it is not cleaned.", ja: "%TEMP% フォルダー ({}) は一時フォルダーではないようなので、クリーンアップしません。", pt: "A pasta %TEMP% ({}) não parece ser temporária; não será limpa.", zh: "%TEMP% 文件夹（{}）看起来不是临时文件夹，不会清理。", es: "La carpeta %TEMP% ({}) no parece temporal; no se limpia.", de: "Der Ordner %TEMP% ({}) sieht nicht wie ein Temp-Ordner aus und wird nicht bereinigt.", fr: "Le dossier %TEMP% ({}) ne semble pas temporaire ; il n’est pas nettoyé.", tr: "%TEMP% klasörü ({}) geçici klasöre benzemiyor, temizlenmiyor.", tw: "%TEMP% 資料夾（{}）看起來不是暫存資料夾，不會清理。", uk: "Папка %TEMP% ({}) не схожа на тимчасову, її вміст не очищується.", p.display()));
    }
    let runs = quarantine::runs(None);
    if !runs.is_empty() && !quarantine::denied() {
        println!("{}", tf!("В карантине с прошлых чисток: {} (запусков: {}). Это место занято; вернуть файлы или удалить их навсегда: rs-du --undo.", "In quarantine from earlier cleanings: {} (runs: {}). That space is taken; restore the files or delete them for good: rs-du --undo.", ja: "以前のクリーンアップの隔離: {} (実行回数: {})。この容量は使用中です。復元または完全削除: rs-du --undo。", pt: "Em quarentena de limpezas anteriores: {} (execuções: {}). Esse espaço está ocupado; restaure ou exclua de vez: rs-du --undo.", zh: "以前清理留在隔离区的：{}（次数：{}）。这部分空间仍被占用；恢复或永久删除：rs-du --undo。", es: "En cuarentena de limpiezas anteriores: {} (ejecuciones: {}). Ese espacio está ocupado; restaura o elimina para siempre: rs-du --undo.", de: "In Quarantäne von früheren Bereinigungen: {} (Läufe: {}). Der Platz ist belegt; wiederherstellen oder endgültig löschen: rs-du --undo.", fr: "En quarantaine depuis les nettoyages précédents : {} (exécutions : {}). Cet espace est occupé ; restaurer ou supprimer définitivement : rs-du --undo.", tr: "Önceki temizliklerden karantinada: {} (çalıştırma: {}). Bu alan dolu; geri yüklemek ya da kalıcı silmek için: rs-du --undo.", tw: "先前清理留在隔離區的：{}（次數：{}）。這部分空間仍被佔用；還原或永久刪除：rs-du --undo。", uk: "У карантині з минулих чисток: {} (запусків: {}). Це місце зайняте; повернути файли або видалити їх назавжди: rs-du --undo.", human(runs.iter().map(|r| r.bytes()).sum()), runs.len()));
    }
    let c = vt();
    let (rst, col) = (if c { "\x1b[0m" } else { "" }, |r: Risk| if !c { "" } else { match r { Risk::Safe => "\x1b[32m", Risk::Rebuild => "\x1b[33m", Risk::Ask => "\x1b[31m" } });
    let mut last = None;
    for (n, i) in items.iter().enumerate() {
        if last != Some(i.risk) {
            last = Some(i.risk);
            println!("\n{}{}{rst}", col(i.risk), match i.risk {
                Risk::Safe => t!("БЕЗОПАСНО: Windows и программы создадут это заново сами", "SAFE: Windows and programs recreate this on their own", ja: "安全: Windows とプログラムが自動的に再作成します", pt: "SEGURO: o Windows e os programas recriam isso sozinhos", zh: "安全：Windows 和程序会自行重新创建", es: "SEGURO: Windows y los programas lo vuelven a crear solos", de: "SICHER: Windows und Programme erstellen dies selbst neu", fr: "SANS RISQUE : Windows et les programmes les recréent automatiquement", tr: "GÜVENLİ: Windows ve programlar kendileri yeniden oluşturur", tw: "安全：Windows 與程式會自行重新建立", uk: "БЕЗПЕЧНО: Windows і програми створять це заново самі"),
                Risk::Rebuild => t!("МОЖНО УДАЛИТЬ: пересоздастся, но первое время может работать чуть медленнее", "CAN BE DELETED: it is recreated, but may run a little slower for a while", ja: "削除可能: 再作成されますが、しばらく動作が少し遅くなることがあります", pt: "PODE EXCLUIR: é recriado, mas pode ficar um pouco mais lento por um tempo", zh: "可以删除：会自动重建，但可能暂时运行稍慢", es: "SE PUEDE ELIMINAR: se vuelve a crear, pero puede ir un poco más lento durante un tiempo", de: "KANN GELÖSCHT WERDEN: wird neu erstellt, kann aber eine Weile etwas langsamer laufen", fr: "SUPPRIMABLE : l’élément est recréé, mais le système peut être un peu plus lent pendant un moment", tr: "SİLİNEBİLİR: yeniden oluşturulur ama bir süre yavaş çalışabilir", tw: "可刪除：會自動重建，但短時間內執行可能稍微變慢", uk: "МОЖНА ВИДАЛИТИ: створиться знову, але спершу може працювати трохи повільніше"),
                Risk::Ask => t!("ТОЛЬКО ПО ВАШЕМУ ВЫБОРУ: проверьте, что это вам не нужно", "YOUR CHOICE ONLY: make sure you do not need this", ja: "ご自身で判断: 不要かどうか確認してください", pt: "SÓ VOCÊ DECIDE: confirme que você não precisa disso", zh: "仅由你决定：请确认你不需要此项", es: "SOLO SI TÚ LO DECIDES: asegúrate de que no lo necesitas", de: "NUR NACH IHRER WAHL: Stellen Sie sicher, dass Sie das nicht brauchen", fr: "À VOUS DE DÉCIDER : vérifiez que vous n’en avez pas besoin", tr: "YALNIZCA SENİN KARARIN: buna gerçekten ihtiyacın olmadığından emin ol", tw: "自行決定：請確認您不再需要此項目", uk: "ЛИШЕ НА ВАШ РОЗСУД: переконайтеся, що це вам не потрібно"),
            });
        }
        let fate = match i.how { How::Components | How::Hibernation => String::new(), _ if i.undo => restorable(), _ => t!(" Удалится навсегда.", " It is deleted permanently.", ja: "完全に削除されます。", pt: " É excluído permanentemente.", zh: " 将永久删除。", es: " Se elimina de forma permanente.", de: " Es wird dauerhaft gelöscht.", fr: " Il est SUPPRIMÉ DÉFINITIVEMENT.", tr: " Kalıcı olarak silinir.", tw: " 將永久刪除。", uk: " Буде видалено назавжди.").into() };
        println!("{:>3}. {:>9}  {}\n{:>16}{}{fate}", n + 1, if i.how == How::Components { "?".into() } else { human(i.bytes) }, i.label, "", i.note);
    }
    let safe = items.iter().zip(sel).filter(|(_, s)| **s).map(|(i, _)| i.bytes).sum();
    let all = items.iter().map(|i| i.bytes).sum();
    println!("{}", tf!("\nМожно освободить: {} безопасно, {} всего ({} мест)", "\nYou can free: {} safely, {} in total ({} places)", ja: "\n解放できる容量: 安全なもの {}、合計 {} ({} 件)", pt: "\nVocê pode liberar: {} com segurança, {} no total ({} locais)", zh: "\n可以安全释放：{}，总计 {}（{} 处）", es: "\nPuedes liberar: {} de forma segura, {} en total ({} lugares)", de: "\nSie können {} sicher freigeben, insgesamt {} ({} Orte)", fr: "\nEspace récupérable : {} sans risque, {} au total ({} emplacements)", tr: "\nGüvenle açılabilecek alan: {}. Toplam: {} ({} konum)", tw: "\n可安全釋放：{}，總計 {}（{} 處）", uk: "\nМожна звільнити: {} безпечно, {} усього ({} місць)", human(safe), human(all), items.len()));
}

/// What the chosen items will do to the disk, in two sums.
pub(super) fn plan(chosen: &[&Item]) -> String {
    let sum = |undo: bool| human(chosen.iter().filter(|i| i.undo == undo).map(|i| i.bytes).sum());
    tf!("\nУдалится навсегда: {}. Уйдёт в карантин на {} дн.: {} (место пока останется занятым).", "\nDeleted for good: {}. To quarantine for {} days: {} (that space stays taken for now).", ja: "\n完全に削除: {}。{} 日間隔離: {} (その間は容量を使用します)。", pt: "\nExcluído para sempre: {}. Para a quarentena por {} dias: {} (esse espaço continua ocupado por enquanto).", zh: "\n永久删除：{}。隔离 {} 天：{}（空间暂时仍被占用）。", es: "\nSe elimina para siempre: {}. A la cuarentena durante {} días: {} (ese espacio sigue ocupado por ahora).", de: "\nEndgültig gelöscht: {}. In Quarantäne für {} Tage: {} (dieser Platz bleibt vorerst belegt).", fr: "\nSupprimé définitivement : {}. En quarantaine pour {} jours : {} (cet espace reste occupé pour l’instant).", tr: "\nKalıcı silinecek: {}. {} gün karantinaya: {} (bu alan şimdilik dolu kalır).", tw: "\n永久刪除：{}。隔離 {} 天：{}（空間暫時仍被佔用）。", uk: "\nВидалиться назавжди: {}. Піде в карантин на {} дн.: {} (місце поки залишиться зайнятим).", sum(false), keep_days(), sum(true))
}

/// The files and folders of an item, the biggest first, at most `max` of them.
pub(super) fn paths(i: &Item, max: usize) {
    println!("\n{}", i.label);
    let mut v: Vec<&(PathBuf, u64)> = i.entries.iter().collect();
    v.sort_by_key(|e| Reverse(e.1));
    for (p, size) in v.iter().take(max) { println!("{:>10}  {}", human(*size), p.display()); }
    if v.is_empty() { for p in &i.paths { println!("{:>10}  {}", "", p.display()); } }
    more(v.len(), max, "rs-du --clean --paths");
}

pub(super) fn more(count: usize, max: usize, all: &str) {
    if count > max { println!("{}", tf!("…и ещё {}. Полный список: {all}", "…and {} more. The full list: {all}", ja: "…ほか {} 件。全一覧: {all}", pt: "…e mais {}. Lista completa: {all}", zh: "…另有 {} 项。完整列表：{all}", es: "…y {} más. Lista completa: {all}", de: "…und {} weitere. Vollständige Liste: {all}", fr: "…et {} de plus. Liste complète : {all}", tr: "…ve {} tane daha. Tam liste: {all}", tw: "…另有 {} 項。完整清單：{all}", uk: "…і ще {}. Повний список: {all}", count - max)); }
}

/// `%LOCALAPPDATA%\rs-du\clean-log.txt`: `what TAB bytes TAB path` for everything the last cleaning touched. The one before is
/// kept as clean-log.1.txt.
pub(super) struct Log(Option<fs::File>);

impl Log {
    pub(super) fn path() -> PathBuf { winrust_common::folders::known(&FOLDERID_LocalAppData).unwrap_or_default().join(r"rs-du\clean-log.txt") }

    pub(super) fn new() -> Log {
        if !winrust_common::records::remember("clean-log") { return Log(None) }
        let p = Log::path();
        let Some(dir) = p.parent().filter(|d| d.is_absolute()) else { return Log(None) };
        let Some(_held) = files::Held::make(dir) else { return Log(None) };
        // renamed away first and then created: a link somebody put there under the name is never written through
        let _ = fs::rename(&p, dir.join("clean-log.1.txt"));
        Log(fs::OpenOptions::new().write(true).create_new(true).open(&p).ok())
    }

    pub(super) fn add(&mut self, what: &str, bytes: u64, p: &Path) {
        if let Some(f) = &mut self.0 { let _ = writeln!(f, "{what}\t{bytes}\t{}", p.display()); }
    }
}

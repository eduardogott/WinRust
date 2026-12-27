//! The notification: which drive, what about it, and what to do.
use super::compare::{Finding, Kind, Reading};
use crate::health::{report, verdict::Level};
use winrust_common::{t, tf};

pub fn title() -> &'static str {
    t!("Предупреждение о диске", "Drive warning", ja: "ドライブの警告", pt: "Aviso sobre o disco", zh: "磁盘警告", es: "Aviso sobre el disco", de: "Laufwerkswarnung", fr: "Alerte disque", tw: "磁碟警告", uk: "Попередження про диск")
}

fn what(f: Finding, r: &Reading) -> String {
    match f.kind {
        Kind::Critical => t!("диск сам сообщает о неисправности.", "the drive itself reports a fault.", pt: "o próprio disco informa uma falha.", es: "la propia unidad avisa de un fallo.", de: "das Laufwerk meldet selbst einen Fehler.", fr: "le disque signale lui-même une panne.", tw: "磁碟自身回報故障。", uk: "диск сам повідомляє про несправність.").into(),
        Kind::Pending => t!("часть данных перестала читаться.", "some data can no longer be read.", pt: "alguns dados já não podem ser lidos.", es: "parte de los datos ya no se puede leer.", de: "einige Daten sind nicht mehr lesbar.", fr: "certaines données ne sont plus lisibles.", tw: "部分資料已無法讀取。", uk: "частина даних перестала читатися.").into(),
        Kind::Uncorrectable => t!("появились невосстановимые сектора.", "new sectors are lost for good.", pt: "há novos setores perdidos.", es: "hay nuevos sectores perdidos.", de: "neue Sektoren sind endgültig verloren.", fr: "de nouveaux secteurs sont perdus.", tw: "出現新的無法修復磁區。", uk: "з’явилися невідновні сектори.").into(),
        Kind::Media => t!("новые ошибки носителя.", "new media errors.", pt: "novos erros de mídia.", es: "nuevos errores del medio.", de: "neue Medienfehler.", fr: "nouvelles erreurs de support.", tw: "出現新的媒體錯誤。", uk: "нові помилки носія.").into(),
        Kind::Spare => t!("кончаются запасные блоки.", "it is running out of spare blocks.", pt: "os blocos reserva estão acabando.", es: "se están agotando los bloques de reserva.", de: "die Reserveblöcke gehen aus.", fr: "les blocs de réserve s’épuisent.", tw: "備用區塊即將用盡。", uk: "закінчуються запасні блоки.").into(),
        Kind::Reallocated => t!("появились новые плохие сектора.", "new bad sectors were replaced by spares.", pt: "novos setores defeituosos foram realocados.", es: "se han reasignado nuevos sectores defectuosos.", de: "neue defekte Sektoren wurden ersetzt.", fr: "de nouveaux secteurs défectueux ont été remplacés.", tw: "出現新的壞磁區並已重新配置。", uk: "з’явилися нові погані сектори.").into(),
        Kind::Wear => tf!("израсходовано {0}% ресурса записи.", "{0}% of its write life is used.", pt: "{0}% da vida útil de escrita foi usada.", es: "se ha usado el {0} % de su vida de escritura.", de: "{0} % der Schreibleistung sind verbraucht.", fr: "{0} % de son endurance est utilisée.", tw: "寫入壽命已使用 {0}%。", uk: "витрачено {0}% ресурсу запису.", r.wear),
        Kind::Status => tf!("состояние теперь «{0}».", "its health is now \"{0}\".", pt: "a saúde agora é \"{0}\".", es: "su estado es ahora «{0}».", de: "Zustand jetzt „{0}“.", fr: "son état est maintenant « {0} ».", tw: "健康狀態變為「{0}」。", uk: "стан тепер «{0}».", report::level_text(r.level)),
        Kind::Hot => tf!("горячее своего предела ({0} °C).", "hotter than its limit ({0} °C).", pt: "mais quente que o limite ({0} °C).", es: "más caliente que su límite ({0} °C).", de: "heißer als erlaubt ({0} °C).", fr: "plus chaud que sa limite ({0} °C).", tw: "溫度超過上限（{0} °C）。", uk: "гарячіший за свою межу ({0} °C).", r.hot.map_or(0, |h| h.0)),
    }
}

fn advice(news: &[(String, Vec<Finding>, Reading)]) -> &'static str {
    let grave = news.iter().any(|(_, f, r)| r.level == Level::Replace || f.iter().any(|f| matches!(f.kind, Kind::Critical | Kind::Pending | Kind::Uncorrectable | Kind::Media | Kind::Spare) || f.kind == Kind::Wear && f.value >= 100));
    if grave {
        t!("Скопируйте важные файлы на другой диск сейчас.", "Copy your important files to another drive now.", pt: "Copie agora seus arquivos importantes para outro disco.", es: "Copie ahora sus archivos importantes a otra unidad.", de: "Kopieren Sie wichtige Dateien jetzt auf ein anderes Laufwerk.", fr: "Copiez vite vos fichiers importants sur un autre disque.", tw: "請立即將重要檔案複製到其他磁碟。", uk: "Скопіюйте важливі файли на інший диск зараз.")
    } else if news.iter().all(|(_, f, _)| f.iter().all(|f| f.kind == Kind::Hot)) {
        t!("Проверьте охлаждение и держите копию файлов.", "Check the cooling and keep a copy of your files.", pt: "Verifique a ventilação e mantenha cópia dos arquivos.", es: "Revise la refrigeración y tenga copia de sus archivos.", de: "Kühlung prüfen und Dateien gesichert halten.", fr: "Vérifiez le refroidissement et gardez une copie de vos fichiers.", tw: "請檢查散熱並保留檔案備份。", uk: "Перевірте охолодження й тримайте копію файлів.")
    } else {
        t!("Сделайте копию важных файлов.", "Keep a copy of your important files.", pt: "Faça uma cópia dos seus arquivos importantes.", es: "Haga una copia de sus archivos importantes.", de: "Sichern Sie wichtige Dateien.", fr: "Gardez une copie de vos fichiers importants.", tw: "請備份重要檔案。", uk: "Зробіть копію важливих файлів.")
    }
}

/// Short: the card has four lines. The heaviest finding of the first drive, and how many more drives there are.
pub fn body(news: &[(String, Vec<Finding>, Reading)]) -> String {
    let Some((model, found, reading)) = news.first() else { return String::new() };
    let name: String = model.chars().filter(|c| !c.is_control()).take(40).collect();
    let first = found.first().map(|&f| what(f, reading)).unwrap_or_default();
    let more = news.len() - 1;
    let more = if more > 0 { tf!(" И ещё дисков: {more}.", " And {more} more drive(s).", pt: " E mais {more} disco(s).", es: " Y {more} unidad(es) más.", de: " Und {more} weitere(s) Laufwerk(e).", fr: " Et {more} autre(s) disque(s).", tw: " 另有 {more} 個磁碟。", uk: " І ще дисків: {more}.") } else { String::new() };
    format!("{name}: {first} {}{more}", advice(news))
}

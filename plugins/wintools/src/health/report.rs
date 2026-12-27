//! The words for a drive: its verdict, the reasons, and the lines of the details.
use super::read::{Drive, Health, Missing, bus_name};
use super::verdict::{self, Level, Why};
use winrust_common::{t, tf};

pub fn level_text(l: Level) -> &'static str {
    match l {
        Level::Good => t!("Хорошо", "Good", tw: "良好", uk: "Добре", es: "Bueno", pt: "Bom", de: "Gut", fr: "Bon"),
        Level::Watch => t!("Присмотреть", "Watch", tw: "需留意", uk: "Стежити", es: "Vigilar", pt: "Observar", de: "Beobachten", fr: "À surveiller"),
        Level::Replace => t!("Скоро заменить", "Replace soon", tw: "建議盡快更換", uk: "Скоро замінити", es: "Sustituir pronto", pt: "Trocar em breve", de: "Bald ersetzen", fr: "À remplacer bientôt"),
        Level::Unknown => t!("Неизвестно", "Unknown", tw: "未知", uk: "Невідомо", es: "Desconocido", pt: "Desconhecido", de: "Unbekannt", fr: "Inconnu"),
    }
}

pub fn why_text(w: Why) -> String {
    match w {
        Why::SpareLow(n) => tf!("Запасных блоков мало: {}%.", "Few spare blocks are left: {}%.", tw: "備用區塊不足：{}%。", uk: "Запасних блоків мало: {}%.", es: "Quedan pocos bloques de reserva: {} %.", pt: "Restam poucos blocos reserva: {}%.", de: "Nur noch wenige Reserveblöcke: {} %.", fr: "Peu de blocs de réserve : {} %.", n),
        Why::Unreliable => t!("Накопитель сам сообщает, что стал ненадёжным.", "The drive itself reports that it is no longer reliable.", tw: "磁碟自身回報已不可靠。", uk: "Накопичувач сам повідомляє, що став ненадійним.", es: "La propia unidad avisa de que ya no es fiable.", pt: "O próprio disco informa que não é mais confiável.", de: "Das Laufwerk meldet selbst, dass es unzuverlässig ist.", fr: "Le disque signale lui-même qu’il n’est plus fiable.").into(),
        Why::ReadOnly => t!("Накопитель перешёл в режим «только чтение».", "The drive has switched itself to read only.", tw: "磁碟已自行切換為唯讀。", uk: "Накопичувач перейшов у режим «лише читання».", es: "La unidad ha pasado a solo lectura.", pt: "O disco passou a somente leitura.", de: "Das Laufwerk hat auf Nur-Lesen umgeschaltet.", fr: "Le disque est passé en lecture seule.").into(),
        Why::BackupFailed => t!("Резервное питание кэша неисправно.", "The backup power of its cache has failed.", tw: "快取的備援電源故障。", uk: "Резервне живлення кешу несправне.", es: "Falló la alimentación de respaldo de la caché.", pt: "A energia reserva do cache falhou.", de: "Die Pufferstromversorgung des Caches ist defekt.", fr: "L’alimentation de secours du cache est en panne.").into(),
        Why::TooHot => t!("Накопитель сообщает о перегреве.", "The drive reports that it is too hot.", tw: "磁碟回報溫度過高。", uk: "Накопичувач повідомляє про перегрів.", es: "La unidad avisa de sobrecalentamiento.", pt: "O disco informa superaquecimento.", de: "Das Laufwerk meldet Überhitzung.", fr: "Le disque signale une surchauffe.").into(),
        Why::WornOut(n) => tf!("Расчётный ресурс записи исчерпан: {}%.", "The rated write endurance is used up: {}%.", tw: "額定寫入壽命已耗盡：{}%。", uk: "Розрахунковий ресурс запису вичерпано: {}%.", es: "La vida de escritura prevista está agotada: {} %.", pt: "A vida útil de escrita prevista acabou: {}%.", de: "Die vorgesehene Schreibleistung ist aufgebraucht: {} %.", fr: "L’endurance prévue est épuisée : {} %.", n),
        Why::Wearing(n) => tf!("Израсходовано {}% ресурса записи.", "{}% of the write endurance is used.", tw: "寫入壽命已使用 {}%。", uk: "Витрачено {}% ресурсу запису.", es: "Se ha usado el {} % de la vida de escritura.", pt: "{}% da vida útil de escrita foi usada.", de: "{} % der Schreibleistung sind verbraucht.", fr: "{} % de l’endurance est utilisée.", n),
        Why::MediaErrors(n) => tf!("Ошибки носителя (данные не прочитались): {}.", "Media errors (data could not be read): {}.", tw: "媒體錯誤（資料讀取失敗）：{}。", uk: "Помилки носія (дані не прочиталися): {}.", es: "Errores del medio (datos ilegibles): {}.", pt: "Erros de mídia (dados ilegíveis): {}.", de: "Medienfehler (Daten nicht lesbar): {}.", fr: "Erreurs de support (données illisibles) : {}.", n),
        Why::Failed(id) => tf!("Атрибут {:02X} ниже порога изготовителя.", "Attribute {:02X} is past the maker's limit.", tw: "屬性 {:02X} 已超出廠商門檻。", uk: "Атрибут {:02X} за порогом виробника.", es: "El atributo {:02X} supera el límite del fabricante.", pt: "O atributo {:02X} passou do limite do fabricante.", de: "Attribut {:02X} hat die Grenze des Herstellers erreicht.", fr: "L’attribut {:02X} dépasse la limite du fabricant.", id),
        Why::Reallocated(n) => tf!("Переназначено плохих секторов: {}.", "Bad sectors replaced by spares: {}.", tw: "已重新配置的壞磁區：{}。", uk: "Перепризначено поганих секторів: {}.", es: "Sectores defectuosos reasignados: {}.", pt: "Setores defeituosos realocados: {}.", de: "Ersetzte defekte Sektoren: {}.", fr: "Secteurs défectueux remplacés : {}.", n),
        Why::Pending(n) => tf!("Секторы, которые не читаются и ждут замены: {}.", "Sectors that do not read and wait to be replaced: {}.", tw: "無法讀取、等待重新配置的磁區：{}。", uk: "Сектори, що не читаються й чекають заміни: {}.", es: "Sectores ilegibles pendientes de reasignar: {}.", pt: "Setores ilegíveis aguardando realocação: {}.", de: "Nicht lesbare Sektoren, die auf Ersatz warten: {}.", fr: "Secteurs illisibles en attente de remplacement : {}.", n),
        Why::Uncorrectable(n) => tf!("Секторы, которые не удалось восстановить: {}.", "Sectors that could not be recovered: {}.", tw: "無法修復的磁區：{}。", uk: "Сектори, які не вдалося відновити: {}.", es: "Sectores irrecuperables: {}.", pt: "Setores irrecuperáveis: {}.", de: "Nicht wiederherstellbare Sektoren: {}.", fr: "Secteurs irrécupérables : {}.", n),
        Why::Reported(n) => tf!("Неисправимые ошибки, переданные системе: {}.", "Uncorrectable errors reported to the system: {}.", tw: "回報給系統的無法修正錯誤：{}。", uk: "Невиправні помилки, передані системі: {}.", es: "Errores incorregibles comunicados al sistema: {}.", pt: "Erros incorrigíveis informados ao sistema: {}.", de: "An das System gemeldete unkorrigierbare Fehler: {}.", fr: "Erreurs non corrigibles signalées au système : {}.", n),
        Why::EndToEnd(n) => tf!("Ошибки проверки данных внутри накопителя: {}.", "Data check errors inside the drive: {}.", tw: "磁碟內部資料校驗錯誤：{}。", uk: "Помилки перевірки даних усередині накопичувача: {}.", es: "Errores de comprobación de datos dentro de la unidad: {}.", pt: "Erros de verificação de dados dentro do disco: {}.", de: "Prüffehler im Datenweg des Laufwerks: {}.", fr: "Erreurs de contrôle des données dans le disque : {}.", n),
        Why::Cable(n) => tf!("Ошибки передачи по кабелю: {}. Проверьте кабель и разъём.", "Errors on the cable: {}. Check the cable and its plug.", tw: "傳輸線錯誤：{}。請檢查線材與接頭。", uk: "Помилки передачі кабелем: {}. Перевірте кабель і роз'єм.", es: "Errores de cable: {}. Revise el cable y el conector.", pt: "Erros no cabo: {}. Verifique o cabo e o conector.", de: "Übertragungsfehler am Kabel: {}. Kabel und Stecker prüfen.", fr: "Erreurs de câble : {}. Vérifiez le câble et sa prise.", n),
        Why::Hot(c) => tf!("Горячий: {} °C.", "Hot: {} °C.", tw: "溫度偏高：{} °C。", uk: "Гарячий: {} °C.", es: "Caliente: {} °C.", pt: "Quente: {} °C.", de: "Heiß: {} °C.", fr: "Chaud : {} °C.", c),
    }
}

fn missing_text(m: Missing) -> String {
    match m {
        Missing::Rights => t!("Данные о здоровье даются только администратору (кнопка со щитом).", "Health data is given to an administrator only (the shield button).", tw: "健康資料僅提供給系統管理員（盾牌按鈕）。", uk: "Дані про здоров'я видаються лише адміністратору (кнопка зі щитом).", es: "Los datos de salud solo se dan a un administrador (botón del escudo).", pt: "Os dados de saúde só são dados a um administrador (botão do escudo).", de: "Zustandsdaten gibt es nur für Administratoren (Schild-Knopf).", fr: "Les données de santé sont réservées à un administrateur (bouton bouclier).").into(),
        Missing::Bus => t!("Это подключение (USB-переходник, RAID) не передаёт данные о здоровье так, как их тут читают.", "This connection (USB adapter, RAID) does not pass health data on in a way read here.", tw: "此連接方式（USB 轉接器、RAID）不以此工具支援的方式傳回健康資料。", uk: "Це підключення (USB-перехідник, RAID) не передає дані про здоров'я так, як їх тут читають.", es: "Esta conexión (adaptador USB, RAID) no transmite los datos de salud de una forma que aquí se lea.", pt: "Esta conexão (adaptador USB, RAID) não repassa os dados de saúde de um modo lido aqui.", de: "Diese Verbindung (USB-Adapter, RAID) reicht Zustandsdaten nicht so durch, wie sie hier gelesen werden.", fr: "Cette connexion (adaptateur USB, RAID) ne transmet pas les données de santé d’une façon lue ici.").into(),
        Missing::Failed(code) => tf!("Накопитель не отдал данные о здоровье: {}", "The drive did not give its health data: {}", tw: "磁碟未提供健康資料：{}", uk: "Накопичувач не віддав дані про здоров'я: {}", es: "La unidad no entregó sus datos de salud: {}", pt: "O disco não entregou os dados de saúde: {}", de: "Das Laufwerk lieferte keine Zustandsdaten: {}", fr: "Le disque n’a pas fourni ses données de santé : {}", std::io::Error::from_raw_os_error(code as i32)),
    }
}

pub fn assess(d: &Drive) -> (Level, Vec<String>) {
    let spinning = d.spinning == Some(true);
    let found = match &d.health {
        Health::Nvme(n) => verdict::nvme(n),
        Health::Ata(list) => verdict::ata(list),
        Health::None(m) => return (Level::Unknown, vec![missing_text(*m)]),
    };
    let celsius = temperature(d);
    let (level, why) = verdict::with_temperature(found, celsius, spinning);
    (level, why.into_iter().map(why_text).collect())
}

pub fn temperature(d: &Drive) -> Option<i32> {
    d.temperature.or_else(|| match &d.health {
        Health::Nvme(n) => n.temperature,
        Health::Ata(list) => list.iter().find(|a| a.id == 0xC2).map(|a| (a.raw & 0xFF) as i32).filter(|t| (1..=120).contains(t)),
        Health::None(_) => None,
    })
}

/// "1.8 TB": decimal units, as drives are sold.
pub fn size_text(bytes: u128) -> String {
    let mut n = bytes as f64;
    let mut unit = 0;
    while n >= 1000.0 && unit < 5 {
        n /= 1000.0;
        unit += 1;
    }
    format!("{n:.*} {}", if unit == 0 || n >= 100.0 { 0 } else { 1 }, ["B", "KB", "MB", "GB", "TB", "PB"][unit])
}

/// (name, value) lines of the details. `serial`: whether the number is shown.
pub fn rows(d: &Drive, serial: bool) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = vec![];
    let mut put = |name: &str, value: String| rows.push((name.to_string(), value));
    let (level, why) = assess(d);
    put(t!("Здоровье", "Health", tw: "健康狀態", uk: "Здоров'я", es: "Salud", pt: "Saúde", de: "Zustand", fr: "Santé"), level_text(level).into());
    for w in why {
        put("", w);
    }
    let none = t!("нет данных", "not available", tw: "無資料", uk: "немає даних", es: "no disponible", pt: "indisponível", de: "nicht verfügbar", fr: "non disponible");
    put(t!("Температура", "Temperature", tw: "溫度", uk: "Температура", es: "Temperatura", pt: "Temperatura", de: "Temperatur", fr: "Température"), temperature(d).map_or_else(|| none.into(), |c| format!("{c} °C")));
    put(t!("Объём", "Size", tw: "容量", uk: "Обсяг", es: "Tamaño", pt: "Tamanho", de: "Größe", fr: "Taille"), d.bytes.map_or_else(|| none.into(), |b| size_text(b as u128)));
    let kind = match d.spinning {
        Some(true) => "HDD, ",
        Some(false) => "SSD, ",
        None => "",
    };
    put(t!("Подключение", "Connection", tw: "連接方式", uk: "Підключення", es: "Conexión", pt: "Conexão", de: "Anschluss", fr: "Connexion"), format!("{kind}{}", bus_name(d.about.bus)));
    let or_none = |s: &str| if s.is_empty() { none.to_string() } else { s.to_string() };
    put(t!("Прошивка", "Firmware", tw: "韌體", uk: "Прошивка", es: "Firmware", pt: "Firmware", de: "Firmware", fr: "Micrologiciel"), or_none(&d.about.firmware));
    let hidden = t!("•••••• (щёлкните, чтобы показать)", "•••••• (click to show)", tw: "••••••（點一下顯示）", uk: "•••••• (клацніть, щоб показати)", es: "•••••• (clic para ver)", pt: "•••••• (clique para ver)", de: "•••••• (zum Anzeigen klicken)", fr: "•••••• (cliquez pour afficher)");
    put(serial_label(), if d.about.serial.is_empty() || serial { or_none(&d.about.serial) } else { hidden.into() });
    let written = t!("Записано", "Written", tw: "已寫入", uk: "Записано", es: "Escrito", pt: "Escrito", de: "Geschrieben", fr: "Écrit");
    let read = t!("Прочитано", "Read", tw: "已讀取", uk: "Прочитано", es: "Leído", pt: "Lido", de: "Gelesen", fr: "Lu");
    let hours = t!("Часов работы", "Power-on hours", tw: "通電時數", uk: "Годин роботи", es: "Horas encendida", pt: "Horas ligado", de: "Betriebsstunden", fr: "Heures de fonctionnement");
    let cycles = t!("Включений", "Power cycles", tw: "通電次數", uk: "Увімкнень", es: "Encendidos", pt: "Ciclos de energia", de: "Einschaltungen", fr: "Mises sous tension");
    let sudden = t!("Отключений без предупреждения", "Unsafe shutdowns", tw: "不安全關機次數", uk: "Раптових вимкнень", es: "Apagados bruscos", pt: "Desligamentos inseguros", de: "Unsichere Abschaltungen", fr: "Arrêts brutaux");
    let wear = t!("Ресурс израсходован", "Wear used", tw: "已耗損", uk: "Ресурс витрачено", es: "Desgaste", pt: "Desgaste", de: "Abnutzung", fr: "Usure");
    match &d.health {
        Health::Nvme(n) => {
            put(wear, format!("{}%", n.used));
            put(t!("Запасные блоки", "Spare blocks", tw: "備用區塊", uk: "Запасні блоки", es: "Bloques de reserva", pt: "Blocos reserva", de: "Reserveblöcke", fr: "Blocs de réserve"), tf!("{}% (порог {}%)", "{}% (limit {}%)", tw: "{}%（門檻 {}%）", uk: "{}% (поріг {}%)", es: "{} % (límite {} %)", pt: "{}% (limite {}%)", de: "{} % (Grenze {} %)", fr: "{} % (limite {} %)", n.spare, n.spare_threshold));
            put(written, size_text(n.written_bytes));
            put(read, size_text(n.read_bytes));
            put(hours, n.power_on_hours.to_string());
            put(cycles, n.power_cycles.to_string());
            put(sudden, n.unsafe_shutdowns.to_string());
            put(t!("Ошибки носителя", "Media errors", tw: "媒體錯誤", uk: "Помилки носія", es: "Errores del medio", pt: "Erros de mídia", de: "Medienfehler", fr: "Erreurs de support"), n.media_errors.to_string());
        }
        Health::Ata(list) => {
            let count = |ids: &[u8]| ids.iter().find_map(|id| list.iter().find(|a| a.id == *id)).map_or_else(|| none.to_string(), |a| a.count().to_string());
            put(wear, verdict::ata_wear(list).map_or_else(|| none.into(), |(used, id)| format!("{used}% ({id:02X})")));
            // the unit of the written and read counters differs from maker to maker: shown raw in the table only
            put(hours, count(&[0x09]));
            put(cycles, count(&[0x0C]));
            put(sudden, count(&[0xC0, 0xAE]));
        }
        Health::None(_) => {}
    }
    rows
}

pub fn serial_label() -> &'static str {
    t!("Серийный номер", "Serial number", tw: "序號", uk: "Серійний номер", es: "Número de serie", pt: "Número de série", de: "Seriennummer", fr: "Numéro de série")
}

/// The usual name of a SMART attribute.
pub fn attribute_name(id: u8) -> &'static str {
    match id {
        0x01 => "Read error rate",
        0x02 => "Throughput performance",
        0x03 => "Spin-up time",
        0x04 => "Start/stop count",
        0x05 => "Reallocated sectors",
        0x07 => "Seek error rate",
        0x09 => "Power-on hours",
        0x0A => "Spin retry count",
        0x0C => "Power cycles",
        0xA9 | 0xE7 => "SSD life left",
        0xAB => "Program fail count",
        0xAC => "Erase fail count",
        0xAE => "Unexpected power loss",
        0xB1 => "Wear leveling count",
        0xB8 => "End-to-end errors",
        0xBB => "Reported uncorrectable",
        0xBC => "Command timeouts",
        0xBE => "Airflow temperature",
        0xC0 => "Power-off retract count",
        0xC1 => "Load cycle count",
        0xC2 => "Temperature",
        0xC4 => "Reallocation events",
        0xC5 => "Pending sectors",
        0xC6 => "Uncorrectable sectors",
        0xC7 => "Interface CRC errors",
        0xF1 => "Total LBAs written",
        0xF2 => "Total LBAs read",
        _ => "—",
    }
}

/// What the critical ones mean, in words.
pub fn attribute_meaning(id: u8) -> &'static str {
    match id {
        0x05 => t!("Плохие секторы, заменённые запасными. Рост — плохой знак.", "Bad sectors swapped for spares. A growing number is a bad sign.", tw: "壞磁區已換成備用磁區。數字增加代表不妙。", uk: "Погані сектори, замінені запасними. Зростання — поганий знак.", es: "Sectores malos sustituidos. Si crece, mala señal.", pt: "Setores ruins trocados. Se cresce, é mau sinal.", de: "Defekte Sektoren, durch Reserve ersetzt. Zunahme ist schlecht.", fr: "Secteurs défectueux remplacés. Une hausse est mauvais signe."),
        0xC5 => t!("Секторы, которые сейчас не читаются.", "Sectors that cannot be read at the moment.", tw: "目前無法讀取的磁區。", uk: "Сектори, що зараз не читаються.", es: "Sectores que ahora no se pueden leer.", pt: "Setores que não podem ser lidos agora.", de: "Derzeit nicht lesbare Sektoren.", fr: "Secteurs actuellement illisibles."),
        0xC6 => t!("Секторы, потерянные окончательно.", "Sectors lost for good.", tw: "永久損壞的磁區。", uk: "Сектори, втрачені остаточно.", es: "Sectores perdidos para siempre.", pt: "Setores perdidos de vez.", de: "Endgültig verlorene Sektoren.", fr: "Secteurs définitivement perdus."),
        0xBB => t!("Ошибки, которые накопитель не смог исправить.", "Errors the drive could not correct.", tw: "磁碟無法修正的錯誤。", uk: "Помилки, які накопичувач не зміг виправити.", es: "Errores que la unidad no pudo corregir.", pt: "Erros que o disco não corrigiu.", de: "Fehler, die das Laufwerk nicht beheben konnte.", fr: "Erreurs que le disque n’a pas pu corriger."),
        0xB8 => t!("Данные исказились внутри накопителя.", "Data got corrupted inside the drive.", tw: "資料在磁碟內部損毀。", uk: "Дані спотворилися всередині накопичувача.", es: "Datos corrompidos dentro de la unidad.", pt: "Dados corrompidos dentro do disco.", de: "Daten wurden im Laufwerk verfälscht.", fr: "Données corrompues à l’intérieur du disque."),
        0xC7 => t!("Сбои передачи: обычно кабель или разъём.", "Transfer faults: usually the cable or the plug.", tw: "傳輸錯誤：通常是線材或接頭。", uk: "Збої передачі: зазвичай кабель або роз'єм.", es: "Fallos de transferencia: suele ser el cable.", pt: "Falhas de transferência: em geral o cabo.", de: "Übertragungsfehler: meist Kabel oder Stecker.", fr: "Erreurs de transfert : souvent le câble."),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!([size_text(0), size_text(999), size_text(1_000_204_886_016), size_text(512_110_190_592)], ["0 B", "999 B", "1.0 TB", "512 GB"]);
        assert!(!size_text(u128::MAX).is_empty());
    }
}

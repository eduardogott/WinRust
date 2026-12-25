//! The page "Stored on this PC": what WinRust programs keep about the user (`winrust_common::records`), what is in it, how
//! large and how old it is, and what may stay. A record's row opens its details under it. The disk is read and cleared in a
//! thread; the rows show what the last look found.
mod act;
mod texts;

use crate::*;
use std::{
    cell::Cell,
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard},
    time::SystemTime,
};
pub(crate) use act::{Ask, Do, choices, choose, refresh, run, toggle};
pub(crate) use texts::title;
use texts::*;
use winrust_common::records::{self, Group, RECORDS, Record};

/// What the last look at the disk found of a record.
#[derive(Clone, Default)]
struct Size {
    files: usize,
    bytes: u64,
    changed: Option<SystemTime>,
}

#[derive(Default)]
struct State {
    sizes: HashMap<&'static str, Size>,
    /// Why a record could not be cleared, until it can.
    errors: HashMap<&'static str, String>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
thread_local! { static OPEN: Cell<Option<&'static str>> = const { Cell::new(None) } } // the record whose details show

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The switch and the limit act on the record whose details show; there is one at most.
fn open_on() -> Option<bool> {
    OPEN.get().map(records::on)
}

fn open_days() -> String {
    OPEN.get().map_or(String::new(), |id| days_text(records::keep_days(id)))
}

fn older_text() -> String {
    t!("выбрать…", "choose…", pt: "escolher…", es: "elegir…", de: "auswählen …", fr: "choisir…", tw: "選擇…", uk: "вибрати…").into()
}

pub(crate) fn rows() -> Vec<Row> {
    let s = state();
    let open = OPEN.get();
    let mut rows = vec![Row::Header(t!("Конфиденциальность", "Privacy", ja: "プライバシー", pt: "Privacidade", zh: "隐私", es: "Privacidad", de: "Datenschutz", fr: "Confidentialité", tr: "Gizlilik", tw: "隱私權", uk: "Конфіденційність").into())];
    rows.push(Row::Info(t!("Эти файлы лежат только на этом ПК: WinRust никуда их не отправляет", "These files are only on this PC: WinRust sends them nowhere", pt: "Estes arquivos estão só neste PC: o WinRust não os envia a lugar nenhum", es: "Estos archivos están solo en este PC: WinRust no los envía a ningún sitio", de: "Diese Dateien liegen nur auf diesem PC: WinRust sendet sie nirgendwohin", fr: "Ces fichiers restent sur ce PC : WinRust ne les envoie nulle part", tw: "這些檔案只存在這台電腦上：WinRust 不會傳送到任何地方", uk: "Ці файли є лише на цьому ПК: WinRust нікуди їх не надсилає").into(), String::new()));
    let total = s.sizes.values().fold((0, 0), |(n, b), z| (n + usize::from(z.files > 0), b + z.bytes));
    rows.push(Row::Info(t!("Всего", "In total", pt: "No total", es: "En total", de: "Insgesamt", fr: "Au total", tw: "總計", uk: "Усього").into(), if s.sizes.is_empty() { looking() } else { size_text(total.1) }));
    rows.push(Row::Cycle(t!("Забыть всё старше…", "Forget everything older than…", pt: "Esquecer tudo com mais de…", es: "Olvidar todo lo anterior a…", de: "Alles vergessen, was älter ist als …", fr: "Oublier tout ce qui a plus de…", tw: "清除早於此時間的所有記錄…", uk: "Забути все, що старше за…").into(), older_text, Op::Stored(Ask::Older)));
    rows.push(Row::Item(t!("Очистить всё…", "Clear everything…", pt: "Limpar tudo…", es: "Borrar todo…", de: "Alles löschen …", fr: "Tout effacer…", tw: "全部清除…", uk: "Очистити все…").into(), String::new(), Cmd::Stored(Do::ClearAll)));
    for group in [Group::Bar, Group::Search, Group::Files, Group::Tools, Group::Mods, Group::Logs] {
        rows.push(Row::Header(group.name().into()));
        for r in RECORDS.iter().filter(|r| r.group == group) {
            let shown = open == Some(r.id);
            let (size, error) = (s.sizes.get(r.id), s.errors.get(r.id));
            let value = if error.is_some() { not_cleared().into() } else { summary(size, records::on(r.id)) };
            rows.push(Row::Item(r.name().into(), value, Cmd::Stored(Do::Details(r.id, shown))));
            if shown {
                rows.extend(details(r, size, error));
            }
        }
        if group == Group::Search {
            rows.push(Row::Info(t!("Индекс имён файлов", "Index of file names", pt: "Índice de nomes de arquivos", es: "Índice de nombres de archivo", de: "Index der Dateinamen", fr: "Index des noms de fichiers", tw: "檔案名稱索引", uk: "Індекс імен файлів").into(), t!("у службы поиска, повторяет диск", "kept by the search service, follows the disk", pt: "mantido pelo serviço de pesquisa, acompanha o disco", es: "lo guarda el servicio de búsqueda, sigue al disco", de: "beim Suchdienst, folgt dem Datenträger", fr: "tenu par le service de recherche, suit le disque", tw: "由搜尋服務保存，與磁碟同步", uk: "у служби пошуку, повторює диск").into()));
        }
    }
    rows
}

/// "нет", "12 КБ · 3 дн. назад"; with the switch off, that too.
fn summary(size: Option<&Size>, on: bool) -> String {
    let what = match size {
        None => looking(),
        Some(z) if z.files == 0 => empty_text().into(),
        Some(z) => match z.changed.map(age_days) {
            Some(d) => format!("{} · {}", size_text(z.bytes), age_text(d)),
            None => size_text(z.bytes),
        },
    };
    if on { what } else { format!("{what} · {}", off_text()) }
}

fn details(r: &'static Record, size: Option<&Size>, error: Option<&String>) -> Vec<Row> {
    let mut rows = vec![Row::Info(r.about().into(), String::new())];
    if let Some(e) = error {
        rows.push(Row::State(not_cleared().into(), e.clone(), Tone::Todo));
    }
    rows.push(Row::Info(t!("Записывает", "Written by", pt: "Gravado por", es: "Lo escribe", de: "Geschrieben von", fr: "Écrit par", tw: "寫入的程式", uk: "Записує").into(), r.program.into()));
    for p in records::shown(r.id) {
        rows.push(Row::Info(t!("Где", "Where", pt: "Onde", es: "Dónde", de: "Wo", fr: "Où", tw: "位置", uk: "Де").into(), p.display().to_string()));
    }
    if r.switch {
        rows.push(Row::Switch(t!("Запоминать", "Remember", pt: "Lembrar", es: "Recordar", de: "Merken", fr: "Mémoriser", tw: "記住", uk: "Запам'ятовувати").into(), open_on, Op::Stored(Ask::Keep)));
    }
    if !r.care {
        rows.push(Row::Cycle(t!("Забывать через", "Forget after", pt: "Esquecer após", es: "Olvidar después de", de: "Vergessen nach", fr: "Oublier après", tw: "多久後清除", uk: "Забувати через").into(), open_days, Op::Stored(Ask::Days)));
        if records::keep_days(r.id) > 0 && r.whole() {
            rows.push(Row::Info(t!("В этом файле нет дат: когда срок выходит, он очищается целиком", "This file has no dates in it: it is cleared as a whole each time the term is over", pt: "Este arquivo não tem datas: é limpo por inteiro a cada vez que o prazo termina", es: "Este archivo no tiene fechas: se borra entero cada vez que vence el plazo", de: "Diese Datei enthält kein Datum: Sie wird nach Ablauf der Frist jeweils ganz geleert", fr: "Ce fichier ne contient pas de dates : il est effacé en entier à chaque échéance", tw: "此檔案不含日期：每次期限到時會整個清除", uk: "У цьому файлі немає дат: коли термін минає, він очищується повністю").into(), String::new()));
        }
    }
    if size.is_some_and(|z| z.files > 0) {
        let how = if r.text { t!("в Блокноте", "in Notepad", pt: "no Bloco de Notas", es: "en el Bloc de notas", de: "im Editor", fr: "dans le Bloc-notes", tw: "在記事本中", uk: "у Блокноті") } else { t!("в папке", "in its folder", pt: "na pasta", es: "en su carpeta", de: "im Ordner", fr: "dans son dossier", tw: "在資料夾中", uk: "у папці") };
        rows.push(Row::Item(t!("Посмотреть", "View", pt: "Ver", es: "Ver", de: "Ansehen", fr: "Voir", tw: "檢視", uk: "Переглянути").into(), how.into(), Cmd::Stored(Do::View(r.id))));
        rows.push(Row::Item(clear_text().into(), String::new(), Cmd::Stored(Do::Clear(r.id))));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_record_has_a_row_the_search_can_find() {
        let rows = rows();
        let labels: Vec<&str> = rows.iter().filter_map(find::label).collect();
        assert!(RECORDS.iter().all(|r| labels.contains(&r.name())));
        assert!(!rows.iter().any(|r| matches!(r, Row::Switch(..))), "no details until a record is opened");
    }

    #[test]
    fn details_offer_only_what_the_record_can_do() {
        let rows = |id: &str, files: usize| {
            let r = records::record(id).unwrap();
            details(r, Some(&Size { files, ..Size::default() }), None)
        };
        let has = |v: &[Row], f: fn(&Row) -> bool| v.iter().any(f);
        let switch = |r: &Row| matches!(r, Row::Switch(..));
        let days = |r: &Row| matches!(r, Row::Cycle(..));
        let clear = |r: &Row| matches!(r, Row::Item(_, _, Cmd::Stored(Do::Clear(_))));
        assert!(has(&rows("run", 1), switch) && has(&rows("run", 1), days) && has(&rows("run", 1), clear));
        assert!(!has(&rows("run", 0), clear), "nothing to clear");
        assert!(!has(&rows("archives", 1), switch) && has(&rows("archives", 1), days));
        assert!(has(&rows("notepad", 1), switch) && !has(&rows("notepad", 1), days), "unsaved text does not go by age");
    }

    #[test]
    fn the_value_says_what_is_there_and_that_it_is_off() {
        assert_eq!(summary(None, true), "считаю…");
        assert_eq!(summary(Some(&Size::default()), false), "пусто · выключено");
        let z = Size { files: 1, bytes: 2048, changed: Some(SystemTime::now()) };
        assert_eq!(summary(Some(&z), true), "2.0 KB · сегодня");
        assert_eq!((age_text(1), age_text(12)), ("вчера".to_string(), "12 дн. назад".to_string()));
        assert_eq!((size_text(12), size_text(3 << 20)), ("12 B".to_string(), "3.0 MB".to_string()));
    }
}

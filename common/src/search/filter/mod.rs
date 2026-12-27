//! Filters in a search text: `report size:>10mb modified:week folder:downloads -ext:tmp "two words" -"draft"`. The service and
//! its clients read the same text with this parser. A `:` and a `"` cannot be in a file name, so no name search loses anything:
//! a service from before filters finds nothing for such a text, and one that knows them ends its reply with the `LOOKED` line.
use super::{Exclude, when::Clock};
use crate::{t, tf};
use std::ops::Range;

mod value;
use value::{KEYS, value};

/// "... looked at 5 of 10": how many of the files whose names fit have had their size and date read. Clients from before
/// filters skip every line that starts with "... ".
pub const LOOKED: &str = "... looked at ";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key { Size, Modified, Folder, Ext, Type }

/// What the disk says about a file. `time`: seconds since 1970 of the last write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meta {
    pub dir: bool,
    pub size: u64,
    pub time: u64,
}

#[derive(Clone, Debug, PartialEq)]
enum Filter {
    Size(Range<u64>),
    Modified(Range<u64>),
    Folder(Exclude),
    Ext(Vec<String>), // each with its dot, lowercase
    Dir(bool),
}

/// What a filter-only search shows first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order { Biggest, Newest }

#[derive(Debug, Default)]
pub struct Query {
    pub page: Option<String>,   // the N of a leading page:N
    pub terms: Vec<String>,     // lowercase; the name holds every one
    pub without: Vec<String>,   // -"word": the name holds none
    filters: Vec<(bool, Filter)>, // false: with a minus
    /// It holds a filter or a quote: only a service that knows filters can answer it.
    pub extended: bool,
}

/// A filter whose value makes no sense (yet: it may be half typed).
#[derive(Debug, PartialEq)]
pub struct Bad {
    pub key: Key,
    pub word: String,
    pub empty: bool,
}

impl Bad {
    pub fn message(&self) -> String {
        let examples = match self.key {
            Key::Size => "size:>10mb   size:<1gb   size:1mb..5mb   size:0",
            Key::Modified => "modified:today   modified:week   modified:7d   modified:2026-11..2026-12",
            Key::Folder => "folder:downloads   folder:\"My Projects\"   folder:C:\\src",
            Key::Ext => "ext:pdf   ext:jpg,png   -ext:tmp",
            Key::Type => "type:image   type:video   type:audio   type:document   type:archive   type:program   type:folder",
        };
        if self.empty {
            return tf!("Например:  {examples}", "For example:  {examples}", ja: "例:  {examples}", pt: "Por exemplo:  {examples}", zh: "例如：  {examples}", cs: "Například:  {examples}", es: "Por ejemplo:  {examples}", de: "Zum Beispiel:  {examples}", fr: "Par exemple :  {examples}", tr: "Örneğin:  {examples}", tw: "例如：  {examples}", ko: "예:  {examples}", uk: "Наприклад:  {examples}");
        }
        let word = &self.word;
        tf!("Непонятный фильтр «{word}». Например:  {examples}", "Cannot read the filter \"{word}\". For example:  {examples}", ja: "フィルター「{word}」を解釈できません。例:  {examples}", pt: "Filtro \"{word}\" inválido. Por exemplo:  {examples}", zh: "无法识别筛选条件“{word}”。例如：  {examples}", cs: "Nesrozumitelný filtr „{word}“. Například:  {examples}", es: "Filtro \"{word}\" no válido. Por ejemplo:  {examples}", de: "Filter „{word}“ nicht verständlich. Zum Beispiel:  {examples}", fr: "Filtre « {word} » incompréhensible. Par exemple :  {examples}", tr: "\"{word}\" filtresi anlaşılamadı. Örneğin:  {examples}", tw: "無法辨識篩選條件「{word}」。例如：  {examples}", ko: "필터 \"{word}\"을(를) 이해할 수 없습니다. 예:  {examples}", uk: "Незрозумілий фільтр «{word}». Наприклад:  {examples}")
    }
}

/// The placeholder's small reminder that there are filters.
pub fn hint() -> &'static str {
    t!("размер:>10мб  изменён:неделя  папка:…", "size:>10mb  modified:week  folder:…", pt: "tamanho:>10mb  modificado:semana  pasta:…", es: "tamaño:>10mb  modificado:semana  carpeta:…", de: "größe:>10mb  geändert:woche  ordner:…", fr: "taille:>10mb  modifié:semaine  dossier:…", tw: "size:>10mb  modified:week  folder:…", uk: "розмір:>10мб  змінено:тиждень  папка:…")
}

/// Not every file was looked at.
pub fn partial(done: u64, total: u64) -> String {
    let percent = done * 100 / total.max(1);
    tf!("Просмотрено {percent}% файлов", "Looked at {percent}% of the files", ja: "ファイルの {percent}% を確認", pt: "{percent}% dos arquivos verificados", zh: "已检查 {percent}% 的文件", cs: "Prohlédnuto {percent} % souborů", es: "{percent} % de los archivos revisados", de: "{percent} % der Dateien geprüft", fr: "{percent} % des fichiers examinés", tr: "Dosyaların %{percent} kadarına bakıldı", tw: "已檢查 {percent}% 的檔案", ko: "파일의 {percent}% 확인함", uk: "Переглянуто {percent}% файлів")
}

/// The service that runs is from before filters.
pub fn old_service() -> &'static str {
    t!("Служба поиска старая и не знает фильтров: обновите rust-search", "The search service is too old for filters: update rust-search", ja: "検索サービスが古くフィルターに対応していません。rust-search を更新してください", pt: "O serviço de busca é antigo e não aceita filtros: atualize o rust-search", zh: "搜索服务版本过旧，不支持筛选：请更新 rust-search", cs: "Vyhledávací služba je příliš stará na filtry: aktualizujte rust-search", es: "El servicio de búsqueda es antiguo y no admite filtros: actualiza rust-search", de: "Der Suchdienst ist zu alt für Filter: rust-search aktualisieren", fr: "Le service de recherche est trop ancien pour les filtres : mettez rust-search à jour", tr: "Arama hizmeti filtreler için çok eski: rust-search'ü güncelleyin", tw: "搜尋服務版本過舊，不支援篩選：請更新 rust-search", ko: "검색 서비스가 오래되어 필터를 지원하지 않습니다. rust-search를 업데이트하세요", uk: "Служба пошуку застара для фільтрів: оновіть rust-search")
}

/// Words as typed, the quotes taken off, and where the first quote stood. A quote that never closes runs to the end: it is
/// still being typed.
fn words(s: &str) -> Vec<(String, Option<usize>)> {
    let (mut out, mut cur, mut quote, mut open) = (vec![], String::new(), None, false);
    for c in s.chars() {
        if c == '"' {
            open = !open;
            quote.get_or_insert(cur.len());
        } else if c.is_whitespace() && !open {
            out.push((std::mem::take(&mut cur), quote.take()));
        } else {
            cur.push(c);
        }
    }
    out.push((cur, quote));
    out.retain(|(w, _)| !w.trim().is_empty());
    out
}

/// (wanted, key, where the value begins) of a word like `size:..` or `-size:..`.
fn key_of(w: &str) -> Option<(bool, Key, usize)> {
    let colon = w.find(':')?;
    let name = w[..colon].strip_prefix('-').unwrap_or(&w[..colon]).to_lowercase();
    let key = KEYS.iter().find(|k| k.0 == name)?.1;
    Some((!w.starts_with('-'), key, colon + 1))
}

/// Whether the text searches inside files should give `word` (quotes and all) to `parse` rather than look for it.
pub fn is_filter(word: &str) -> bool {
    key_of(word).is_some_and(|(.., at)| word.find('"').is_none_or(|p| p >= at))
}

/// Each one is compared with every name on the disk: a request of hundreds would hold up everybody's search.
const MAX_FILTERS: usize = 32;

pub fn parse(text: &str, clock: &Clock) -> Result<Query, Bad> {
    let mut q = Query { extended: text.contains('"'), ..Query::default() };
    for (i, (w, quote)) in words(text).into_iter().enumerate() {
        let lower = w.to_lowercase();
        if let Some(n) = lower.strip_prefix("page:").filter(|_| i == 0 && quote.is_none()) {
            q.page = Some(n.to_string());
        } else if let Some((wanted, key, at)) = key_of(&w).filter(|(.., at)| quote.is_none_or(|p| p >= *at)) {
            q.extended = true;
            let filter = value(key, w[at..].trim(), clock).filter(|_| q.filters.len() < MAX_FILTERS).ok_or_else(|| Bad { key, empty: w[at..].trim().is_empty(), word: w })?;
            q.filters.push((wanted, filter));
        } else if w.starts_with('-') && quote == Some(1) {
            q.without.push(lower[1..].to_string());
        } else {
            q.terms.push(lower);
        }
    }
    Ok(q)
}

fn has_ext(name: &str, dotted: &str) -> bool {
    match name.len().checked_sub(dotted.len()) {
        Some(_) if !dotted.is_ascii() => name.to_lowercase().ends_with(dotted),
        Some(at) => name.as_bytes()[at..].eq_ignore_ascii_case(dotted.as_bytes()),
        None => false,
    }
}

impl Query {
    fn all(&self, f: impl Fn(&Filter) -> Option<bool>) -> bool {
        self.filters.iter().all(|(wanted, x)| f(x).is_none_or(|yes| yes == *wanted))
    }

    /// The extensions of the first `ext:` or `type:` filter, without their dots.
    pub fn wanted_exts(&self) -> Option<Vec<&str>> {
        self.filters.iter().find_map(|f| match f {
            (true, Filter::Ext(list)) => Some(list.iter().map(|e| e.trim_start_matches('.')).collect()),
            _ => None,
        })
    }

    /// A `folder:C:\…` filter: the user named the place themselves.
    pub fn names_a_drive(&self) -> bool {
        self.filters.iter().any(|(wanted, f)| *wanted && matches!(f, Filter::Folder(r) if r.drive.is_some()))
    }

    /// The filters that go by the name alone.
    pub fn fits_name(&self, name: &str) -> bool {
        self.all(|f| if let Filter::Ext(list) = f { Some(list.iter().any(|e| has_ext(name, e))) } else { None })
    }

    pub fn has_folders(&self) -> bool {
        self.filters.iter().any(|(_, f)| matches!(f, Filter::Folder(_)))
    }

    /// `comps`: the names of a path below the drive's root, its own last. A folder is not inside itself.
    pub fn fits_folder(&self, drive: char, comps: &[&str]) -> bool {
        let above = &comps[..comps.len().saturating_sub(1)];
        self.all(|f| if let Filter::Folder(r) = f { Some(r.hides(drive, above)) } else { None })
    }

    /// Nothing on this drive can fit: the folder asked for is on another one.
    pub fn elsewhere(&self, drive: char) -> bool {
        self.filters.iter().any(|(wanted, f)| *wanted && matches!(f, Filter::Folder(r) if r.drive.is_some_and(|d| d != drive.to_ascii_uppercase())))
    }

    pub fn needs_meta(&self) -> bool {
        self.filters.iter().any(|(_, f)| matches!(f, Filter::Size(_) | Filter::Modified(_) | Filter::Dir(_)))
    }

    /// The filters that need the disk. A folder has no size of its own: it fits neither `size:` nor `-size:`.
    pub fn fits_meta(&self, m: &Meta) -> bool {
        self.filters.iter().all(|(wanted, f)| match f {
            Filter::Size(r) => !m.dir && r.contains(&m.size) == *wanted,
            Filter::Modified(r) => r.contains(&m.time) == *wanted,
            Filter::Dir(d) => (*d == m.dir) == *wanted,
            _ => true,
        })
    }

    /// Without a name there is no better or worse match: the biggest or the newest files come first.
    pub fn order(&self) -> Option<Order> {
        if !self.terms.is_empty() {
            return None;
        }
        self.filters.iter().filter(|f| f.0).find_map(|(_, f)| match f {
            Filter::Size(_) => Some(Order::Biggest),
            Filter::Modified(_) => Some(Order::Newest),
            _ => None,
        })
    }
}

/// Command line arguments as one search text. A shell takes the quotes off `"folder:My Projects"`; they are put back, up to
/// the next filter in the same argument.
pub fn join_args(args: &[String]) -> String {
    let one = |a: &String| {
        if a.contains('"') || !matches!(key_of(a), Some((_, Key::Folder, _))) {
            return a.clone();
        }
        let ws: Vec<&str> = a.split_whitespace().collect();
        let end = (1..ws.len()).find(|&i| key_of(ws[i]).is_some()).unwrap_or(ws.len());
        if end < 2 {
            return a.clone();
        }
        let (key, first) = ws[0].split_once(':').unwrap_or((ws[0], ""));
        format!("{key}:\"{first} {}\" {}", ws[1..end].join(" "), ws[end..].join(" ")).trim_end().to_string()
    };
    args.iter().map(one).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests;

//! Searches that take longer than a glance: inside files (`text:`) and with filters (`size:>10mb`). Rows appear as they are
//! found, the footer says how far it is.
use crate::*;
use std::sync::{Mutex, atomic::Ordering::SeqCst};
use winrust_common::search::{Found, ROUNDS, ask_filtered, drive_letters, filter::{Bad, Query, old_service, partial}, when::{from_filetime, short_date}};

/// What a search thread hands to the card with WM_RESULTS.
#[derive(Default)]
pub(crate) struct Answer {
    pub(crate) seq: u64, // the QUERY_SEQ it answers
    pub(crate) rows: Vec<String>,
    pub(crate) status: Option<String>,         // shown in the footer, or in place of "No results"
    pub(crate) notes: HashMap<String, String>, // size and date, by path
    pub(crate) whole: bool,                    // false: more is to come
}

static ANSWER: Mutex<Option<Answer>> = Mutex::new(None);

impl Answer {
    /// Dropped when the user has typed on.
    pub(crate) fn post(self, hw: isize) {
        if QUERY_SEQ.load(SeqCst) == self.seq {
            *ANSWER.lock().unwrap() = Some(self);
            unsafe { PostMessageW(hw as HWND, WM_RESULTS, 0, 0) };
        }
    }
}

impl St {
    pub(crate) fn drop_notes(&mut self) {
        self.status = None;
        self.notes.clear();
    }

    /// Before the rows of `a` replace those on screen. None: they must not, a menu or the delete panel belongs to a row.
    /// Else the picked row and its place on screen, if `a` is a later part of the same answer.
    fn keep_row(&mut self, a: &Answer) -> Option<Option<(String, usize)>> {
        let same = std::mem::replace(&mut self.answered, a.seq) == a.seq;
        if same && (self.menu.is_some() || self.purge.is_some()) && !a.rows.starts_with(&self.results) {
            return None;
        }
        Some(self.results.get(self.sel).filter(|_| same && self.sel > 0).map(|p| (p.clone(), self.sel - self.top)))
    }

    /// Better matches may have come in above the row the user picked: it stays picked, at its place on screen.
    fn pick_again(&mut self, path: &str, place: usize) {
        if let Some(i) = self.results.iter().position(|p| p == path) {
            self.sel = i;
            self.top = i.saturating_sub(place).min(self.results.len().saturating_sub(MAX_ROWS));
            self.sel_f = (self.sel - self.top) as f32;
        }
    }
}

pub(crate) unsafe fn take_answer(h: HWND) {
    let Some(a) = ANSWER.lock().unwrap().take() else { return };
    // answers to queries the user has typed past, or that arrive after the card closed
    if a.seq != QUERY_SEQ.load(SeqCst) || !st(|s| s.ta > 0.0 && s.rename.is_none()) {
        return;
    }
    let Some(kept) = st(|s| s.keep_row(&a)) else { return };
    // a pressed Enter waits for the first rows
    let waits = st(|s| s.enter).filter(|_| a.rows.is_empty() && !a.whole);
    let enter = if waits.is_none() { st(|s| s.waiting_enter(Instant::now())) } else { None };
    apply_results(h, a.rows);
    st(|s| {
        (s.status, s.notes) = (a.status, a.notes);
        if waits.is_some() {
            (s.stale, s.enter) = (true, waits);
        }
        if let Some((path, place)) = kept {
            s.pick_again(&path, place);
        }
    });
    if let Some(ctrl) = enter { open(h, ctrl) }
}

fn no_service() -> &'static str {
    winrust_common::t!("Служба поиска не отвечает", "The search service does not answer", ja: "検索サービスが応答しません", pt: "O serviço de busca não responde", zh: "搜索服务无响应", es: "El servicio de búsqueda no responde", de: "Der Suchdienst antwortet nicht", fr: "Le service de recherche ne répond pas", tr: "Arama hizmeti yanıt vermiyor", tw: "搜尋服務沒有回應", ko: "검색 서비스가 응답하지 않습니다", uk: "Служба пошуку не відповідає")
}

/// A text with filters, or with one that cannot be read (yet): then the card shows how to write it.
pub(crate) unsafe fn search_filtered(h: HWND, seq: u64, q: String, filters: Result<Query, Bad>, mods: Vec<winrust_common::mods::Mod>, scripts: Vec<Option<std::sync::Arc<script::Script>>>) {
    let hw = h as isize;
    std::thread::spawn(move || {
        let mut extra = quick::answers(&q, &mods, winrust_common::proc::list);
        extra.extend(mods_rt::search_rows(&q, &scripts));
        let query = match filters {
            Ok(x) => x,
            Err(bad) => return Answer { seq, rows: extra, status: Some(bad.message()), whole: true, ..Answer::default() }.post(hw),
        };
        let known = std::cell::RefCell::new(HashMap::new());
        let send = |f: &Found, whole: bool| {
            let mut notes = known.borrow_mut();
            for p in f.paths.iter().take(300) {
                if !notes.contains_key(p) {
                    notes.insert(p.clone(), note_of(p));
                }
            }
            let status = if f.old { Some(old_service().to_string()) }
                else if !f.answered { Some(no_service().to_string()) }
                else if f.done < f.total { Some(format!("{}{}", partial(f.done, f.total), if whole { "" } else { "…" })) }
                else { None };
            let mut found = f.paths.clone();
            winrust_common::apps::drop_gone(&mut found);
            Answer { seq, rows: extra.iter().cloned().chain(found).collect(), status, notes: notes.clone(), whole }.post(hw);
        };
        let f = ask_filtered(&q, &query, &drive_letters(), ROUNDS, || QUERY_SEQ.load(SeqCst) == seq, |f| send(f, false));
        send(&f, true);
    });
}

/// "1.5 GB  ·  24.12.2026": what a filter went by. Read with the user's own rights; empty where they do not reach.
fn note_of(path: &str) -> String {
    use std::os::windows::fs::MetadataExt;
    let Ok(m) = fs::symlink_metadata(path) else { return String::new() };
    let date = short_date(from_filetime(m.last_write_time()));
    if m.is_dir() { date } else { format!("{}  \u{00B7}  {date}", size_text(m.len())) }
}

/// `text:phrase`: reading files takes seconds, so the card says so at once and the files replace that row.
pub(crate) unsafe fn search_text(h: HWND, seq: u64, q: String) {
    let hint = |title: &str| quick::row(title, r"text:phrase *.rs C:\folder", "\u{E721}", "");
    let Some(query) = content::parse(&q) else {
        return apply_results(h, vec![hint(winrust_common::t!("Введите текст для поиска в файлах", "Type the text to find inside files", ja: "ファイル内で探すテキストを入力", pt: "Digite o texto a procurar nos arquivos", zh: "输入要在文件中查找的文字", es: "Escribe el texto que buscar en los archivos", de: "Text eingeben, der in Dateien gesucht wird", fr: "Saisissez le texte à chercher dans les fichiers", tr: "Dosyaların içinde aranacak metni yazın", tw: "輸入要在檔案中尋找的文字", ko: "파일에서 찾을 텍스트를 입력하세요", uk: "Введіть текст для пошуку у файлах"))]);
    };
    apply_results(h, vec![hint(winrust_common::t!("Читаю файлы…", "Reading files…", ja: "ファイルを読み取り中…", pt: "Lendo arquivos…", zh: "正在读取文件…", es: "Leyendo archivos…", de: "Dateien werden gelesen…", fr: "Lecture des fichiers…", tr: "Dosyalar okunuyor…", tw: "正在讀取檔案…", ko: "파일을 읽는 중…", uk: "Читаю файли…"))]);
    let hw = h as isize;
    std::thread::spawn(move || {
        let post = |rows: Vec<String>| Answer { seq, rows, whole: true, ..Answer::default() }.post(hw);
        // matches appear as they are found: a first search over cold files can take minutes
        let res = match content::search(&query, || QUERY_SEQ.load(SeqCst) == seq, |sofar| post(sofar.to_vec())) {
            Some(found) if !found.is_empty() => found,
            Some(_) => vec![hint(winrust_common::t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Hiçbir şey bulunamadı", tw: "找不到任何內容", ko: "결과 없음", uk: "Нічого не знайдено"))],
            None => vec![hint(no_service())],
        };
        post(res);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(r: std::ops::Range<usize>) -> Vec<String> {
        r.map(|i| format!("C:\\{i}")).collect()
    }

    #[test]
    fn a_later_part_keeps_the_picked_row() {
        let mut s = St { results: rows(10..30), sel: 9, top: 4, ..St::default() };
        let a = Answer { seq: 5, rows: rows(0..40), ..Answer::default() };
        assert_eq!(s.keep_row(&a), Some(None), "the first part of an answer: from the top");
        let (path, place) = s.keep_row(&a).unwrap().unwrap();
        assert_eq!((path.as_str(), place), ("C:\\19", 5));
        s.results = a.rows;
        s.pick_again(&path, place);
        assert_eq!((s.sel, s.top, s.sel_f), (19, 14, 5.0));
        s.results = rows(19..22);
        s.pick_again(&path, place);
        assert_eq!((s.sel, s.top), (0, 0));
        s.pick_again("C:\\gone", 3);
        assert_eq!((s.sel, s.top), (0, 0));
    }

    #[test]
    fn rows_do_not_move_under_an_open_menu() {
        let mut s = St { results: rows(1..3), answered: 5, ..St::default() };
        s.menu = Some(MenuSt { len: 1, items: vec![0], x: 0, y: 0, hot: 0, path: String::new() });
        assert_eq!(s.keep_row(&Answer { seq: 5, rows: rows(0..3), ..Answer::default() }), None);
        assert!(s.keep_row(&Answer { seq: 5, rows: rows(1..9), ..Answer::default() }).is_some(), "rows added below");
        assert!(s.keep_row(&Answer { seq: 6, rows: rows(0..3), ..Answer::default() }).is_some());
    }

    #[test]
    fn a_note_says_size_and_date() {
        let f = std::env::temp_dir().join(format!("winrust-note-{}", std::process::id()));
        fs::write(&f, vec![0; 2048]).unwrap();
        let n = note_of(f.to_str().unwrap());
        fs::remove_file(&f).unwrap();
        assert!(n.starts_with("2.0 KB  \u{00B7}  ") && n.len() > 14, "{n}");
        assert_eq!(note_of(f.to_str().unwrap()), "");
    }
}

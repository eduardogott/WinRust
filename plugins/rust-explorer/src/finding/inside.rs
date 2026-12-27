//! `text:` in the search box: files with these words in them (common/src/content, the same engine as the search card), in
//! the chosen scope. The list shows the files; the card also shows the lines.
use super::*;
use std::{collections::HashSet, os::windows::fs::MetadataExt, sync::Mutex};
use winrust_common::content;

/// False: not a search inside files.
pub(super) fn start(h: HWND, q: &str) -> bool {
    let Some(parsed) = content::parse(q) else { return false };
    let mut query = match parsed {
        Ok(query) => query,
        Err(problem) => {
            prepare_search_list(h, q, Vec::new(), "", &format!(". {}", problem.message()), false);
            return true;
        }
    };
    let dir = cur_dir();
    let scope = effective_scope(ui::search_scope(), &dir);
    let folder = match scope {
        _ if query.folder.is_some() => None,
        SearchScope::All => None,
        SearchScope::Drive => drive_of(&dir).map(|d| format!("{d}:")),
        SearchScope::Folder => Some(dir.to_string_lossy().trim_end_matches('\\').to_string()),
    };
    if folder.is_some() {
        query.folder = folder;
    }
    let where_ = scope_chip_label(scope, &dir);
    let where_ = format!(" ({where_})");
    prepare_search_list(h, q, Vec::new(), &where_, "", true);
    let era = wm::LISTING.current();
    let (hw, q) = (h as isize, q.to_string());
    std::thread::spawn(move || {
        let sent = Mutex::new(HashSet::new());
        let send = |hits: &[content::Hit], done: bool, where_: String| {
            let mut sent = sent.lock().unwrap_or_else(|e| e.into_inner());
            let rows: Vec<Row> = hits.iter().filter(|h| sent.insert(h.path.clone())).map(|h| row(&h.path)).collect();
            if done || !rows.is_empty() {
                let _ = wm::SEARCH.post(hw, SearchStep { era, q: q.clone(), where_, rows, done, cut: false, flipped: false });
            }
        };
        let found = content::search(&query, || wm::LISTING.is_live(era), |p| send(p.hits, false, where_.clone()));
        if wm::LISTING.is_live(era) {
            match found {
                Some(hits) => send(&hits, true, where_.clone()),
                None => {
                    let why = t!("Служба поиска не отвечает", "The search service does not answer", ja: "検索サービスが応答しません", pt: "O serviço de busca não responde", zh: "搜索服务无响应", es: "El servicio de búsqueda no responde", de: "Der Suchdienst antwortet nicht", fr: "Le service de recherche ne répond pas", tr: "Arama hizmeti yanıt vermiyor", tw: "搜尋服務沒有回應", ko: "검색 서비스가 응답하지 않습니다", uk: "Служба пошуку не відповідає");
                    send(&[], true, format!("{where_}. {why}"));
                }
            }
        }
        content::release(); // the cache is large: not kept by the file manager
    });
    true
}

fn row(path: &str) -> Row {
    let (size, time) = fs::metadata(path).map_or((0, 0), |m| (m.len(), m.last_write_time()));
    Row { name: path.to_string(), dir: false, size, time, icon: -1, thumb: -2, hdr: false, grp: -1 }
}

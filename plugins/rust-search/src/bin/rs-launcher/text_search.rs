//! `text:` in the card (common/src/content): the thread that searches, what the footer says meanwhile, the row and the key
//! that start it from an ordinary search, and the two-line row of a hit.
use crate::*;
use std::{sync::{Mutex, atomic::Ordering::SeqCst}, time::Duration};

/// The action of the row "Search inside files for …": what to search for follows.
pub(crate) const INSIDE: &str = "inside:";

/// The last row of an ordinary search of three letters or more. None for what is plainly something else.
pub(crate) fn inside_row(q: &str) -> Option<String> {
    let q = q.trim();
    let other = q.chars().count() < 3 || q.contains([':', '\\']) || q.starts_with("kill ") || quick::calc(q).is_some();
    (!other).then(|| {
        let title = winrust_common::tf!("Искать «{q}» внутри файлов", "Search inside files for “{q}”", ja: "ファイル内で「{q}」を検索", pt: "Procurar “{q}” dentro dos arquivos", zh: "在文件内容中搜索“{q}”", es: "Buscar «{q}» dentro de los archivos", de: "In Dateien nach „{q}“ suchen", fr: "Chercher « {q} » dans les fichiers", tr: "Dosyaların içinde “{q}” ara", tw: "在檔案內容中搜尋「{q}」", ko: "파일 내용에서 “{q}” 검색", uk: "Шукати «{q}» всередині файлів");
        let key = winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchInside);
        let sub = if key.is_none() { "\u{21B5}".to_string() } else { format!("\u{21B5}  \u{00B7}  {}", key.display()) };
        quick::row(&title, &sub, "\u{E721}", &format!("{INSIDE}{q}"))
    })
}

/// Puts `text:` before what was typed and searches.
pub(crate) unsafe fn search_inside(h: HWND, term: &str) {
    let line = format!("{}{}", content::PREFIX, term.trim());
    st(|s| {
        s.text = line.encode_utf16().take(MAX_UNITS).collect();
        // the limit must not leave half of a character
        if s.text.last().is_some_and(|u| (0xd800..0xdc00).contains(u)) {
            s.text.pop();
        }
        s.reset_edit(false);
    });
    text_changed(h);
}

pub(crate) unsafe fn inside_key(h: HWND, vk: u32) -> bool {
    use winrust_common::shortcuts::{Action, current_mods, get};
    if !get(Action::SearchInside).matches(current_mods(), vk) || st(|s| s.run || s.rename.is_some() || s.menu.is_some() || s.purge.is_some()) {
        return false;
    }
    let typed = st(|s| String::from_utf16_lossy(&s.text));
    if !typed.trim_start().starts_with(content::PREFIX) {
        search_inside(h, &typed);
        start_anim(h);
    }
    true
}

fn reading(read: usize, total: usize, found: usize) -> String {
    if total == 0 {
        return winrust_common::t!("Читаю файлы…", "Reading files…", ja: "ファイルを読み取り中…", pt: "Lendo arquivos…", zh: "正在读取文件…", es: "Leyendo archivos…", de: "Dateien werden gelesen…", fr: "Lecture des fichiers…", tr: "Dosyalar okunuyor…", tw: "正在讀取檔案…", ko: "파일을 읽는 중…", uk: "Читаю файли…").to_string();
    }
    winrust_common::tf!("Прочитано {read} из {total}  ·  найдено {found}…", "Read {read} of {total}  ·  found {found}…", ja: "{total} 件中 {read} 件を確認  ·  {found} 件ヒット…", pt: "Lidos {read} de {total}  ·  encontrados {found}…", zh: "已读取 {read}/{total}  ·  找到 {found}…", es: "Leídos {read} de {total}  ·  encontrados {found}…", de: "{read} von {total} gelesen  ·  {found} gefunden…", fr: "{read} sur {total} lus  ·  {found} trouvés…", tr: "{total} dosyadan {read} okundu  ·  {found} bulundu…", tw: "已讀取 {read}/{total}  ·  找到 {found}…", ko: "{total}개 중 {read}개 읽음  ·  {found}개 찾음…", uk: "Прочитано {read} з {total}  ·  знайдено {found}…")
}

/// Rows only ever grow at the end: the picked row stays where it is and an open menu keeps its file.
fn append(shown: &mut Vec<String>, hits: &[content::Hit]) {
    for h in hits {
        if !shown.contains(&h.path) {
            shown.push(h.path.clone());
        }
    }
}

/// `text:words`: reading files takes seconds, so the card says so at once and fills as they are found.
pub(crate) unsafe fn search_text(h: HWND, seq: u64, q: String) {
    let syntax = r#"text:words "a phrase" -not /regex/ *.rs size:<1mb C:\folder"#;
    let query = match content::parse(&q) {
        Some(Ok(query)) => query,
        Some(Err(content::Problem::Empty)) | None => {
            return apply_results(h, vec![quick::row(&content::Problem::Empty.message(), syntax, "\u{E721}", "")]);
        }
        Some(Err(problem)) => {
            apply_results(h, Vec::new());
            return st(|s| s.status = Some(problem.message()));
        }
    };
    let hw = h as isize;
    std::thread::spawn(move || {
        let post = |rows: Vec<String>, hits: &[content::Hit], status: Option<String>, whole: bool| {
            let hits = hits.iter().map(|h| (h.path.clone(), h.clone())).collect();
            Answer { seq, rows, hits, status, whole, ..Answer::default() }.post(hw)
        };
        post(Vec::new(), &[], Some(reading(0, 0, 0)), false);
        let alive = || QUERY_SEQ.load(SeqCst) == seq;
        std::thread::sleep(Duration::from_millis(250)); // still typing: do not ask the services for every letter
        if !alive() {
            return;
        }
        let shown = Mutex::new(Vec::new());
        // matches appear as they are found: a first search over cold files can take minutes
        let found = content::search(&query, alive, |p| {
            let mut shown = shown.lock().unwrap_or_else(|e| e.into_inner());
            append(&mut shown, p.hits);
            post(shown.clone(), p.hits, Some(reading(p.read, p.total, p.hits.len())), false);
        });
        let mut shown = shown.into_inner().unwrap_or_else(|e| e.into_inner());
        match found {
            Some(hits) => {
                append(&mut shown, &hits);
                let status = hits.is_empty().then(|| winrust_common::t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Hiçbir şey bulunamadı", tw: "找不到任何內容", ko: "결과 없음", uk: "Нічого не знайдено").to_string());
                post(shown, &hits, status, true);
            }
            None => post(Vec::new(), &[], Some(no_service().to_string()), true),
        }
    });
}

unsafe fn width(dc: HDC, font: isize, s: &str) -> i32 {
    let w: Vec<u16> = s.encode_utf16().collect();
    let old = SelectObject(dc, font as _);
    let mut size: SIZE = zeroed();
    GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut size);
    SelectObject(dc, old);
    size.cx
}

/// The name with its folder beside it where there is room, and under them the line with the match marked.
pub(crate) unsafe fn draw_hit(dc: HDC, v: &View, left: i32, right: i32, y0: i32, name: &str, dir: &str, hit: &content::Hit) {
    let p = |x: i32| (x as f32 * v.scale).round() as i32;
    let font = v.fonts[F_PATH];
    let line = |l: i32, r: i32| RECT { left: l, top: y0 + p(29), right: r, bottom: y0 + p(47) };
    let one = DT_SINGLELINE | DT_VCENTER;
    let name_end = left + width(dc, v.fonts[F_NAME], name).min(right - left);
    text(dc, v.fonts[F_NAME], c_text(), RECT { left, top: y0 + p(7), right, bottom: y0 + p(29) }, name, DT_SINGLELINE | DT_END_ELLIPSIS);
    if right - name_end > p(80) {
        text(dc, font, c_faint(), RECT { left: name_end + p(12), top: y0 + p(10), right, bottom: y0 + p(29) }, dir, one | DT_PATH_ELLIPSIS);
    }
    let mut x = left;
    if hit.plain {
        let number = format!("{}:  ", hit.snippet.line);
        text(dc, font, c_faint(), line(x, right), &number, one);
        x += width(dc, font, &number);
    }
    let s = &hit.snippet;
    let (Some(mut before), Some(marked), Some(after)) = (s.text.get(..s.mark.start), s.text.get(s.mark.clone()), s.text.get(s.mark.end..)) else { return };
    // a wide lead must not push the match out of the row
    let mark_w = width(dc, font, marked).min((right - x) * 2 / 3);
    while !before.is_empty() && width(dc, font, before) + mark_w > (right - x) * 3 / 4 {
        let mut chars = before.chars();
        chars.next();
        before = chars.as_str();
    }
    let dim = c_dim();
    text(dc, font, dim, line(x, right), before, one);
    x += width(dc, font, before);
    let end = (x + width(dc, font, marked)).min(right);
    fill(dc, x, y0 + p(30), end, y0 + p(46), cr(mixc(pal().bg, pal().accent, 0.36)));
    text(dc, font, c_text(), line(x, right), marked, one | DT_END_ELLIPSIS);
    if right > end {
        text(dc, font, dim, line(end, right), after, one | DT_END_ELLIPSIS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_that_searches_inside() {
        let row = inside_row(" report ").unwrap();
        assert_eq!(quick::split(&row).unwrap().3, "inside:report");
        for q in ["ab", "size:>1", r"C:\x", "2+2", "kill notepad"] {
            assert_eq!(inside_row(q), None, "{q}");
        }
        assert!(inside_row("отчёт за год").is_some());
    }

    #[test]
    fn found_rows_keep_their_order() {
        let hit = |p: &str| content::Hit { path: p.into(), plain: true, snippet: Default::default() };
        let mut shown = vec![];
        append(&mut shown, &[hit("b"), hit("c")]);
        append(&mut shown, &[hit("a"), hit("b"), hit("c")]);
        assert_eq!(shown, ["b", "c", "a"]);
    }
}

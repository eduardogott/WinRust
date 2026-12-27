//! Find and replace: the bar under the menus (`bar.rs`), what it looks for (`engine.rs`) and the searching itself, which
//! goes to a thread of its own when the text is long (`job.rs`).
mod bar;
pub(super) mod engine;
mod job;

pub(super) use bar::{arrange, close, is_open, notify, open, owns_focus, select_all_in_field};
pub(super) use job::{TIMER, WM_SCANNED, count_again, finished, forget};

use super::state::*;
use crate::{gui::*, richedit::*};
use winrust_common::{t, tf};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Then {
    Count,
    Go { back: bool },
    Replace,
    ReplaceAll,
}

pub(super) fn not_found() -> &'static str {
    t!("Не найдено", "Not found", tw: "找不到", uk: "Не знайдено", es: "No encontrado", ja: "見つかりません", pt: "Não encontrado", zh: "未找到", de: "Nicht gefunden", fr: "Introuvable", tr: "Bulunamadı", ko: "찾을 수 없음")
}

fn invalid(why: &str) -> String {
    if why.is_empty() {
        return t!("Слишком сложный шаблон", "The pattern is too large", tw: "樣式過大", uk: "Завеликий шаблон", es: "El patrón es demasiado grande", ja: "パターンが大きすぎます", pt: "O padrão é grande demais", zh: "模式过大", de: "Das Muster ist zu groß", fr: "Le motif est trop grand", tr: "Desen çok büyük", ko: "패턴이 너무 큽니다").into();
    }
    tf!("Ошибка в шаблоне: {why}", "Invalid pattern: {why}", tw: "樣式無效：{why}", uk: "Помилка в шаблоні: {why}", es: "Patrón no válido: {why}", ja: "無効なパターン: {why}", pt: "Padrão inválido: {why}", zh: "模式无效：{why}", de: "Ungültiges Muster: {why}", fr: "Motif non valide : {why}", tr: "Geçersiz desen: {why}", ko: "잘못된 패턴: {why}")
}

fn matches(n: usize) -> String {
    let more = if n >= engine::MOST { "+" } else { "" };
    tf!("Совпадений: {n}{more}", "Matches: {n}{more}", tw: "符合：{n}{more}", uk: "Збігів: {n}{more}", es: "Coincidencias: {n}{more}", ja: "一致: {n}{more}", pt: "Ocorrências: {n}{more}", zh: "匹配：{n}{more}", de: "Treffer: {n}{more}", fr: "Occurrences : {n}{more}", tr: "Eşleşme: {n}{more}", ko: "일치: {n}{more}")
}

/// Said in the bar; without it (F3) in a box.
pub(super) fn say(s: &str) {
    if !bar::note(s) && !s.is_empty() {
        info(main_h(), s);
    }
}

pub(super) fn selection(e: HWND) -> (u32, u32) {
    let mut sel = CHARRANGE { cpMin: 0, cpMax: 0 };
    send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    (sel.cpMin.max(0) as u32, sel.cpMax.max(0) as u32)
}

fn select(e: HWND, (a, b): (u32, u32)) {
    let r = CHARRANGE { cpMin: a as i32, cpMax: b as i32 };
    send(e, EM_EXSETSEL, 0, &r as *const _ as isize);
}

/// The next or previous match of what the bar holds; the bar opens when there is nothing to look for yet.
pub(super) fn next(back: bool) {
    if bar::pattern().is_empty() {
        return open(false);
    }
    job::run(Then::Go { back });
}

/// The selection moved: the number of the match it stands on.
pub(super) fn moved() {
    if is_open() {
        job::count_again(false);
    }
}

/// The search has its answer for the current tab.
fn found(then: Then, scan: &job::Cache) {
    let (e, f) = (edit(), &scan.found);
    match then {
        Then::Count => {
            let n = f.len();
            match f.binary_search(&selection(e)) {
                Ok(i) => say_quietly(&format!("{} / {n}", i + 1)),
                Err(_) if n == 0 => say_quietly(not_found()),
                Err(_) => say_quietly(&matches(n)),
            }
        }
        Then::Go { back } => {
            let Some(i) = engine::step(f, selection(e), back) else { return say(not_found()) };
            select(e, f[i]);
            send(e, EM_SCROLLCARET, 0, 0);
            say_quietly(&format!("{} / {}", i + 1, f.len()));
        }
        Then::Replace => {
            let sel = selection(e);
            let with = f.binary_search(&sel).ok().and_then(|_| engine::replacement_at(&scan.hay, &scan.re, sel.0, sel.1, &bar::replacement(), scan.opts.regex));
            if let Some(with) = with {
                write(e, sel, with);
            }
            job::run(Then::Go { back: false });
        }
        Then::ReplaceAll => {}
    }
}

fn say_quietly(s: &str) {
    bar::note(s);
}

/// One write, so one Ctrl+Z takes it back.
fn write(e: HWND, range: (u32, u32), mut with: Vec<u16>) {
    with.push(0);
    select(e, range);
    send(e, EM_REPLACESEL, 1, with.as_ptr() as isize);
}

fn replaced(change: Result<Option<engine::Change>, engine::Trouble>) {
    match change {
        Ok(Some(c)) => {
            let n = c.count;
            write(edit(), (c.from, c.to), c.text);
            job::no_recount();
            titles();
            say(&tf!("Заменено: {n}", "Replaced: {n}", tw: "已取代：{n}", uk: "Замінено: {n}", es: "Reemplazadas: {n}", ja: "置換: {n}", pt: "Substituídas: {n}", zh: "已替换：{n}", de: "Ersetzt: {n}", fr: "Remplacées : {n}", tr: "Değiştirildi: {n}", ko: "바꿈: {n}"));
        }
        Ok(None) => say(not_found()),
        Err(engine::Trouble::TooLong) => say(t!("Результат слишком велик", "The result would be too large", tw: "結果過大", uk: "Результат завеликий", es: "El resultado sería demasiado grande", ja: "結果が大きすぎます", pt: "O resultado seria grande demais", zh: "结果过大", de: "Das Ergebnis wäre zu groß", fr: "Le résultat serait trop grand", tr: "Sonuç çok büyük olurdu", ko: "결과가 너무 큽니다")),
        Err(engine::Trouble::Stopped) => {}
    }
}

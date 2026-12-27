//! Date mode: how far apart two dates are, and the date an amount before or after the first.
use super::dates::{Date, between};
use super::ui::item;
use crate::gui::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use winrust_common::{t, tf};

pub const FIRST: usize = 320;
const SECOND: usize = 321;
const APART: usize = 322;
const YEARS: usize = 323; // then months, weeks, days
const MOVED: usize = 327;
const LABEL0: usize = 328;
pub const LAST: usize = LABEL0 + 9;

fn today() -> Date {
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut now) };
    let windows_sys::Win32::Foundation::SYSTEMTIME { wYear, wMonth, wDay, .. } = now;
    Date::new(wYear as i32, wMonth as u32, wDay as u32).unwrap_or(Date { year: 2000, month: 1, day: 1 })
}

fn labels() -> [&'static str; 9] {
    [
        t!("Первая дата (ГГГГ-ММ-ДД)", "First date (YYYY-MM-DD)", tw: "第一個日期 (YYYY-MM-DD)", uk: "Перша дата (РРРР-ММ-ДД)", es: "Primera fecha (AAAA-MM-DD)", pt: "Primeira data (AAAA-MM-DD)", de: "Erstes Datum (JJJJ-MM-TT)", fr: "Première date (AAAA-MM-JJ)"),
        t!("Вторая дата", "Second date", tw: "第二個日期", uk: "Друга дата", es: "Segunda fecha", pt: "Segunda data", de: "Zweites Datum", fr: "Seconde date"),
        t!("Между ними", "Between them", tw: "相距", uk: "Між ними", es: "Entre ambas", pt: "Entre as duas", de: "Dazwischen", fr: "Entre les deux"),
        t!("Прибавить к первой (минус — отнять)", "Add to the first (minus takes away)", tw: "加到第一個日期（負數為減）", uk: "Додати до першої (мінус — відняти)", es: "Sumar a la primera (menos resta)", pt: "Somar à primeira (menos subtrai)", de: "Zum ersten addieren (Minus zieht ab)", fr: "Ajouter à la première (moins retire)"),
        t!("лет", "years", tw: "年", uk: "років", es: "años", pt: "anos", de: "Jahre", fr: "ans"),
        t!("месяцев", "months", tw: "月", uk: "місяців", es: "meses", pt: "meses", de: "Monate", fr: "mois"),
        t!("недель", "weeks", tw: "週", uk: "тижнів", es: "semanas", pt: "semanas", de: "Wochen", fr: "semaines"),
        t!("дней", "days", tw: "日", uk: "днів", es: "días", pt: "dias", de: "Tage", fr: "jours"),
        t!("Получится", "That is", tw: "結果", uk: "Вийде", es: "Resultado", pt: "Resultado", de: "Ergibt", fr: "Résultat"),
    ]
}

fn weekday(d: Date) -> &'static str {
    match d.weekday() {
        0 => t!("понедельник", "Monday", tw: "星期一", uk: "понеділок", es: "lunes", pt: "segunda-feira", de: "Montag", fr: "lundi"),
        1 => t!("вторник", "Tuesday", tw: "星期二", uk: "вівторок", es: "martes", pt: "terça-feira", de: "Dienstag", fr: "mardi"),
        2 => t!("среда", "Wednesday", tw: "星期三", uk: "середа", es: "miércoles", pt: "quarta-feira", de: "Mittwoch", fr: "mercredi"),
        3 => t!("четверг", "Thursday", tw: "星期四", uk: "четвер", es: "jueves", pt: "quinta-feira", de: "Donnerstag", fr: "jeudi"),
        4 => t!("пятница", "Friday", tw: "星期五", uk: "п'ятниця", es: "viernes", pt: "sexta-feira", de: "Freitag", fr: "vendredi"),
        5 => t!("суббота", "Saturday", tw: "星期六", uk: "субота", es: "sábado", pt: "sábado", de: "Samstag", fr: "samedi"),
        _ => t!("воскресенье", "Sunday", tw: "星期日", uk: "неділя", es: "domingo", pt: "domingo", de: "Sonntag", fr: "dimanche"),
    }
}

pub fn create(h: HWND) {
    for (i, l) in labels().iter().enumerate() {
        ctl(h, "STATIC", l, 0, 0, LABEL0 + i);
    }
    let edit = |id: usize, limit: usize, first: &str| {
        let e = ctl(h, "EDIT", first, WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, id);
        send(e, EM_LIMITTEXT, limit, 0);
    };
    let now = today().text();
    edit(FIRST, 10, &now);
    edit(SECOND, 10, &now);
    for i in 0..4 {
        edit(YEARS + i, 8, "");
    }
    for id in [APART, MOVED] {
        ctl(h, "EDIT", "", (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32, 0, id);
    }
    update();
}

pub fn set_visible(on: bool) {
    for id in FIRST..=LAST {
        let h = item(id);
        if !h.is_null() {
            unsafe { ShowWindow(h, if on { SW_SHOW } else { SW_HIDE }) };
        }
    }
}

pub fn layout(h: HWND) {
    let (cx, _) = client(h);
    let (left, half) = (px(10), cx / 2);
    let put = |id: usize, x: i32, y: i32, w: i32, height: i32| place(item(id), x, px(y), w, px(height));
    put(LABEL0, left, 10, half - px(16), 20);
    put(LABEL0 + 1, half, 10, half - px(10), 20);
    put(FIRST, left, 32, half - px(20), 26);
    put(SECOND, half, 32, half - px(10), 26);
    put(LABEL0 + 2, left, 72, cx - px(20), 20);
    put(APART, left, 94, cx - px(20), 100);
    put(LABEL0 + 3, left, 206, cx - px(20), 20);
    let quarter = (cx - px(20)) / 4;
    for i in 0..4 {
        put(YEARS + i, left + i as i32 * quarter, 230, quarter - px(8), 26);
        put(LABEL0 + 4 + i, left + i as i32 * quarter, 260, quarter - px(8), 20);
    }
    put(LABEL0 + 8, left, 296, cx - px(20), 20);
    put(MOVED, left, 318, cx - px(20), 40);
}

fn update() {
    let bad = || t!("Нужна дата вида 2026-03-09.", "A date like 2026-03-09 is needed.", tw: "請輸入像 2026-03-09 的日期。", uk: "Потрібна дата на зразок 2026-03-09.", es: "Hace falta una fecha como 2026-03-09.", pt: "É preciso uma data como 2026-03-09.", de: "Ein Datum wie 2026-03-09 ist nötig.", fr: "Il faut une date comme 2026-03-09.").to_string();
    let first = Date::parse(&text(item(FIRST)));
    let apart = first.zip(Date::parse(&text(item(SECOND)))).map_or_else(bad, |(a, b)| {
        let x = between(a, b);
        tf!("Дней: {}\r\nЛет: {}, месяцев: {}, дней: {}\r\nРабочих дней (пн–пт, без праздников): {}\r\n{} — {}", "Days: {}\r\nYears: {}, months: {}, days: {}\r\nWorking days (Mon–Fri, holidays not counted out): {}\r\n{} — {}", tw: "天數：{}\r\n{} 年 {} 個月 {} 天\r\n工作日（週一至週五，未扣除假日）：{}\r\n{} — {}", uk: "Днів: {}\r\nРоків: {}, місяців: {}, днів: {}\r\nРобочих днів (пн–пт, без урахування свят): {}\r\n{} — {}", es: "Días: {}\r\nAños: {}, meses: {}, días: {}\r\nDías laborables (lun–vie, sin descontar festivos): {}\r\n{} — {}", pt: "Dias: {}\r\nAnos: {}, meses: {}, dias: {}\r\nDias úteis (seg–sex, sem descontar feriados): {}\r\n{} — {}", de: "Tage: {}\r\nJahre: {}, Monate: {}, Tage: {}\r\nArbeitstage (Mo–Fr, Feiertage nicht abgezogen): {}\r\n{} — {}", fr: "Jours : {}\r\nAns : {}, mois : {}, jours : {}\r\nJours ouvrés (lun–ven, fériés non déduits) : {}\r\n{} — {}", x.days, x.years, x.months, x.rest, x.working, weekday(a), weekday(b))
    });
    set_text(item(APART), &apart);
    let amounts: Option<Vec<i64>> = (0..4).map(|i| {
        let s = text(item(YEARS + i));
        let s = s.trim().replace('−', "-");
        if s.is_empty() { Some(0) } else { s.parse().ok() }
    }).collect();
    let moved = first.zip(amounts).and_then(|(d, n)| d.add(n[0], n[1], n[2], n[3])).map(|d| format!("{}, {}", d.text(), weekday(d)));
    set_text(item(MOVED), moved.as_deref().unwrap_or("—"));
}

pub fn command(id: usize, code: u32) {
    // the results are edits too: setting them must not come round again
    if code == EN_CHANGE && id != APART && id != MOVED {
        update();
    }
}

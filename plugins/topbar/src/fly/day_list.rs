//! The picked day's list under the month: events of the calendar files and reminders together. Three rows fit, the wheel
//! moves through the rest.

use super::*;
use crate::{ics::Item, rem::Rem};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Event(Item),
    Rem(usize), // of CalendarPage::reminders
}

thread_local! {
    static FIRST: Cell<usize> = const { Cell::new(0) };
    static WHEEL: Cell<i32> = const { Cell::new(0) };
}

/// Whole days first, then by time. Both lists come in that order.
fn merge(events: &[Item], rems: &[Rem]) -> Vec<Line> {
    let mut v: Vec<(Option<(i32, i32)>, Line)> = events.iter().map(|e| (e.from, Line::Event(e.clone()))).collect();
    v.extend(rems.iter().enumerate().map(|(i, r)| (Some((r.at.3, r.at.4)), Line::Rem(i))));
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// The rows in view, the number of the first one and of all.
pub(super) fn view(events: &[Item], rems: &[Rem]) -> (Vec<Line>, usize, usize) {
    let all = merge(events, rems);
    let first = FIRST.get().min(all.len().saturating_sub(REM_ROWS));
    FIRST.set(first);
    let total = all.len();
    (all.into_iter().skip(first).take(REM_ROWS).collect(), first, total)
}

/// The heading over the reminders: the picked day, with its name or kind when the user's file marks it. The name needs the
/// room of the word "Reminders".
pub(super) fn day_heading(picked: (i32, i32, i32), day: Option<&crate::days::Day>) -> String {
    let date = format!("{} {}", picked.2, month_title(picked.0, picked.1));
    let Some(day) = day else {
        return format!("{} · {date}", t!("Напоминания", "Reminders", ja: "リマインダー", pt: "Lembretes", zh: "提醒", es: "Recordatorios", tw: "提醒", uk: "Нагадування"));
    };
    let kind = if day.off {
        t!("Выходной", "Day off", ja: "休日", pt: "Dia de folga", zh: "休息日", es: "Día libre", de: "Freier Tag", fr: "Jour chômé", tr: "Tatil günü", tw: "休假日", ko: "쉬는 날", uk: "Вихідний")
    } else {
        t!("Рабочий день", "Working day", ja: "出勤日", pt: "Dia útil", zh: "工作日", es: "Día laborable", de: "Arbeitstag", fr: "Jour travaillé", tr: "İş günü", tw: "上班日", ko: "근무일", uk: "Робочий день")
    };
    format!("{date} · {}", if day.label.is_empty() { kind } else { &day.label })
}

/// Another day is shown from its first row.
pub(super) fn top() {
    FIRST.set(0);
    WHEEL.set(0);
}

/// The row in view that shows reminder `i`.
pub(super) fn row_of(i: usize) -> Option<usize> {
    calendar_page().lines.iter().position(|l| *l == Line::Rem(i))
}

/// The buttons of the rows in view.
pub(super) fn rects(page: &CalendarPage, w: i32) -> Vec<(RECT, Act)> {
    page.lines.iter().enumerate().filter_map(|(row, l)| match l { Line::Rem(i) => Some((row as i32, *i)), Line::Event(_) => None })
        .flat_map(|(row, i)| [(rem_del(w, row), Act::RemDel(i)), (quick_repeat::row_button(w, row), Act::RemRepeat(Some(i)))]).collect()
}

/// The wheel at `y` of the flyout; false: not over this list.
pub(super) fn wheel(y: i32, delta: i32) -> bool {
    if y < sc(CAL_H + 72) || y >= sc(NOTE_Y - 4) {
        return false;
    }
    let ticks = WHEEL.get() - delta;
    WHEEL.set(ticks % 120);
    if !quick_repeat::open() { // its menu belongs to a row
        FIRST.set(FIRST.get().saturating_add_signed((ticks / 120) as isize)); // view() keeps it within the list
    }
    true
}

pub(super) unsafe fn paint(dc: HDC, w: i32, page: &CalendarPage, f_small: HFONT, f_gs: HFONT) {
    let card = card();
    let hot = |a: Act| OVER.get() == Some(a);
    let g = |a: Act, rc: RECT| glow(dc, rc.top * 4096 + rc.left + 1_000_000, hot(a), rc, pal().bg, mix(pal().bg, pal().text, 0.12), sc(13));
    for (row, line) in page.lines.iter().enumerate() {
        let top = CAL_H + 74 + 30 * row as i32;
        let time = r(20, top, 64, top + 26);
        SelectObject(dc, f_small);
        let hidden = row == 0 && REM_PAST.get(); // the refusal of what was typed stands in its place
        let i = match line {
            Line::Event(_) if hidden => continue,
            Line::Event(e) => {
                if let Some((h, m)) = e.from {
                    text(dc, &format!("{h:02}:{m:02}"), time, pal().dim, DT_LEFT);
                } else {
                    let (x, y) = (sc(22), (time.top + time.bottom) / 2); // the whole day: a bar in the place of the time
                    fill(dc, RECT { left: x, top: y - sc(2), right: x + sc(26), bottom: y + sc(2) }, pal().accent, sc(4));
                }
                let title = if e.title.is_empty() { t!("(без названия)", "(no title)", ja: "(タイトルなし)", pt: "(sem título)", zh: "（无标题）", cs: "(bez názvu)", es: "(sin título)", de: "(ohne Titel)", fr: "(sans titre)", tr: "(başlıksız)", tw: "（無標題）", ko: "(제목 없음)", uk: "(без назви)") } else { &e.title };
                text(dc, title, r(66, top, w - 18, top + 26), pal().text, DT_LEFT);
                continue;
            }
            Line::Rem(i) => *i,
        };
        let Some(rm) = page.reminders.get(i) else { continue };
        let x = rem_del(w, row as i32);
        fill(dc, x, mix(card, pal().text, 0.08), sc(13)); // the delete button, visible without hover
        if !hidden {
            text(dc, &format!("{:02}:{:02}", rm.at.3, rm.at.4), time, if crate::rem::missed(rm.at, crate::rem::now()) { WARN } else { pal().accent }, DT_LEFT);
            text(dc, &rm.text, r(66, top, w - 78, top + 26), pal().text, DT_LEFT);
        }
        g(Act::RemDel(i), x);
        let again = quick_repeat::row_button(w, row as i32);
        g(Act::RemRepeat(Some(i)), again);
        SelectObject(dc, f_gs);
        text(dc, "\u{E711}", x, pal().dim, DT_CENTER);
        text(dc, "\u{E8EE}", again, if rm.repeat != crate::rem::Repeat::Never { pal().accent } else if hot(Act::RemRepeat(Some(i))) { pal().text } else { mix(pal().bg, pal().dim, 0.5) }, DT_CENTER);
    }
    SelectObject(dc, f_small);
    if page.lines_total > REM_ROWS {
        let more = page.lines_total - page.lines_first - page.lines.len();
        if more > 0 {
            text(dc, &format!("+{more}"), r(20, CAL_H + 74 + 30 * REM_ROWS as i32 - 4, w - 20, CAL_H + REM_H), pal().dim, DT_RIGHT);
        }
        let height = 30 * REM_ROWS as i32 - 4;
        let thumb = (height * REM_ROWS as i32 / page.lines_total as i32).max(12);
        let y = CAL_H + 74 + (height - thumb) * page.lines_first as i32 / (page.lines_total - REM_ROWS) as i32;
        fill(dc, r(w - 10, y, w - 7, y + thumb), pal().dim, sc(2));
    }
    if REM_PAST.get() {
        let why = if crate::rem::bad_time(&REM_TEXT.with_borrow(|t| t.clone())) {
            t!("Такого времени нет: часы от 0 до 23, минуты от 0 до 59", "No such time: hours are 0 to 23, minutes 0 to 59", ja: "その時刻はありません: 時は 0～23、分は 0～59 です", pt: "Esse horário não existe: horas de 0 a 23, minutos de 0 a 59", zh: "没有这个时间：小时为 0 至 23，分钟为 0 至 59", es: "Esa hora no existe: horas de 0 a 23, minutos de 0 a 59", de: "Diese Uhrzeit gibt es nicht: Stunden 0 bis 23, Minuten 0 bis 59", fr: "Cette heure n’existe pas : heures de 0 à 23, minutes de 0 à 59", tr: "Böyle bir saat yok: saat 0-23, dakika 0-59", tw: "沒有這個時間：小時為 0 至 23，分鐘為 0 至 59", uk: "Такого часу немає: години від 0 до 23, хвилини від 0 до 59")
        } else {
            t!("Это время уже прошло: выберите другое", "That time has already passed: pick a later one", ja: "その時刻は過ぎています: 後の時刻を指定してください", pt: "Esse horário já passou: escolha um mais tarde", zh: "该时间已过：请选择之后的时间", es: "Esa hora ya pasó: elige una más tarde", tw: "該時間已過：請選擇較晚的時間", uk: "Цей час уже минув: виберіть інший")
        };
        let rc = r(20, CAL_H + 74, if matches!(page.lines.first(), Some(Line::Rem(_))) { w - 78 } else { w - 20 }, CAL_H + 100);
        text(dc, why, rc, WARN, DT_LEFT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(from: Option<(i32, i32)>, title: &str) -> Item { Item { day: (2026, 12, 24), from, title: title.into() } }

    #[test]
    fn events_and_reminders_share_one_order_and_scroll() {
        let rem = |h| Rem { at: (2026, 12, 24, h, 0), text: String::new(), repeat: crate::rem::Repeat::Never };
        let events = [event(None, "day"), event(Some((9, 0)), "a"), event(Some((18, 30)), "b")];
        let rems = [rem(9), rem(12)];
        let all = [Line::Event(events[0].clone()), Line::Event(events[1].clone()), Line::Rem(0), Line::Rem(1), Line::Event(events[2].clone())];
        assert_eq!(merge(&events, &rems), all);
        top();
        assert_eq!(view(&events, &rems), (all[..3].to_vec(), 0, 5));
        assert!(!wheel(sc(CAL_H), -120) && !wheel(sc(NOTE_Y + 10), -120));
        assert!(wheel(sc(CAL_H + 80), -120));
        assert_eq!(view(&events, &rems), (all[1..4].to_vec(), 1, 5));
        wheel(sc(CAL_H + 80), -1200);
        assert_eq!(view(&events, &rems), (all[2..].to_vec(), 2, 5));
        assert_eq!(view(&events, &[]), (all[..2].iter().chain(&all[4..]).cloned().collect(), 0, 3)); // some were deleted
        top();
    }
}

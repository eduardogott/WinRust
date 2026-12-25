//! How often a reminder comes back: a button in the calendar's input row, another on every reminder. Its menu is one
//! surface inside the flyout, as the clock button's (`quick_time.rs`).
use super::*;
use crate::rem::{CHOICES, Rem, Repeat};

/// What the open menu is for: the reminder being typed, or one of the list.
#[derive(Clone)]
struct For {
    row: Option<Rem>,
    bottom: i32, // logical y the menu stands on
}

thread_local! {
    static OPEN: RefCell<Option<For>> = const { RefCell::new(None) };
    static DRAFT: Cell<Repeat> = const { Cell::new(Repeat::Never) }; // for the reminder being typed
}

const W: i32 = 150;
const RIGHT: i32 = CAL_W - 54;

fn label(r: Repeat) -> &'static str {
    match r {
        Repeat::Never => t!("Не повторять", "Does not repeat", ja: "繰り返さない", pt: "Não repetir", zh: "不重复", cs: "Neopakovat", es: "No repetir", de: "Nicht wiederholen", fr: "Ne pas répéter", tr: "Yineleme", tw: "不重複", ko: "반복 안 함", uk: "Не повторювати"),
        Repeat::Daily => t!("Каждый день", "Every day", ja: "毎日", pt: "Todos os dias", zh: "每天", cs: "Každý den", es: "Todos los días", de: "Jeden Tag", fr: "Tous les jours", tr: "Her gün", tw: "每天", ko: "매일", uk: "Щодня"),
        Repeat::Weekdays => t!("По будням", "Monday to Friday", ja: "平日", pt: "De segunda a sexta", zh: "周一至周五", cs: "Pondělí až pátek", es: "De lunes a viernes", de: "Montag bis Freitag", fr: "Du lundi au vendredi", tr: "Hafta içi", tw: "週一至週五", ko: "평일", uk: "У будні"),
        Repeat::Weekly => t!("Каждую неделю", "Every week", ja: "毎週", pt: "Toda semana", zh: "每周", cs: "Každý týden", es: "Cada semana", de: "Jede Woche", fr: "Toutes les semaines", tr: "Her hafta", tw: "每週", ko: "매주", uk: "Щотижня"),
        Repeat::Monthly(_) => t!("Каждый месяц", "Every month", ja: "毎月", pt: "Todo mês", zh: "每月", cs: "Každý měsíc", es: "Cada mes", de: "Jeden Monat", fr: "Tous les mois", tr: "Her ay", tw: "每月", ko: "매월", uk: "Щомісяця"),
        Repeat::Yearly(_) => t!("Каждый год", "Every year", ja: "毎年", pt: "Todo ano", zh: "每年", cs: "Každý rok", es: "Cada año", de: "Jedes Jahr", fr: "Tous les ans", tr: "Her yıl", tw: "每年", ko: "매년", uk: "Щороку"),
    }
}

pub(super) fn draft() -> Repeat { DRAFT.get() }

pub(super) fn reset_draft() { DRAFT.set(Repeat::Never); }

pub(super) fn open() -> bool { OPEN.with_borrow(Option::is_some) }

pub(super) fn dismiss() -> bool { OPEN.take().is_some() }

fn button() -> RECT { r(CAL_W - 136, CAL_H + 38, CAL_W - 106, CAL_H + 68) }

/// The button of reminder row `i`, before its delete button.
pub(super) fn row_button(w: i32, i: i32) -> RECT { r(w - 74, CAL_H + 74 + 30 * i, w - 48, CAL_H + 100 + 30 * i) }

fn choice(f: &For, i: usize) -> RECT {
    let y = f.bottom - (CHOICES.len() - i) as i32 * CTX_ROW;
    r(RIGHT - W, y, RIGHT, y + CTX_ROW)
}

/// The button beside the input field, or of reminder `row`: opens the menu, or closes it.
pub(super) fn toggle(row: Option<usize>) {
    if dismiss() {
        return;
    }
    let (row, bottom) = match row {
        None => (None, CAL_H + 28),
        Some(i) => {
            let Some(r) = calendar_page().reminders.get(i).cloned() else { return };
            (Some(r), CAL_H + 66 + 30 * day_list::row_of(i).unwrap_or(0) as i32)
        }
    };
    OPEN.set(Some(For { row, bottom }));
}

pub(super) fn pick(i: usize) {
    let (Some(f), Some(&repeat)) = (OPEN.take(), CHOICES.get(i)) else { return };
    match f.row {
        Some(row) if !row.repeat.is(repeat) => crate::rem::set_repeat(&row, repeat),
        Some(_) => {}
        None => {
            DRAFT.set(repeat);
            REM_PAST.set(false);
        }
    }
}

pub(super) fn hit(x: i32, y: i32) -> Option<(RECT, Act)> {
    let contains = |rc: RECT| x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom;
    OPEN.with_borrow(|o| match o {
        Some(f) => (0..CHOICES.len()).map(|i| (choice(f, i), Act::RemEvery(i))).find(|(rc, _)| contains(*rc)),
        None => contains(button()).then(|| (button(), Act::RemRepeat(None))),
    })
}

pub(super) unsafe fn paint(dc: HDC, glyph: HFONT, f_label: HFONT) {
    if CAL_MINI.get() { return; }
    let base = card();
    let accent = mix(base, pal().accent, 0.18);
    let set = draft() != Repeat::Never;
    let active = OVER.get() == Some(Act::RemRepeat(None)) || OPEN.with_borrow(|o| o.as_ref().is_some_and(|f| f.row.is_none()));
    fill(dc, button(), if active { accent } else { mix(base, pal().text, 0.06) }, sc(10));
    SelectObject(dc, glyph);
    text(dc, "\u{E8EE}", button(), if set { pal().accent } else { pal().text }, DT_CENTER);
    OPEN.with_borrow(|o| {
        let Some(f) = o else { return };
        let menu = RECT { bottom: choice(f, CHOICES.len() - 1).bottom, ..choice(f, 0) };
        // the grid's text batch was flushed before this, as for the clock button's menu
        draw::surface(dc, RECT { left: menu.left - sc(6), top: menu.top - sc(6), right: menu.right + sc(6), bottom: menu.bottom + sc(6) }, base, sc(12));
        SelectObject(dc, f_label);
        let now = f.row.as_ref().map_or(draft(), |r| r.repeat);
        for (i, &c) in CHOICES.iter().enumerate() {
            let rc = choice(f, i);
            if OVER.get() == Some(Act::RemEvery(i)) { fill(dc, rc, accent, sc(8)); }
            text(dc, label(c), RECT { left: rc.left + sc(12), right: rc.right - sc(4), ..rc }, if now.is(c) { pal().accent } else { pal().text }, DT_LEFT);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_sets_the_draft_and_stays_inside_the_panel() {
        toggle(None);
        assert!(open());
        for i in 0..CHOICES.len() {
            let rc = OPEN.with_borrow(|o| choice(o.as_ref().unwrap(), i));
            assert!(rc.top >= 0 && rc.left >= 0 && rc.right <= sc(CAL_W));
            assert!(hit(rc.left, rc.top).unwrap().1 == Act::RemEvery(i));
        }
        assert!(hit(button().left, button().top).is_none()); // a click beside the menu only closes it
        pick(1);
        assert!(!open() && draft() == Repeat::Daily);
        reset_draft();
        assert!(hit(button().left, button().top).unwrap().1 == Act::RemRepeat(None));
        pick(2); // no menu open: nothing to choose for
        assert_eq!(draft(), Repeat::Never);
    }
}

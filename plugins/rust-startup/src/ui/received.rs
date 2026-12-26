//! What the reading threads send, taken into the window.
use super::{SHOW, STATE, UNREAD, list, load, refill, repaint, state::State};
use winrust_common::tf;
use winrust_gui::gui::*;

/// What the reading threads send.
pub unsafe fn received(msg: u32, wp: WPARAM, lp: LPARAM) {
    // taken over in any case: a message of an older reading is freed too
    unsafe {
        match msg {
            load::LOADED => {
                let loaded = *Box::from_raw(lp as *mut load::Loaded);
                if load::current(wp) {
                    let unread = loaded.unread.iter().map(|s| s.label()).collect::<Vec<_>>().join(", ");
                    UNREAD.set(if unread.is_empty() { unread } else { tf!("не прочитано: {unread}", "could not read: {unread}", ja: "読み取れなかった項目: {unread}", pt: "não foi possível ler: {unread}", zh: "无法读取：{unread}", es: "no se pudo leer: {unread}", de: "nicht lesbar: {unread}", fr: "lecture impossible : {unread}", tr: "okunamayan: {unread}", tw: "無法讀取：{unread}", ko: "읽지 못함: {unread}", uk: "не прочитано: {unread}") });
                    let show = SHOW.take();
                    STATE.with_borrow_mut(|s| {
                        s.take(loaded.entries);
                        if show.is_some() {
                            s.chosen = show.clone();
                        }
                    });
                    refill();
                    if let Some(row) = show.and_then(|_| STATE.with_borrow(State::chosen_at)) {
                        list::choose(row);
                    }
                }
            }
            load::FRESH => {
                let fresh = *Box::from_raw(lp as *mut Vec<crate::seen::Key>);
                if load::current(wp) {
                    STATE.with_borrow_mut(|s| s.mark_fresh(fresh));
                    refill();
                    // nothing chosen yet: the first new one is what the user came for
                    if let Some(row) = STATE.with_borrow(|s| s.chosen.is_none().then(|| s.first_fresh()).flatten()) {
                        list::choose(row);
                    }
                }
            }
            load::ABOUT => {
                let (file, info) = *Box::from_raw(lp as *mut (String, crate::entry::info::Info));
                if load::current(wp) {
                    let image = (!STATE.with_borrow(|s| s.has_image(&file))).then(|| list::add_icon(info.small)).flatten();
                    STATE.with_borrow_mut(|s| {
                        s.learn(&file, &info, image);
                        s.arrange();
                    });
                    list::fill();
                    repaint();
                }
            }
            load::DONE if load::current(wp) => refill(),
            _ => {}
        }
    }
}

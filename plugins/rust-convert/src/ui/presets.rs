//! The list of ready choices: ours, then the user's own.
use super::*;
use crate::keep;
use convert_core::presets::{self as core, PRESETS};

/// (name, its options) in the order of the list, after "My own choice".
fn all() -> Vec<(String, Opts)> {
    let ours = PRESETS.iter().map(|p| (say(&format!("preset.{}", p.id)).to_string(), core::options(p.id).unwrap_or_default()));
    let own = STATE.with_borrow(|s| s.presets.clone());
    ours.chain(own).collect()
}

pub fn fill() {
    let c = item(PRESET);
    filling(|| {
        send(c, CB_RESETCONTENT, 0, 0);
        for name in std::iter::once(say("preset.none").to_string()).chain(all().into_iter().map(|p| p.0)) {
            send(c, CB_ADDSTRING, 0, w(&name).as_ptr() as isize);
        }
    });
    follow();
}

/// Points the list at the choice that is the same as the form, if one is.
pub fn follow() {
    let now = STATE.with_borrow(|s| s.opts.clone());
    let at = all().iter().position(|p| core::apply(&now, &p.1) == now).map_or(0, |i| i + 1);
    filling(|| send(item(PRESET), CB_SETCURSEL, at, 0));
    enable(PRESET_DELETE, at > PRESETS.len());
}

pub fn chosen() {
    let at = send(item(PRESET), CB_GETCURSEL, 0, 0).max(0) as usize;
    let Some((_, set)) = at.checked_sub(1).and_then(|i| all().into_iter().nth(i)) else { return follow() };
    let selected = files::selected();
    STATE.with_borrow_mut(|s| {
        s.opts = core::apply(&s.opts, &set);
        for (n, i) in s.items.iter_mut().enumerate() {
            if selected.contains(&n) || (selected.is_empty() && i.fits(set.get("out"))) {
                i.opts = core::apply(&i.opts, &set);
            }
        }
    });
    commands::again(&selected);
    form::fill();
    commands::refresh();
}

pub fn save(h: HWND) {
    let Some(name) = prompt(h, say("preset.name"), "") else { return };
    let name: String = name.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string();
    if name.is_empty() {
        return;
    }
    let list = STATE.with_borrow_mut(|s| {
        let o = core::OWN.iter().fold(s.opts.clone(), |mut o, k| {
            o.set(k, convert_core::opts::field(k).map_or("", |f| f.default()));
            o
        });
        s.presets.retain(|p| p.0 != name);
        s.presets.push((name, o));
        s.presets.clone()
    });
    keep::save_presets(&list);
    fill();
}

pub fn delete() {
    let at = send(item(PRESET), CB_GETCURSEL, 0, 0).max(0) as usize;
    let Some(own) = at.checked_sub(1 + PRESETS.len()) else { return };
    let list = STATE.with_borrow_mut(|s| {
        if own < s.presets.len() {
            s.presets.remove(own);
        }
        s.presets.clone()
    });
    keep::save_presets(&list);
    fill();
}

//! One page of options as controls. What the user changes goes to the chosen files at once.
use super::*;
use convert_core::{opts::{FIELDS, Field, Kind}, shown};
use windows_sys::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETLIMITTEXT};
use winrust_gui::theme;

/// The fields of the open page with their places in FIELDS.
pub fn fields() -> Vec<(usize, &'static Field)> {
    let page = STATE.with_borrow(|s| s.page);
    FIELDS.iter().enumerate().filter(|f| f.1.page == page).collect()
}

pub fn open_page(page: Page) {
    let h = main_window();
    let old = fields();
    STATE.with_borrow_mut(|s| s.page = page);
    filling(|| {
        for (i, _) in old {
            for id in [LABEL + i, CONTROL + i, BROWSE + i] {
                let c = item(id);
                if !c.is_null() {
                    unsafe { DestroyWindow(c) };
                }
            }
        }
        for (i, f) in fields() {
            let edit = WS_TABSTOP | ES_AUTOHSCROLL as u32;
            let mut made = vec![];
            if f.kind != Kind::Check {
                made.push(ctl(h, "STATIC", say(f.key), SS_NOPREFIX | 0x200, 0, LABEL + i)); // SS_CENTERIMAGE
            }
            made.push(match f.kind {
                Kind::Choice(_) => ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, CONTROL + i),
                Kind::Check => ctl(h, "BUTTON", say(f.key), WS_TABSTOP | (BS_AUTOCHECKBOX | BS_NOTIFY) as u32, 0, CONTROL + i),
                Kind::Text | Kind::File => ctl(h, "EDIT", "", edit, WS_EX_CLIENTEDGE, CONTROL + i),
            });
            if f.kind == Kind::File {
                made.push(ctl(h, "BUTTON", say("where.choose"), WS_TABSTOP, 0, BROWSE + i));
            }
            if matches!(f.kind, Kind::Text | Kind::File) {
                send(item(CONTROL + i), EM_SETLIMITTEXT, 2000, 0);
            }
            made.into_iter().for_each(theme::style_control);
        }
    });
    for (i, (p, _)) in PAGES.iter().enumerate() {
        set_kind(item(PAGE + i), if *p == page { KIND_ACCENT } else { KIND_FLAT });
        unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(item(PAGE + i), std::ptr::null(), 0) };
    }
    fill();
    hint(None);
    layout::layout(h);
}

/// Shows the options in the controls; `but` is the one the user is typing in.
pub fn fill_except(but: Option<usize>) {
    let opts = STATE.with_borrow(|s| s.opts.clone());
    filling(|| {
        for (i, f) in fields().into_iter().filter(|(i, _)| Some(*i) != but) {
            let (c, v) = (item(CONTROL + i), opts.get(f.key));
            match f.kind {
                Kind::Choice(_) => {
                    send(c, CB_RESETCONTENT, 0, 0);
                    let values = shown::values(f, &opts);
                    for v in &values {
                        send(c, CB_ADDSTRING, 0, w(crate::texts::value(f.key, v)).as_ptr() as isize);
                    }
                    send(c, CB_SETCURSEL, values.iter().position(|x| *x == v).unwrap_or(0), 0);
                }
                Kind::Check => _ = send(c, BM_SETCHECK, opts.on(f.key) as usize, 0),
                Kind::Text | Kind::File => {
                    if text(c) != v {
                        set_text(c, v);
                    }
                    if f.key == "crf" {
                        let usual = convert_core::args::quality(&opts).map_or(String::new(), |q| q.2.to_string());
                        send(c, EM_SETCUEBANNER, 1, w(&usual).as_ptr() as isize);
                    }
                }
            }
        }
    });
    for (i, f) in fields() {
        let on = shown::applies(f.key, &opts);
        [LABEL, CONTROL, BROWSE].into_iter().filter(|b| !item(b + i).is_null()).for_each(|b| enable(b + i, on));
    }
}

pub fn fill() {
    fill_except(None);
}

/// Under the form: what the field is about.
pub fn hint(field: Option<usize>) {
    let opts = STATE.with_borrow(|s| s.opts.clone());
    let mut t = field.map_or(String::new(), |i| say(&format!("{}?", FIELDS[i].key)).to_string());
    if let (Some("crf"), Some((best, worst, usual))) = (field.map(|i| FIELDS[i].key), convert_core::args::quality(&opts)) {
        t += &format!(" {} {usual}, {} {best}, {} {worst}.", say("usual"), say("best"), say("worst"));
    }
    set_text(item(HINT), &t);
}

fn change(i: usize, v: &str) {
    let key = FIELDS[i].key;
    let at = files::selected();
    STATE.with_borrow_mut(|s| {
        let all = at.is_empty();
        let mut to: Vec<&mut Opts> = s.items.iter_mut().enumerate().filter(|(n, i)| at.contains(n) || (all && (key != "out" || i.fits(v)))).map(|(_, i)| &mut i.opts).collect();
        to.push(&mut s.opts);
        for o in to {
            o.set(key, v);
            shown::settle(o);
        }
    });
    // a finished file with other options can be converted again
    commands::again(&at);
    fill_except(matches!(FIELDS[i].kind, Kind::Text | Kind::File).then_some(i));
    hint(Some(i));
    presets::follow();
    commands::refresh();
}

/// A control of the form reports something. False: it is none.
pub fn command(h: HWND, id: usize, code: u32) -> bool {
    if (BROWSE..BROWSE + FIELDS.len()).contains(&id) {
        let i = id - BROWSE;
        let filter = if FIELDS[i].key == "logo" { "*.png;*.jpg;*.webp|*.png;*.jpg;*.jpeg;*.webp;*.bmp||" } else { "*.srt;*.ass;*.vtt|*.srt;*.ass;*.ssa;*.vtt||" };
        if let Some(p) = open_file(h, filter) {
            set_text(item(CONTROL + i), &p.to_string_lossy());
        }
        return true;
    }
    if !(CONTROL..CONTROL + FIELDS.len()).contains(&id) {
        return false;
    }
    let (i, c) = (id - CONTROL, item(id));
    match (FIELDS[i].kind, code) {
        (Kind::Choice(_), CBN_SELCHANGE) => {
            let at = send(c, CB_GETCURSEL, 0, 0).max(0) as usize;
            let v = STATE.with_borrow(|s| shown::values(&FIELDS[i], &s.opts).get(at).copied());
            if let Some(v) = v {
                change(i, v);
            }
        }
        (Kind::Check, BN_CLICKED) => change(i, if send(c, BM_GETCHECK, 0, 0) == 1 { "1" } else { "" }),
        (Kind::Text | Kind::File, EN_CHANGE) => change(i, &text(c)),
        (Kind::Text | Kind::File, EN_SETFOCUS) | (Kind::Choice(_), CBN_SETFOCUS) | (Kind::Check, BN_SETFOCUS) => hint(Some(i)),
        _ => {}
    }
    true
}

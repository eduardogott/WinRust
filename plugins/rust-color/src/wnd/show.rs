//! From the state of `app` into the controls, and where they are.
use super::{controls::{hint, stay_label}, *};

thread_local! {
    /// Widths of the two buttons that are as wide as their texts.
    static WIDTHS: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    /// Where the controls are now: a new colour in the history moves nothing.
    static PLACED: std::cell::RefCell<Vec<[i32; 5]>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn rects(h: HWND) -> Layout {
    let (cx, cy) = client(h);
    let n = app::with(|a| a.store.list.len()).unwrap_or(0);
    // three rows at least: the list above does not jump with the first colours
    let history = |width| swatches::height(n, width).max(px(3 * 31 - 5));
    let (keys, clear) = WIDTHS.get();
    layout::layout(cx, cy, px, history, keys, clear)
}

pub fn arrange(h: HWND) {
    let wide = |id| {
        let b = item(id);
        if b.is_null() {
            return 0;
        }
        unsafe {
            let dc = GetDC(b);
            let n = draw::width(dc, &text(b), &draw::Font::new(theme::ui_face(), 9, 400));
            ReleaseDC(b, dc);
            n + px(24)
        }
    };
    WIDTHS.set((wide(KEYS), wide(CLEAR)));
    let l = rects(h);
    let to = [
        (PICK, l.pick), (EDIT, l.edit), (LESS, l.less), (SLIDER, l.slider), (MORE, l.more), (SHADE, l.shades), (LIST, l.list), (CLEAR, l.clear),
        (HISTORY, l.history), (STAY, l.stay), (KEYS, l.keys), (STATUS, l.status), (LABELS, l.type_label), (LABELS + 1, l.light_label),
        (LABELS + 2, l.format_label), (LABELS + 3, l.history_label),
        (FORMAT, RECT { bottom: l.format.top + px(320), ..l.format }), // with the part that drops down
    ].map(|(id, r)| [id as i32, r.left, r.top, r.right, r.bottom]);
    if PLACED.with_borrow(|p| p[..] == to) {
        return;
    }
    PLACED.set(to.to_vec());
    for [id, left, top, right, bottom] in to {
        let c = item(id as usize);
        if !c.is_null() {
            place(c, left, top, right - left, bottom - top);
        }
    }
    let list = item(LIST);
    let (cx, _) = client(list);
    send(list, LVM_SETCOLUMNWIDTH, 0, px(130) as isize);
    send(list, LVM_SETCOLUMNWIDTH, 1, (cx - px(130)).max(px(60)) as isize);
    // all anew: a control moved through another's old place takes a piece of its picture along
    unsafe { RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN) };
}

pub fn show_colour() {
    let Some((c, format, light)) = app::with(|a| (a.colour, a.store.settings.format, a.tone.percent())) else { return };
    let h = app::main_h();
    own(|| {
        let list = item(LIST);
        for (i, f) in FORMATS.iter().enumerate() {
            let mut t = w(&f.shown(c));
            let mut it: LVITEMW = unsafe { std::mem::zeroed() };
            it.iSubItem = 1;
            it.pszText = t.as_mut_ptr();
            send(list, LVM_SETITEMTEXTW, i, &it as *const _ as isize);
        }
        // not under the user's fingers
        if unsafe { GetFocus() } != item(EDIT) {
            set_text(item(EDIT), &format.text(c));
        }
        send(item(SLIDER), TBM_SETPOS, 1, light as isize);
        send(item(FORMAT), CB_SETCURSEL, FORMATS.iter().position(|f| *f == format).unwrap_or(0), 0);
        swatches::set(item(SHADE), shades(c).to_vec());
    });
    let l = rects(h);
    for r in [l.swatch].iter().chain(&l.contrast) {
        unsafe { InvalidateRect(h, r, 0) };
    }
}

pub fn show_history() {
    let v: Vec<Rgb> = app::with(|a| a.store.list.iter().map(|e| e.rgb).collect()).unwrap_or_default();
    unsafe { ShowWindow(item(CLEAR), if v.is_empty() { SW_HIDE } else { SW_SHOWNA }) };
    swatches::set(item(HISTORY), v);
    arrange(app::main_h());
}

pub fn show_stay() {
    set_text(item(STAY), &stay_label());
    unsafe { InvalidateRect(item(STAY), std::ptr::null(), 0) };
}

pub fn show_status() {
    let s = app::with(|a| a.status.0.clone()).unwrap_or_default();
    set_text(item(STATUS), if s.is_empty() { hint() } else { &s });
}

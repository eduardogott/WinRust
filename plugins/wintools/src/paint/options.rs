//! What is chosen in the bar and its menus: size, tolerance, parts of a shape, font, colours.
use super::bar::{self, Hit};
use super::shapes::Shape;
use super::sheet::set_tool;
use super::state::*;
use super::texts;
use super::tools::{TOOLS, Tool};
use crate::{gui::*, theme};
use std::cell::Cell;
use windows_sys::Win32::UI::Controls::Dialogs::*;

/// Command numbers: these plus the size, the tolerance or the part.
const SIZE: usize = 100;
const TOLERANCE: usize = 200;
const PARTS: usize = 400;
const SIZES: [i32; 12] = [1, 2, 3, 5, 8, 12, 16, 20, 24, 32, 48, 64];
const TOLERANCES: [i32; 6] = [0, 5, 10, 20, 40, 70];
const KINDS: [Parts; 3] = [Parts::Outline, Parts::Inside, Parts::Both];

/// The buttons that open the menus: 91..=94.
pub const MENUS: usize = 91;

thread_local!(static BAR: Cell<isize> = const { Cell::new(0) }); // the menus of the window and of the bar

/// Makes the menus and the buttons for them.
pub fn make(h: HWND) {
    let named = texts::menus();
    let mut all: Vec<(&str, Vec<(usize, String)>)> = named.iter().map(|(name, ids)| (*name, ids.iter().map(|id| (*id, texts::label(*id))).collect())).collect();
    all.push(("", SIZES.iter().map(|s| (SIZE + *s as usize, format!("{s} px"))).collect()));
    all.push(("", TOLERANCES.iter().map(|s| (TOLERANCE + *s as usize, format!("{s}%"))).collect()));
    all.push(("", KINDS.iter().enumerate().map(|(i, p)| (PARTS + i, bar::part_name(*p).to_string())).collect()));
    let items: Vec<Vec<Item>> = all.iter().map(|(_, v)| v.iter().map(|(id, s)| (*id, s.as_str())).collect()).collect();
    let refs: Vec<(&str, &[Item])> = all.iter().zip(&items).map(|((name, _), v)| (*name, v.as_slice())).collect();
    menu(h, &refs);
    // they open from buttons, not from a bar of Windows
    unsafe {
        let m = GetMenu(h);
        BAR.set(m as isize);
        (3..7).for_each(|i| theme::mark_checkable_menu(GetSubMenu(m, i)));
        SetMenu(h, std::ptr::null_mut());
    }
    for (i, (name, _)) in named.iter().enumerate() {
        set_kind(ctl(h, "BUTTON", name, BS_PUSHBUTTON as u32, 0, MENUS + i), KIND_FLAT);
    }
}

pub fn end() {
    unsafe { DestroyMenu(BAR.take() as HMENU) };
}

pub fn layout(h: HWND) {
    for i in 0..4 {
        place(unsafe { GetDlgItem(h, (MENUS + i) as i32) }, px(6) + i as i32 * px(94), px(3), px(90), px(bar::ROW - 6));
    }
}

fn sync() {
    let Some((size, tolerance, parts, grid)) = with(|a| (a.size(), a.tolerance, a.parts, a.grid)) else { return };
    let check = |id: usize, on: bool| unsafe { CheckMenuItem(BAR.get() as HMENU, id as u32, MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED }) };
    SIZES.iter().for_each(|s| _ = check(SIZE + *s as usize, *s == size));
    TOLERANCES.iter().for_each(|s| _ = check(TOLERANCE + *s as usize, *s == tolerance));
    KINDS.iter().enumerate().for_each(|(i, p)| _ = check(PARTS + i, *p == parts));
    check(texts::GRID, grid);
}

/// Opens one of the menus under `r`, a part of the window.
fn drop_menu(i: usize, r: &RECT) {
    sync();
    let h = main_h();
    let mut p = POINT { x: r.left, y: r.bottom + px(2) };
    unsafe {
        windows_sys::Win32::Graphics::Gdi::ClientToScreen(h, &mut p);
        let sub = GetSubMenu(BAR.get() as HMENU, i as i32);
        theme::menu_bg(sub);
        TrackPopupMenu(sub, TPM_LEFTALIGN | TPM_TOPALIGN, p.x, p.y, 0, h, std::ptr::null());
        SetFocus(sheet());
    }
}

pub fn open_menu(i: usize) {
    let x = px(6) + i as i32 * px(94);
    drop_menu(i, &RECT { left: x, top: px(3), right: x + px(90), bottom: px(bar::ROW - 3) });
}

/// A choice from the menus of the bar.
pub fn choice(id: usize) {
    with(|a| match id {
        400.. => a.parts = KINDS.get(id - PARTS).copied().unwrap_or(a.parts),
        200..400 => a.tolerance = (id - TOLERANCE) as i32,
        100..200 => set_size(a, (id - SIZE) as i32),
        _ => {}
    });
    tools_redraw();
}

fn set_size(a: &mut App, size: i32) {
    if a.tool.sized() {
        a.sizes[a.tool.slot()] = size.clamp(1, 64);
    }
}

pub fn size_step(up: bool) {
    with(|a| {
        let now = a.size();
        let next = if up { SIZES.into_iter().find(|s| *s > now) } else { SIZES.into_iter().rev().find(|s| *s < now) };
        set_size(a, next.unwrap_or(now));
    });
    tools_redraw();
}

/// Windows' own window for the colour of one button.
fn edit_colour(i: usize) {
    let Some((now, mut custom)) = with(|a| (a.colours[i], a.custom)) else { return };
    let mut c: CHOOSECOLORW = unsafe { std::mem::zeroed() };
    c.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    c.hwndOwner = main_h();
    c.rgbResult = bar::gdi(now);
    c.lpCustColors = custom.as_mut_ptr();
    c.Flags = CC_RGBINIT | CC_FULLOPEN;
    let ok = unsafe { ChooseColorW(&mut c) } != 0;
    with(|a| {
        a.custom = custom;
        if ok {
            a.colours[i] = bar::from_gdi(c.rgbResult);
        }
    });
    tools_redraw();
}

/// A button of the mouse (0 left, 1 right) on the bar.
pub fn click(h: HWND, at: (i32, i32), button: usize) {
    let width = client(h).0;
    let Some(what) = bar::hit(width, at) else { return };
    let r = bar::places(width).into_iter().find(|(w, _)| *w == what).map(|(_, r)| r);
    let Some((tool, r)) = with(|a| a.tool).zip(r) else { return };
    match what {
        Hit::Tool(i) if button == 0 => set_tool(TOOLS[i].0),
        Hit::Palette(i) => {
            with(|a| a.colours[button] = bar::PALETTE[i]);
            tools_redraw();
        }
        Hit::Colour(i) => edit_colour(i),
        Hit::More => edit_colour(button),
        Hit::Size if tool.sized() => drop_menu(4, &r),
        Hit::Option => match tool {
            Tool::Fill => drop_menu(5, &r),
            Tool::Text => {
                if let Some(f) = super::text::choose(h, with(|a| a.font).flatten()) {
                    with(|a| a.font = Some(f));
                    tools_redraw();
                }
            }
            Tool::Shape(Shape::Rect | Shape::Round | Shape::Ellipse) => drop_menu(6, &r),
            _ => {}
        },
        _ => {}
    }
}

/// The mouse is over this part of the bar, or over none.
pub fn hover(h: HWND, at: Option<(i32, i32)>) {
    let hot = at.and_then(|p| bar::hit(client(h).0, p));
    let new = with(|a| std::mem::replace(&mut a.hot, hot) != hot);
    if new == Some(true) {
        tools_redraw();
        status();
    }
}

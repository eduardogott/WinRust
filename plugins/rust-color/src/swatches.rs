//! A row or a grid of colours to click: the shades and the history. One child window each, used with the mouse or the
//! arrow keys; it tells its parent through WM_COMMAND (id, one of the codes below).
use crate::colour::{Rgb, nearest};
use std::{cell::RefCell, collections::HashMap, ptr::{null, null_mut}};
use winrust_common::style::{self, pal};
use winrust_gui::{draw, gui::*, theme};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
};

/// Clicked, Space (Enter reaches the parent as IDOK).
pub const USE: u32 = 1;
/// Delete on the selected one.
pub const REMOVE: u32 = 2;
/// Another one is under the pointer or selected: the parent may show its name.
pub const LOOK: u32 = 3;

#[derive(Default)]
struct Cells {
    colours: Vec<Rgb>,
    at: usize,
    hover: Option<usize>,
    /// One row over the whole width; else squares of a fixed size.
    stretch: bool,
    /// Shown while there is nothing.
    empty: &'static str,
}

thread_local! {
    static ALL: RefCell<HashMap<isize, Cells>> = RefCell::new(HashMap::new());
}

fn with<R>(h: HWND, f: impl FnOnce(&mut Cells) -> R) -> Option<R> {
    ALL.with_borrow_mut(|m| m.get_mut(&(h as isize)).map(f))
}

/// Side and distance of the squares at 100 %.
const SIDE: i32 = 26;
const GAP: i32 = 5;

/// The rectangles of `n` colours in `width` x `height` pixels.
fn places(n: usize, width: i32, height: i32, stretch: bool, side: i32, gap: i32) -> Vec<RECT> {
    if stretch {
        let n = n as i32;
        return (0..n).map(|i| RECT { left: width * i / n, top: 0, right: width * (i + 1) / n, bottom: height }).collect();
    }
    let cols = per_row(width, side, gap) as i32;
    (0..n as i32)
        .map(|i| {
            let (x, y) = (i % cols * (side + gap), i / cols * (side + gap));
            RECT { left: x, top: y, right: x + side, bottom: y + side }
        })
        .collect()
}

fn per_row(width: i32, side: i32, gap: i32) -> usize {
    ((width + gap) / (side + gap)).max(1) as usize
}

/// Height for `n` squares in `width`.
pub fn height(n: usize, width: i32) -> i32 {
    let (side, gap) = (px(SIDE), px(GAP));
    n.div_ceil(per_row(width, side, gap)) as i32 * (side + gap) - gap
}

/// Where an arrow key leads.
fn step(at: usize, n: usize, cols: usize, vk: u16) -> usize {
    let last = n.saturating_sub(1);
    match vk {
        VK_LEFT => at.saturating_sub(1),
        VK_RIGHT => (at + 1).min(last),
        VK_UP => if at >= cols { at - cols } else { at },
        VK_DOWN => if at + cols <= last { at + cols } else { at },
        VK_HOME => 0,
        _ => last,
    }
}

fn layout(h: HWND) -> Vec<RECT> {
    let (cx, cy) = client(h);
    with(h, |c| places(c.colours.len(), cx, cy, c.stretch, px(SIDE), px(GAP))).unwrap_or_default()
}

pub fn create(parent: HWND, id: usize, stretch: bool, empty: &'static str) -> HWND {
    let class = w("winrust-color-cells");
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    let h = ctl(parent, "winrust-color-cells", "", WS_TABSTOP, 0, id);
    ALL.with_borrow_mut(|m| m.insert(h as isize, Cells { stretch, empty, ..Default::default() }));
    h
}

pub fn set(h: HWND, colours: Vec<Rgb>) {
    let changed = with(h, |c| {
        let changed = c.colours != colours;
        c.at = c.at.min(colours.len().saturating_sub(1));
        c.hover = c.hover.filter(|i| *i < colours.len());
        c.colours = colours;
        changed
    });
    if changed == Some(true) {
        redraw(h);
    }
}

pub fn select(h: HWND, i: usize) {
    with(h, |c| c.at = i.min(c.colours.len().saturating_sub(1)));
    redraw(h);
}

pub fn selected(h: HWND) -> Option<Rgb> {
    with(h, |c| c.colours.get(c.at).copied()).flatten()
}

/// The one the user looks at: under the pointer, else the selected one while this window has the focus.
pub fn looked_at(h: HWND) -> Option<Rgb> {
    let focus = unsafe { GetFocus() } == h;
    with(h, |c| c.hover.or(focus.then_some(c.at)).and_then(|i| c.colours.get(i).copied())).flatten()
}

/// The screen point below the selected one, for a menu from the keyboard.
pub fn menu_point(h: HWND) -> POINT {
    let at = with(h, |c| c.at).unwrap_or(0);
    let r = layout(h).get(at).copied().unwrap_or(RECT { left: 0, top: 0, right: 0, bottom: 0 });
    let mut p = POINT { x: r.left, y: r.bottom };
    unsafe { ClientToScreen(h, &mut p) };
    p
}

/// Selects the colour at a screen point. false: there is none.
pub fn select_at(h: HWND, mut p: POINT) -> bool {
    unsafe { ScreenToClient(h, &mut p) };
    let hit = layout(h).iter().position(|r| draw::inside(r, (p.x, p.y)));
    if let Some(i) = hit {
        select(h, i);
    }
    hit.is_some()
}

fn redraw(h: HWND) {
    unsafe { InvalidateRect(h, null(), 0) };
}

fn tell(h: HWND, code: u32) {
    if code == LOOK {
        // what a screen reader says for this control
        let name = looked_at(h).map(|c| format!("#{:06X} {}", c.hex(), nearest(c).0)).unwrap_or_default();
        set_text(h, &name);
    }
    unsafe {
        let id = GetDlgCtrlID(h) as usize;
        SendMessageW(GetParent(h), WM_COMMAND, id | (code as usize) << 16, h as isize);
    }
}

fn paint(h: HWND) {
    let places = layout(h);
    let focus = unsafe { GetFocus() } == h;
    draw::paint(h, |dc, r| {
        let p = pal();
        draw::fill(dc, &r, p.bg);
        with(h, |c| {
            if c.colours.is_empty() {
                let f = draw::Font::new(theme::ui_face(), 9, 400);
                draw::text(dc, c.empty, r, p.dim, &f, DT_WORDBREAK);
            }
            for (i, (&colour, &at)) in c.colours.iter().zip(&places).enumerate() {
                let chosen = focus && i == c.at;
                let border = if chosen || c.hover == Some(i) { p.text } else if c.stretch { colour.colorref() } else { p.line };
                let radius = if c.stretch || style::style().square() { 0 } else { px(6) };
                draw::round(dc, &at, radius, colour.colorref(), Some(border));
                if chosen {
                    // a second line inside, in the colour that shows on this one
                    let d = px(2).max(2);
                    let inner = RECT { left: at.left + d, top: at.top + d, right: at.right - d, bottom: at.bottom - d };
                    draw::round(dc, &inner, radius, colour.colorref(), Some(draw::on(colour.colorref())));
                }
            }
        });
    });
}

fn hover(h: HWND, at: Option<(i32, i32)>) {
    let hit = at.and_then(|p| layout(h).iter().position(|r| draw::inside(r, p)));
    if with(h, |c| std::mem::replace(&mut c.hover, hit) != hit) == Some(true) {
        redraw(h);
        tell(h, LOOK);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(h),
        WM_GETDLGCODE => return DLGC_WANTARROWS as LRESULT,
        WM_SETFOCUS | WM_KILLFOCUS => {
            redraw(h);
            tell(h, LOOK);
        }
        WM_MOUSEMOVE => {
            draw::track_leave(h);
            hover(h, Some(draw::point(lp)));
        }
        WM_MOUSELEAVE => hover(h, None),
        WM_LBUTTONDOWN => {
            unsafe { SetFocus(h) };
            if let Some(i) = layout(h).iter().position(|r| draw::inside(r, draw::point(lp))) {
                select(h, i);
                tell(h, USE);
            }
        }
        WM_KEYDOWN => match wp as u16 {
            vk @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END) => {
                let (cx, _) = client(h);
                with(h, |c| {
                    let cols = if c.stretch { c.colours.len().max(1) } else { per_row(cx, px(SIDE), px(GAP)) };
                    c.at = step(c.at, c.colours.len(), cols, vk);
                });
                redraw(h);
                tell(h, LOOK);
            }
            VK_SPACE => tell(h, USE),
            VK_DELETE => tell(h, REMOVE),
            _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
        },
        WM_NCDESTROY => {
            ALL.with_borrow_mut(|m| m.remove(&(h as isize)));
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_wrap_and_a_row_fills_the_width() {
        let v = places(5, 100, 60, false, 26, 5);
        assert_eq!((v[2].left, v[2].top, v[3].left, v[3].top), (62, 0, 0, 31));
        assert!(v.iter().all(|r| r.right <= 100));
        let v = places(11, 300, 28, true, 26, 5);
        assert_eq!((v[0].left, v[10].right), (0, 300));
        assert!(v.windows(2).all(|p| p[0].right == p[1].left));
        assert_eq!(places(3, 5, 60, false, 26, 5)[2].top, 62, "narrower than one: a column");
        assert!(places(0, 100, 10, true, 26, 5).is_empty());
    }

    #[test]
    fn arrows_stay_inside() {
        // 7 in rows of 3
        assert_eq!(step(0, 7, 3, VK_LEFT), 0);
        assert_eq!(step(6, 7, 3, VK_RIGHT), 6);
        assert_eq!((step(4, 7, 3, VK_UP), step(1, 7, 3, VK_UP)), (1, 1));
        assert_eq!((step(3, 7, 3, VK_DOWN), step(5, 7, 3, VK_DOWN)), (6, 5));
        assert_eq!((step(3, 7, 3, VK_HOME), step(3, 7, 3, VK_END)), (0, 6));
        for k in [VK_LEFT, VK_RIGHT, VK_UP, VK_END] {
            assert_eq!(step(0, 0, 3, k), 0);
        }
        assert_eq!((step(4, 11, 11, VK_UP), step(4, 11, 11, VK_DOWN)), (4, 4)); // one row
    }
}

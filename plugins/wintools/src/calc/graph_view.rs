//! Graph mode: four formulas above a canvas of its own window class. Wheel or +/- zoom, drag or arrows move, the
//! mouse traces the values, Home goes back.
use super::eval::show;
use super::graph::{Formula, View, lines};
use super::ui::item;
use crate::{anim::mix, draw, gui::*};
use std::cell::RefCell;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}};
use winrust_common::{style::pal, t};

pub const COUNT: usize = 4;
pub const FORMULA0: usize = 300;
pub const DEGREES: usize = FORMULA0 + COUNT;
const CANVAS: usize = DEGREES + 1;
const NAME0: usize = CANVAS + 1;
const CLASS: &str = "wintools-graph";
/// 0x00BBGGRR, readable on dark and light.
const COLOURS: [u32; COUNT] = [0x00E0_8A2F, 0x0030_50E0, 0x0030_A040, 0x00C0_40B0];
const NAMES: [&str; COUNT] = ["y1", "y2", "y3", "y4"];

struct State {
    view: View,
    /// None: empty; Some(None): not understood.
    formulas: [Option<Option<Formula>>; COUNT],
    mouse: Option<(i32, i32)>,
    drag: Option<(i32, i32)>,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { view: View::HOME, formulas: [None, None, None, None], mouse: None, drag: None }) };
}

pub fn create(h: HWND) {
    let class = w(CLASS);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(canvas), hInstance: windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_CROSS), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    for (i, name) in NAMES.iter().enumerate() {
        ctl(h, "STATIC", &format!("{name} ="), 0, 0, NAME0 + i);
        let e = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, FORMULA0 + i);
        send(e, EM_LIMITTEXT, 200, 0);
    }
    ctl(h, "BUTTON", t!("Градусы", "Degrees", tw: "角度制", uk: "Градуси", es: "Grados", pt: "Graus", de: "Grad", fr: "Degrés"), WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, DEGREES);
    ctl(h, CLASS, "", WS_TABSTOP, WS_EX_CLIENTEDGE, CANVAS);
    set_text(item(FORMULA0), "sin(x)");
}

pub fn set_visible(on: bool) {
    let ids = (0..COUNT).flat_map(|i| [FORMULA0 + i, NAME0 + i]).chain([DEGREES, CANVAS]);
    for id in ids {
        unsafe { ShowWindow(item(id), if on { SW_SHOW } else { SW_HIDE }) };
    }
    if on {
        read();
    }
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let half = cx / 2;
    for i in 0..COUNT as i32 {
        let (x, y) = (px(6) + (i % 2) * half, px(6) + (i / 2) * px(30));
        place(item(NAME0 + i as usize), x, y + px(4), px(30), px(20));
        place(item(FORMULA0 + i as usize), x + px(32), y, half - px(42), px(26));
    }
    place(item(DEGREES), px(6), px(68), px(160), px(22));
    place(item(CANVAS), px(4), px(94), cx - px(8), cy - px(98));
}

/// The formulas as they are typed now.
fn read() {
    let radians = send(item(DEGREES), BM_GETCHECK, 0, 0) == 0;
    let comma = winrust_common::numbers::decimal_comma();
    let formulas = std::array::from_fn(|i| {
        let s = text(item(FORMULA0 + i));
        (!s.trim().is_empty()).then(|| Formula::new(&s, comma, radians))
    });
    STATE.with_borrow_mut(|s| s.formulas = formulas);
    redraw();
}

fn redraw() {
    unsafe { InvalidateRect(item(CANVAS), std::ptr::null(), 0) };
}

pub fn command(_: HWND, id: usize, code: u32) {
    if (id == DEGREES && code == BN_CLICKED) || (id < DEGREES && code == EN_CHANGE) {
        read();
    }
}

fn line(dc: HDC, points: &[(i32, i32)], colour: u32, width: i32) {
    let points: Vec<POINT> = points.iter().map(|&(x, y)| POINT { x, y }).collect();
    unsafe {
        let pen = CreatePen(PS_SOLID, width, colour);
        let old = SelectObject(dc, pen);
        Polyline(dc, points.as_ptr(), points.len() as i32);
        // a lone point draws nothing as a line
        if let [p] = points[..] {
            SetPixel(dc, p.x, p.y, colour);
        }
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}

/// Six digits are enough to read a value off a curve.
fn short(v: f64) -> String {
    show(format!("{v:.5e}").parse().unwrap_or(v))
}

/// Text in a box no wider than itself: it must not cover what is drawn beside it.
fn words(dc: HDC, s: &str, x: i32, y: i32, colour: u32, font: &draw::Font, back: Option<u32>) {
    let r = RECT { left: x, top: y, right: x + draw::width(dc, s, font) + px(2), bottom: y + px(17) };
    if let Some(back) = back {
        draw::fill(dc, &r, back);
    }
    draw::text(dc, s, r, colour, font, DT_LEFT | DT_SINGLELINE);
}

fn paint(dc: HDC, r: RECT, s: &State) {
    let p = pal();
    let v = s.view;
    let (width, height) = (r.right, r.bottom);
    draw::fill(dc, &r, p.bg);
    let font = draw::Font::new(crate::theme::ui_face(), 9, 400);
    let (faint, soft) = (mix(p.bg, p.text, 0.12), mix(p.bg, p.text, 0.6));
    let step = v.step(px(64) as f64);
    let axis_x = (v.px(0.0) as i32).clamp(0, width - px(40));
    let axis_y = (v.py(0.0) as i32).clamp(0, height - px(16));
    for x in v.marks(v.x_at(0.0), v.x_at(width as f64), step) {
        let at = v.px(x) as i32;
        let zero = x.abs() < step / 2.0;
        line(dc, &[(at, 0), (at, height)], if zero { soft } else { faint }, 1);
        if !zero {
            words(dc, &short(x), at + px(2), axis_y, soft, &font, None);
        }
    }
    for y in v.marks(v.y_at(height as f64), v.y_at(0.0), step) {
        let at = v.py(y) as i32;
        line(dc, &[(0, at), (width, at)], if y.abs() < step / 2.0 { soft } else { faint }, 1);
        words(dc, &short(y), axis_x + px(3), at - px(17), soft, &font, None);
    }
    let traced = s.mouse.filter(|_| s.drag.is_none()).map(|m| (m.0, v.x_at(m.0 as f64)));
    let mut top = px(6);
    let mut say = |text: &str, colour: u32| {
        words(dc, text, px(8), top, colour, &font, Some(p.bg));
        top += px(18);
    };
    if let Some((column, x)) = traced {
        line(dc, &[(column, 0), (column, height)], mix(p.bg, p.text, 0.35), 1);
        say(&format!("x = {}", short(x)), p.text);
    }
    let mut dots = vec![];
    for (i, f) in s.formulas.iter().enumerate() {
        let Some(f) = f else { continue };
        let Some(f) = f else {
            say(&format!("{}: {}", NAMES[i], t!("не понять", "not understood", tw: "無法解讀", uk: "незрозуміло", es: "no se entiende", pt: "não compreendido", de: "nicht verstanden", fr: "incompris")), COLOURS[i]);
            continue;
        };
        for piece in lines(f, &v) {
            line(dc, &piece, COLOURS[i], px(2));
        }
        match traced.map(|t| (t.0, f.at(t.1))) {
            Some((column, Some(y))) => {
                say(&format!("{} = {}", NAMES[i], short(y)), COLOURS[i]);
                dots.push((column, v.py(y), COLOURS[i]));
            }
            Some((_, None)) => say(&format!("{} —", NAMES[i]), COLOURS[i]),
            None => say(NAMES[i], COLOURS[i]),
        }
    }
    for (x, y, colour) in dots {
        if (0.0..height as f64).contains(&y) {
            let y = y as i32;
            draw::round(dc, &RECT { left: x - px(4), top: y - px(4), right: x + px(4), bottom: y + px(4) }, px(8), colour, None);
        }
    }
}

fn key(h: HWND, key: u16) {
    let (cx, cy) = client(h);
    let step = px(40) as f64;
    STATE.with_borrow_mut(|s| {
        let middle = (cx as f64 / 2.0, cy as f64 / 2.0);
        match key {
            VK_LEFT => s.view.drag(step, 0.0),
            VK_RIGHT => s.view.drag(-step, 0.0),
            VK_UP => s.view.drag(0.0, step),
            VK_DOWN => s.view.drag(0.0, -step),
            VK_ADD | VK_OEM_PLUS => s.view.zoom(middle.0, middle.1, 1.25),
            VK_SUBTRACT | VK_OEM_MINUS => s.view.zoom(middle.0, middle.1, 0.8),
            VK_HOME => s.view = View { width: s.view.width, height: s.view.height, ..View::HOME },
            _ => {}
        }
    });
    redraw();
}

unsafe extern "system" fn canvas(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => draw::paint(h, |dc, r| {
            draw::buffered(dc, r, |dc, r| {
                STATE.with_borrow_mut(|s| {
                    (s.view.width, s.view.height) = (r.right as f64, r.bottom as f64);
                    paint(dc, r, s);
                })
            })
        }),
        WM_ERASEBKGND => return 1,
        WM_GETDLGCODE => return DLGC_WANTARROWS as LRESULT,
        WM_LBUTTONDOWN => {
            unsafe {
                SetFocus(h);
                SetCapture(h);
            }
            STATE.with_borrow_mut(|s| s.drag = Some(draw::point(lp)));
        }
        WM_MOUSEMOVE => {
            let now = draw::point(lp);
            STATE.with_borrow_mut(|s| {
                if let Some(was) = s.drag {
                    s.view.drag((now.0 - was.0) as f64, (now.1 - was.1) as f64);
                    s.drag = Some(now);
                }
                s.mouse = Some(now);
            });
            unsafe { InvalidateRect(h, std::ptr::null(), 0) };
        }
        // releasing sends WM_CAPTURECHANGED, which ends the drag
        WM_LBUTTONUP => {
            unsafe { ReleaseCapture() };
        }
        WM_CAPTURECHANGED => STATE.with_borrow_mut(|s| s.drag = None),
        WM_MOUSEWHEEL => {
            let (x, y) = draw::point(lp);
            let mut p = POINT { x, y };
            unsafe { ScreenToClient(h, &mut p) };
            let notches = (wp >> 16) as u16 as i16 as f64 / 120.0;
            STATE.with_borrow_mut(|s| s.view.zoom(p.x as f64, p.y as f64, 1.25f64.powf(notches.clamp(-8.0, 8.0))));
            unsafe { InvalidateRect(h, std::ptr::null(), 0) };
        }
        WM_KEYDOWN => key(h, wp as u16),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

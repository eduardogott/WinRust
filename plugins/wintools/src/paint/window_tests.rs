//! The real window, off the screen's sight: strokes with the mouse's own messages, undo, files, and selections.
use super::canvas::{Area, BLACK, Canvas, WHITE};
use super::commands::{self, command, hold, load, write};
use super::shapes::Shape;
use super::state::*;
use super::tools::Tool;
use super::{files, proc, sheet, text, texts};
use crate::{gui::*, testing::{alone, pump, shot}};
use std::path::PathBuf;

const RED: u32 = 0xFFED_1C24;

fn start() -> HWND {
    files::com_init();
    let h = window("wintools-paint-test", "", 1230, 850, proc, MAIN, 0);
    crate::theme::attach(h);
    unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    pump(|| true);
    h
}

/// Where a pixel of the picture is in the window, as a message has it.
fn at(p: (i32, i32)) -> isize {
    let a = with(|a| a.view.on_screen(Area::new(p.0, p.1, 1, 1))).unwrap();
    let (x, y) = (a.x + a.w / 2, a.y + a.h / 2);
    ((y as u16 as u32) << 16 | x as u16 as u32) as isize
}

fn stroke(points: &[(i32, i32)], right: bool, keys: usize) {
    let (down, up, held) = if right { (WM_RBUTTONDOWN, WM_RBUTTONUP, 2) } else { (WM_LBUTTONDOWN, WM_LBUTTONUP, 1) };
    let s = super::state::sheet();
    send(s, down, held | keys, at(points[0]));
    points.iter().for_each(|p| _ = send(s, WM_MOUSEMOVE, held | keys, at(*p)));
    send(s, up, keys, at(points[points.len() - 1]));
}

fn get(x: i32, y: i32) -> u32 {
    with(|a| a.canvas.get(x, y)).flatten().unwrap()
}

fn picture() -> Canvas {
    with(|a| a.canvas.clone()).unwrap()
}

fn tool(t: Tool) {
    sheet::set_tool(t);
}

fn folder() -> PathBuf {
    let d = std::env::temp_dir().join(format!("winrust-paint-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn drawing_undo_and_the_file() {
    let _one = alone();
    let h = start();
    assert_eq!((picture().w, picture().h), FIRST);
    let empty = picture();
    assert!(!text(h).starts_with('*'), "{}", text(h));

    tool(Tool::Pencil);
    stroke(&[(10, 10), (60, 10), (60, 40)], false, 0);
    assert_eq!([get(10, 10), get(35, 10), get(60, 25), get(35, 11)], [BLACK, BLACK, BLACK, WHITE]);
    assert!(text(h).starts_with('*'), "{}", text(h));
    command(texts::UNDO);
    assert!(picture() == empty && !text(h).starts_with('*'));
    command(texts::REDO);
    assert_eq!(get(35, 10), BLACK);

    // the right button draws with the second colour, the brush is round and smooth
    with(|a| (a.colours, a.sizes[0]) = ([BLACK, RED], 12));
    tool(Tool::Brush);
    stroke(&[(100, 50), (200, 90), (300, 50)], true, 0);
    assert_eq!((get(200, 88), get(200, 110)), (RED, WHITE));
    tool(Tool::Shape(Shape::Rect));
    stroke(&[(400, 40), (430, 90), (500, 120)], false, 0);
    assert_eq!([get(400, 40), get(500, 120), get(450, 80), get(430, 88)], [BLACK, BLACK, WHITE, WHITE], "what the frame passed over is as before");
    stroke(&[(520, 40), (560, 60)], false, 4); // Shift: a square
    assert_eq!((get(560, 80), get(540, 80)), (BLACK, BLACK));
    tool(Tool::Fill);
    stroke(&[(450, 80)], true, 0);
    assert_eq!((get(450, 80), get(390, 80)), (RED, WHITE));
    with(|a| a.parts = Parts::Both);
    tool(Tool::Shape(Shape::Ellipse));
    stroke(&[(600, 40), (760, 140)], false, 0);
    tool(Tool::Shape(Shape::Arrow));
    stroke(&[(620, 300), (780, 200)], false, 0);
    tool(Tool::Text);
    text::put("WinRust Paint\r\nЁжик", (100, 200), 0xFF3F_48CC);
    assert!(with(|a| a.sel.pending()).unwrap());
    pump(|| true);
    shot(h, "paint.bmp");
    send(super::state::sheet(), WM_KEYDOWN, VK_ESCAPE as usize, 0);
    assert!(with(|a| a.sel.area().is_empty()).unwrap());

    let done = picture();
    let p = folder().join("рисунок 1.png");
    assert!(write(p.clone()));
    assert!(!text(h).starts_with('*') && text(h).starts_with("рисунок 1.png"), "{}", text(h));
    command(texts::CLEAR);
    assert!(text(h).starts_with('*') && get(450, 80) == with(|a| a.colours[1]).unwrap());
    command(texts::UNDO);
    assert!(picture() == done && !text(h).starts_with('*'));
    assert!(load(p.clone()));
    assert!(picture() == done);
    for name in ["b.bmp", "c.jpg"] {
        assert!(write(folder().join(name)) && load(folder().join(name)));
        assert_eq!((picture().w, picture().h), FIRST);
        assert!(name == "c.jpg" || picture() == done);
    }
    assert!(commands::may_discard(), "nothing is unsaved: no question");
    unsafe { DestroyWindow(h) };
    let _ = std::fs::remove_dir_all(folder());
}

#[test]
fn selection_paste_and_the_whole_picture() {
    let _one = alone();
    let h = start();
    with(|a| a.load(Canvas::new(300, 200, WHITE).unwrap(), None));
    all_new();
    with(|a| (a.colours, a.parts) = ([RED, WHITE], Parts::Inside));
    tool(Tool::Shape(Shape::Rect));
    stroke(&[(20, 20), (39, 39)], false, 0);
    let before = picture();
    tool(Tool::Select);
    stroke(&[(10, 10), (49, 49)], false, 0);
    assert_eq!(with(|a| a.sel.area()), Some(Area::new(10, 10, 40, 40)));
    assert!(!text(h).starts_with("**") && picture() == before);
    // moved, then put down by a click beside it: one step for undo
    stroke(&[(15, 15), (115, 65)], false, 0);
    assert_eq!((get(25, 25), get(125, 75)), (WHITE, WHITE), "held over the picture, not in it yet");
    pump(|| true);
    shot(h, "paint-selection.bmp");
    stroke(&[(280, 180)], false, 0);
    assert_eq!((get(25, 25), get(125, 75), with(|a| a.sel.area().is_empty())), (WHITE, RED, Some(true)));
    command(texts::UNDO);
    assert!(picture() == before);
    // with Ctrl a copy
    stroke(&[(10, 10), (49, 49)], false, 0);
    stroke(&[(15, 15), (115, 65)], false, 8);
    command(texts::CROP);
    assert_eq!((picture().w, picture().h, get(20, 20)), (40, 40, RED));
    command(texts::UNDO);
    command(texts::UNDO);
    assert!(picture() == before);

    command(texts::ALL);
    command(texts::DELETE);
    assert!(picture().px.iter().all(|p| *p == WHITE));
    command(texts::UNDO);
    for (id, w) in [(texts::RIGHT, 200), (texts::LEFT, 300), (texts::HALF, 300), (texts::HALF, 300), (texts::MIRROR, 300), (texts::MIRROR, 300), (texts::FLIP, 300), (texts::FLIP, 300), (texts::INVERT, 300), (texts::INVERT, 300)] {
        command(id);
        assert_eq!(picture().w, w, "{id}");
    }
    assert!(picture() == before);

    // larger than the picture: that grows
    hold(Canvas::new(400, 100, RED).unwrap(), None);
    send(super::state::sheet(), WM_KEYDOWN, VK_RETURN as usize, 0);
    assert_eq!((picture().w, picture().h, get(399, 99), get(399, 100)), (400, 200, RED, WHITE));
    command(texts::UNDO);
    command(texts::UNDO);
    assert!(picture() == before);

    // enlarged with the grid, a stroke still falls on the pixel under the mouse
    command(texts::GRID);
    sheet::zoom_to(800, (24, 24));
    tool(Tool::Pencil);
    stroke(&[(12, 12)], false, 0);
    assert_eq!((get(12, 12), get(13, 12), get(12, 13)), (RED, WHITE, WHITE));
    // a second button takes back what the first one draws
    let s = super::state::sheet();
    send(s, WM_LBUTTONDOWN, 1, at((14, 14)));
    assert_eq!(get(14, 14), RED);
    send(s, WM_RBUTTONDOWN, 3, at((14, 14)));
    assert_eq!(get(14, 14), WHITE);
    tool(Tool::Picker);
    stroke(&[(12, 12)], true, 0);
    assert_eq!(with(|a| (a.colours[1], a.tool)), Some((RED, Tool::Pencil)));
    pump(|| true);
    shot(h, "paint-grid.bmp");
    unsafe { DestroyWindow(h) };
    assert!(with(|_| ()).is_none());
}

/// And commands without a window do nothing.
#[test]
fn a_file_that_is_no_picture_leaves_the_old_one() {
    files::com_init();
    let p = folder().join("no.png");
    std::fs::write(&p, "text").unwrap();
    assert!(files::read(&p).is_err());
    std::fs::write(&p, []).unwrap();
    assert!(files::read(&p).is_err() && files::read(&p.with_extension("gone")).is_err());
    let _ = std::fs::remove_file(&p);
    command(texts::UNDO);
    all_new();
}

#[test]
#[ignore = "takes the clipboard of the person at the computer"]
fn through_the_clipboard() {
    let _one = alone();
    let h = start();
    let mut c = Canvas::new(31, 17, 0).unwrap();
    c.px[40] = RED;
    c.px[41] = 0x8000_FF00;
    assert!(super::clipboard::copy(h, &c));
    assert!(super::clipboard::paste(h).unwrap().unwrap() == c, "PNG keeps what is transparent");
    command(texts::PASTE);
    assert_eq!(with(|a| a.sel.area()), Some(Area::new(0, 0, 31, 17)));
    command(texts::CUT);
    assert_eq!(with(|a| a.sel.pending()), Some(false));
    unsafe { DestroyWindow(h) };
}

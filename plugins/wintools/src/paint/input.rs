//! What the mouse does with each tool. No messages are sent from here: the window asks for what is left to do in `Then`.
use super::canvas::Area;
use super::files::opaque;
use super::history::Change;
use super::layer::Layer;
use super::selection::Selection;
use super::shapes::{self, Shape};
use super::state::App;
use super::tools::Tool;
use super::{brush, fill};

/// What goes on between pressing and releasing a button.
pub enum Drag {
    Stroke { last: (i32, i32), point: (f32, f32), colour: u32, layer: Layer },
    Shape { shape: Shape, from: (i32, i32), button: usize, layer: Layer },
    Frame { from: (i32, i32) },
    Move { from: (i32, i32), was: (i32, i32), copy: bool },
    /// The picture is pulled along with the middle button.
    Pan { from: (i32, i32), was: (i32, i32) },
}

#[derive(Clone, Copy, Default)]
pub struct Keys { pub shift: bool, pub ctrl: bool, pub alt: bool }

#[derive(PartialEq, Debug)]
pub enum Then { Nothing, Titles, Colours, Text((i32, i32), u32), Scrolled }

/// `button`: 0 left, 1 right, 2 middle. `x`, `y`: a point of the window.
pub fn down(a: &mut App, button: usize, x: i32, y: i32, keys: Keys) -> Then {
    if a.drag.is_some() {
        cancel(a); // the other button takes back what the first one is drawing
        return Then::Titles;
    }
    if button == 2 {
        a.drag = Some(Drag::Pan { from: (x, y), was: (a.view.x, a.view.y) });
        return Then::Nothing;
    }
    let p = a.view.pixel(x, y);
    if keys.alt || a.tool == Tool::Picker {
        return pick(a, button, p, keys.alt);
    }
    let inside = a.sel.area().has(p.0, p.1);
    if inside && (a.tool == Tool::Select || a.sel.float().is_some()) {
        a.drag = Some(Drag::Move { from: p, was: (a.sel.area().x, a.sel.area().y), copy: keys.ctrl });
        return Then::Nothing;
    }
    let held = a.sel.float().is_some();
    a.settle();
    match a.tool {
        Tool::Select => a.drag = Some(Drag::Frame { from: p }),
        Tool::Text if held => {} // this click puts the last text down
        Tool::Text => return Then::Text(p, a.colours[button]),
        Tool::Fill => {
            let mut layer = Layer::default();
            fill::flood(&mut layer, &mut a.canvas, p, a.colours[button], (a.tolerance * 255 / 100).clamp(0, 255) as u8);
            a.refresh(layer.take_changed());
            let patch = layer.finish(&a.canvas);
            a.history.push(Change::Patch(patch));
        }
        Tool::Shape(shape) => {
            a.drag = Some(Drag::Shape { shape, from: p, button, layer: Layer::default() });
            motion(a, x, y, keys);
        }
        _ => {
            // the eraser is a brush with the background's colour, whichever button
            let colour = a.colours[if a.tool == Tool::Eraser { 1 } else { button }];
            a.drag = Some(Drag::Stroke { last: p, point: a.view.point(x, y), colour, layer: Layer::default() });
            motion(a, x, y, keys);
        }
    }
    Then::Titles
}

fn pick(a: &mut App, button: usize, (x, y): (i32, i32), only_now: bool) -> Then {
    let held = a.sel.float().and_then(|(c, fx, fy)| c.get(x - fx, y - fy)).filter(|p| p >> 24 != 0);
    if let Some(c) = held.or(a.canvas.get(x, y)) {
        a.colours[button] = opaque(c);
        if !only_now {
            a.tool = a.before;
        }
    }
    Then::Colours
}

pub fn motion(a: &mut App, x: i32, y: i32, keys: Keys) -> Then {
    let p = a.view.pixel(x, y);
    a.mouse = Some(p);
    let Some(mut drag) = a.drag.take() else { return Then::Nothing };
    let mut then = Then::Nothing;
    match &mut drag {
        Drag::Stroke { last, point, colour, layer } => {
            let size = a.size();
            if a.tool == Tool::Pencil {
                brush::pencil(layer, &mut a.canvas, *last, p, *colour);
            } else {
                // one pixel, or an even number of them, looks sharp only when the brush stands on the pixels
                let to = if size == 1 { brush::middle(p) } else { a.view.point(x, y) };
                let from = if size == 1 { brush::middle(*last) } else { *point };
                brush::line(layer, &mut a.canvas, from, to, size as f32, *colour);
                *point = to;
            }
            *last = p;
            let changed = layer.take_changed();
            a.refresh(changed);
        }
        Drag::Shape { shape, from, button, layer } => {
            let to = if keys.shift { shapes::straight(*shape, *from, p) } else { p };
            let look = a.look(*button);
            let old = layer.restore(&mut a.canvas);
            shapes::draw(layer, &mut a.canvas, *shape, *from, to, look);
            a.refresh(old);
            let changed = layer.take_changed();
            a.refresh(changed);
        }
        Drag::Frame { from } => {
            let to = if keys.shift { shapes::straight(Shape::Rect, *from, p) } else { p };
            let new = Area::of(*from, to).cut(a.canvas.whole());
            a.refresh(a.sel.area());
            // a mere click selects nothing
            a.sel = if new.is_empty() || (matches!(a.sel, Selection::None) && to == *from) { Selection::None } else { Selection::Frame(new) };
            a.refresh(new);
        }
        Drag::Move { from, was, copy } => {
            if p != *from || a.sel.pending() {
                let hole = if *copy { None } else { Some(a.colours[1]) };
                move_to(a, was.0 + p.0 - from.0, was.1 + p.1 - from.1, hole);
                then = Then::Titles;
            }
        }
        Drag::Pan { from, was } => {
            let size = (a.canvas.w, a.canvas.h);
            a.view.scroll_to(was.0 + from.0 - x, was.1 + from.1 - y, size);
            then = Then::Scrolled;
        }
    }
    a.drag = Some(drag);
    then
}

/// Takes the selection up if it is only a frame, and holds it at this place.
pub fn move_to(a: &mut App, x: i32, y: i32, hole: Option<u32>) {
    a.refresh(a.sel.area());
    if !a.sel.lift(&mut a.canvas, hole) {
        return;
    }
    if let Selection::Held(f) = &mut a.sel {
        // some of it stays on the canvas, or it could not be reached any more
        f.x = x.clamp(1 - f.px.w, a.canvas.w - 1);
        f.y = y.clamp(1 - f.px.h, a.canvas.h - 1);
    }
    a.refresh(a.sel.area());
}

/// The button is released.
pub fn up(a: &mut App) -> Then {
    match a.drag.take() {
        Some(Drag::Stroke { mut layer, .. } | Drag::Shape { mut layer, .. }) => {
            let patch = layer.finish(&a.canvas);
            a.history.push(Change::Patch(patch));
            Then::Titles
        }
        Some(_) => Then::Titles,
        None => Then::Nothing,
    }
}

/// Esc in the middle of something. false: nothing was going on.
pub fn cancel(a: &mut App) -> bool {
    match a.drag.take() {
        Some(Drag::Stroke { mut layer, .. } | Drag::Shape { mut layer, .. }) => {
            let old = layer.restore(&mut a.canvas);
            a.refresh(old);
        }
        Some(Drag::Frame { .. }) => {
            a.refresh(a.sel.area());
            a.sel = Selection::None;
        }
        Some(_) => {}
        None => return false,
    }
    true
}

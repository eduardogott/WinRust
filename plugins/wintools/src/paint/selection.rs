//! The rectangular selection: a frame, or a piece of picture held over the picture until it is put down.
use super::canvas::{Area, Canvas};
use super::layer::{Layer, Patch};

/// Held over the picture. `under` is what taking it out has done to the picture.
pub struct Float { pub px: Canvas, pub x: i32, pub y: i32, from: Option<(i32, i32)>, under: Layer }

#[derive(Default)]
pub enum Selection {
    #[default]
    None,
    Frame(Area),
    Held(Float),
}

impl Selection {
    /// Something that came from elsewhere, not from the picture.
    pub fn held(px: Canvas, x: i32, y: i32) -> Selection {
        Selection::Held(Float { px, x, y, from: None, under: Layer::default() })
    }

    pub fn area(&self) -> Area {
        match self {
            Selection::None => Area::default(),
            Selection::Frame(a) => *a,
            Selection::Held(f) => Area::new(f.x, f.y, f.px.w, f.px.h),
        }
    }

    pub fn float(&self) -> Option<(&Canvas, i32, i32)> {
        if let Selection::Held(f) = self { Some((&f.px, f.x, f.y)) } else { None }
    }

    /// The picture will not be the same once this is put down.
    pub fn pending(&self) -> bool {
        matches!(self, Selection::Held(f) if f.from != Some((f.x, f.y)))
    }

    /// Takes the framed pixels into the hand; where they were is `hole`, or they stay (a copy). false: no memory.
    pub fn lift(&mut self, c: &mut Canvas, hole: Option<u32>) -> bool {
        let Selection::Frame(a) = *self else { return true };
        let a = a.cut(c.whole());
        let Some(px) = c.copy(a) else { return false };
        let mut under = Layer::default();
        if let Some(colour) = hole {
            under.set(c, a, colour);
        }
        *self = Selection::Held(Float { px, x: a.x, y: a.y, from: hole.map(|_| (a.x, a.y)), under });
        true
    }

    /// The pixels, without taking them away.
    pub fn pixels(&self, c: &Canvas) -> Option<Canvas> {
        match self {
            Selection::None => None,
            Selection::Frame(a) => c.copy(*a),
            Selection::Held(f) => f.px.copy(f.px.whole()),
        }
    }

    /// Puts down what is held. What it changed in the picture, for undo.
    pub fn drop_on(&mut self, c: &mut Canvas) -> Patch {
        match std::mem::take(self) {
            Selection::Held(mut f) if f.from == Some((f.x, f.y)) => {
                f.under.restore(c); // back where it was: nothing has happened
                Patch::new()
            }
            Selection::Held(mut f) => {
                f.under.stamp(c, &f.px, f.x, f.y);
                f.under.finish(c)
            }
            _ => Patch::new(),
        }
    }

    /// Removes what is selected; a frame is filled with `colour`.
    pub fn delete(&mut self, c: &mut Canvas, colour: u32) -> Patch {
        match std::mem::take(self) {
            Selection::Held(mut f) => f.under.finish(c),
            Selection::Frame(a) => {
                let mut l = Layer::default();
                l.set(c, a, colour);
                l.finish(c)
            }
            Selection::None => Patch::new(),
        }
    }

    /// As if it had never been taken up. false: nothing was held.
    pub fn cancel(&mut self, c: &mut Canvas) -> bool {
        let Selection::Held(f) = self else { return false };
        f.under.restore(c);
        *self = f.from.map_or(Selection::None, |(x, y)| Selection::Frame(Area::new(x, y, f.px.w, f.px.h)));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::WHITE;
    use crate::paint::layer::swap;

    fn picture() -> Canvas {
        Canvas { w: 4, h: 2, px: (0..8).map(|i| 0xFF00_0000 + i).collect() }
    }

    fn move_to(s: &mut Selection, to: (i32, i32)) {
        let Selection::Held(f) = s else { panic!() };
        (f.x, f.y) = to;
    }

    #[test]
    fn moving_leaves_a_hole_and_undo_is_one_step() {
        let mut c = picture();
        let mut s = Selection::Frame(Area::new(0, 0, 2, 1));
        assert!(s.lift(&mut c, Some(WHITE)));
        assert!(!s.pending());
        move_to(&mut s, (3, 1));
        assert!(s.pending());
        assert_eq!(s.area(), Area::new(3, 1, 2, 1));
        let mut undo = s.drop_on(&mut c);
        assert_eq!(c.px, [WHITE, WHITE, 0xFF00_0002, 0xFF00_0003, 0xFF00_0004, 0xFF00_0005, 0xFF00_0006, 0xFF00_0000]);
        assert!(matches!(s, Selection::None));
        swap(&mut c, &mut undo);
        assert_eq!(c, picture());
    }

    #[test]
    fn a_copy_leaves_no_hole_and_a_return_no_trace() {
        let mut c = picture();
        let mut s = Selection::Frame(Area::new(0, 0, 1, 2));
        s.lift(&mut c, None);
        move_to(&mut s, (1, 0));
        s.drop_on(&mut c);
        assert_eq!((c.get(0, 0), c.get(1, 0), c.get(1, 1)), (Some(0xFF00_0000), Some(0xFF00_0000), Some(0xFF00_0004)));
        let mut c = picture();
        let mut s = Selection::Frame(Area::new(1, 0, 2, 2));
        s.lift(&mut c, Some(WHITE));
        move_to(&mut s, (0, 0));
        move_to(&mut s, (1, 0));
        assert!(s.drop_on(&mut c).is_empty());
        assert_eq!(c, picture());
    }

    #[test]
    fn delete_and_cancel() {
        let mut c = picture();
        let mut s = Selection::Frame(Area::new(0, 0, 2, 2));
        assert_eq!(s.pixels(&c).unwrap().px.len(), 4);
        assert!(!s.cancel(&mut c));
        s.lift(&mut c, Some(WHITE));
        move_to(&mut s, (2, 0));
        assert!(s.cancel(&mut c));
        assert_eq!((c == picture(), s.area()), (true, Area::new(0, 0, 2, 2)));
        assert_eq!(s.delete(&mut c, WHITE).len(), 1);
        assert_eq!(c.get(1, 1), Some(WHITE));
        let mut s = Selection::held(Canvas::new(2, 2, WHITE).unwrap(), 0, 0);
        assert!(s.pending() && s.delete(&mut c, 5).is_empty());
    }
}

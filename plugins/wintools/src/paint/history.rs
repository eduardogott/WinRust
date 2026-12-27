//! Undo and redo. A stroke keeps the tiles it changed; turning, mirroring and inverting keep nothing, they are their own way
//! back; only another size or a grey picture keeps the whole one. The oldest steps go when all together take too much.
use super::canvas::{Area, Canvas};
use super::layer::{self, Patch};
use super::transform;
use std::collections::VecDeque;

/// Bytes of pixels kept. The newest step always stays, however large.
pub const CAP: usize = 256 << 20;

/// What brings the picture back.
pub enum Change { Patch(Patch), Whole(Canvas), Turn(u8), Mirror, UpsideDown, Invert }

impl Change {
    fn bytes(&self) -> usize {
        match self {
            Change::Patch(p) => p.iter().map(|(_, px)| px.len() * 4 + 64).sum(),
            Change::Whole(c) => c.px.len() * 4,
            _ => 0,
        }
    }

    /// Does it, and becomes its own opposite. Err: no memory, nothing is changed.
    pub fn apply(self, c: &mut Canvas) -> Result<(Change, Area), Change> {
        let other = match self {
            Change::Patch(mut p) => {
                let a = layer::swap(c, &mut p);
                return Ok((Change::Patch(p), a));
            }
            Change::Whole(old) => Change::Whole(std::mem::replace(c, old)),
            Change::Turn(n) => match transform::turned(c, n) {
                Some(new) => {
                    *c = new;
                    Change::Turn((4 - n % 4) % 4)
                }
                None => return Err(self),
            },
            Change::Mirror => {
                transform::mirror(c);
                self
            }
            Change::UpsideDown => {
                transform::upside_down(c);
                self
            }
            Change::Invert => {
                c.invert();
                self
            }
        };
        Ok((other, c.whole()))
    }
}

/// `state` names the picture as it is without this step.
struct Step { change: Change, state: u64 }

pub struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    now: u64,
    last: u64,
    saved: u64,
    cap: usize,
}

impl History {
    pub fn new(cap: usize) -> History {
        History { undo: VecDeque::new(), redo: Vec::new(), now: 0, last: 0, saved: 0, cap }
    }

    fn bytes(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(|s| s.change.bytes()).sum()
    }

    /// The picture has just been changed; `back` undoes it.
    pub fn push(&mut self, back: Change) {
        if matches!(&back, Change::Patch(p) if p.is_empty()) {
            return;
        }
        self.redo.clear();
        self.undo.push_back(Step { change: back, state: self.now });
        self.last += 1;
        self.now = self.last;
        let mut all = self.bytes();
        while all > self.cap && self.undo.len() > 1 {
            all -= self.undo.pop_front().map_or(0, |s| s.change.bytes());
        }
    }

    /// The part of the picture that changed; None: nothing to undo, or no memory for it.
    pub fn undo(&mut self, c: &mut Canvas) -> Option<Area> {
        let step = self.undo.pop_back()?;
        match step.change.apply(c) {
            Ok((change, a)) => {
                self.redo.push(Step { change, state: self.now });
                self.now = step.state;
                Some(a)
            }
            Err(change) => {
                self.undo.push_back(Step { change, ..step });
                None
            }
        }
    }

    pub fn redo(&mut self, c: &mut Canvas) -> Option<Area> {
        let step = self.redo.pop()?;
        match step.change.apply(c) {
            Ok((change, a)) => {
                self.undo.push_back(Step { change, state: self.now });
                self.now = step.state;
                Some(a)
            }
            Err(change) => {
                self.redo.push(Step { change, ..step });
                None
            }
        }
    }

    /// The picture is not the one in the file.
    pub fn changed(&self) -> bool {
        self.now != self.saved
    }

    pub fn saved(&mut self) {
        self.saved = self.now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::{BLACK, WHITE};
    use crate::paint::layer::Layer;

    fn dot(c: &mut Canvas, h: &mut History, x: i32, colour: u32) {
        let mut l = Layer::default();
        l.set(c, Area::new(x, 0, 1, 1), colour);
        h.push(Change::Patch(l.finish(c)));
    }

    #[test]
    fn back_and_forth_through_every_kind() {
        let mut c = Canvas::new(90, 70, WHITE).unwrap();
        let mut h = History::new(CAP);
        let mut seen = vec![c.clone()];
        for i in 0..7 {
            match i {
                0 | 4 => dot(&mut c, &mut h, 5 + i, BLACK),
                1 | 2 | 3 | 5 => {
                    let change = [Change::Turn(1), Change::Mirror, Change::UpsideDown, Change::Invert, Change::Invert].into_iter().nth(i as usize - 1).unwrap();
                    let (back, _) = change.apply(&mut c).ok().unwrap();
                    h.push(back);
                }
                _ => {
                    let old = std::mem::replace(&mut c, Canvas::new(3, 3, BLACK).unwrap());
                    h.push(Change::Whole(old));
                }
            }
            seen.push(c.clone());
        }
        for want in seen.iter().rev().skip(1) {
            assert!(h.undo(&mut c).is_some());
            assert_eq!(c, *want);
        }
        assert!(h.undo(&mut c).is_none());
        for want in &seen[1..] {
            assert!(h.redo(&mut c).is_some());
            assert_eq!(c, *want);
        }
        assert!(h.redo(&mut c).is_none());
    }

    #[test]
    fn knows_whether_the_file_is_up_to_date() {
        let mut c = Canvas::new(9, 9, WHITE).unwrap();
        let mut h = History::new(CAP);
        dot(&mut c, &mut h, 1, WHITE);
        assert!(!h.changed(), "nothing looks different");
        dot(&mut c, &mut h, 1, BLACK);
        assert!(h.changed());
        h.undo(&mut c);
        assert!(!h.changed());
        h.redo(&mut c);
        h.saved();
        assert!(!h.changed());
        h.undo(&mut c);
        assert!(h.changed());
        dot(&mut c, &mut h, 2, BLACK); // the saved state is gone for good
        h.undo(&mut c);
        assert!(h.changed() && h.redo(&mut c).is_some() && h.changed());
    }

    #[test]
    fn a_small_stroke_is_small_and_old_steps_go_first() {
        let mut c = Canvas::new(3000, 2000, WHITE).unwrap();
        let mut h = History::new(40_000);
        dot(&mut c, &mut h, 1, BLACK);
        assert!(h.bytes() < 20_000);
        dot(&mut c, &mut h, 2, BLACK);
        dot(&mut c, &mut h, 3, BLACK);
        assert_eq!(h.undo.len(), 2);
        h.push(Change::Whole(c.clone()));
        assert_eq!(h.undo.len(), 1, "the newest stays though it is larger than the cap");
        assert!(h.changed());
    }
}

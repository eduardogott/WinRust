//! Which pictures of pages are kept, and what is shown until the right one is there.
use crate::draw::{Image, View};
use crate::worker::Marks;
use crate::write::Sheet;
use std::rc::Rc;
use std::sync::Arc;

/// A picture that is wanted: the part of a page, and the marks on it.
#[derive(Clone, Debug)]
pub struct Tile { pub file: u64, pub view: View, pub marks: Marks }

impl PartialEq for Tile {
    fn eq(&self, o: &Tile) -> bool {
        self.file == o.file && self.view == o.view && Arc::ptr_eq(&self.marks, &o.marks)
    }
}

/// A page up to so many pixels is one picture: drawing it in parts would read it anew for each.
const WHOLE: i64 = 5 << 20;
const SIDE: i32 = 1536;

/// The pictures for the part of a page that is seen. `scale` pixels for a point.
pub fn tiles(s: &Sheet, scale: f32, seen: (i32, i32, i32, i32)) -> Vec<Tile> {
    let Some(all) = View::whole(&s.file, s.page, s.turn, scale) else { return Vec::new() };
    let tile = |view| Tile { file: s.file.id, view, marks: s.marks.clone() };
    if all.w as i64 * all.h as i64 <= WHOLE && all.w.max(all.h) < 60_000 {
        return vec![tile(all)];
    }
    let (x, y, w, h) = seen;
    let mut out = Vec::new();
    for ty in y.max(0) / SIDE..=(y + h - 1).clamp(0, all.h - 1) / SIDE {
        for tx in x.max(0) / SIDE..=(x + w - 1).clamp(0, all.w - 1) / SIDE {
            let (x, y) = (tx * SIDE, ty * SIDE);
            out.push(tile(View { x, y, w: SIDE.min(all.w - x), h: SIDE.min(all.h - y), ..all }));
        }
    }
    out
}

struct Kept { tile: Tile, image: Option<Rc<Image>>, used: u64 }

pub struct Pictures { kept: Vec<Kept>, clock: u64, most: usize }

impl Pictures {
    /// `most`: pixels kept at most, when more are not on the screen.
    pub fn new(most: usize) -> Pictures {
        Pictures { kept: Vec::new(), clock: 0, most }
    }

    /// A new round of painting: what is asked for in it is not thrown away in it.
    pub fn round(&mut self) {
        self.clock += 1;
    }

    /// None: not there yet. Some(None): it cannot be drawn.
    pub fn get(&mut self, t: &Tile) -> Option<Option<Rc<Image>>> {
        let k = self.kept.iter_mut().find(|k| k.tile == *t)?;
        k.used = self.clock;
        Some(k.image.clone())
    }

    /// Something of the same page in the meantime: the whole of it, as near in size as there is.
    pub fn instead(&mut self, t: &Tile) -> Option<(View, Rc<Image>)> {
        let v = &t.view;
        let k = self.kept.iter_mut().filter(|k| k.tile.file == t.file && k.image.is_some() && {
            let o = &k.tile.view;
            o.page == v.page && o.turn == v.turn && (o.x, o.y) == (0, 0)
        }).min_by(|a, b| (a.tile.view.scale / v.scale).ln().abs().total_cmp(&(b.tile.view.scale / v.scale).ln().abs()))?;
        k.used = self.clock;
        Some((k.tile.view, k.image.clone()?))
    }

    pub fn put(&mut self, tile: Tile, image: Option<Image>) {
        self.kept.retain(|k| k.tile != tile);
        // the same part with older marks is of no use any more
        self.kept.retain(|k| k.tile.file != tile.file || k.tile.view != tile.view);
        self.kept.push(Kept { tile, image: image.map(Rc::new), used: self.clock });
        let mut sum: usize = self.kept.iter().map(size).sum();
        while sum > self.most {
            let Some((i, k)) = self.kept.iter().enumerate().filter(|(_, k)| k.used < self.clock).min_by_key(|(_, k)| k.used) else { break };
            sum -= size(k);
            self.kept.remove(i);
        }
    }

    pub fn clear(&mut self) {
        self.kept.clear();
    }
}

fn size(k: &Kept) -> usize {
    k.image.as_ref().map_or(0, |i| i.px.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{File, Turn, text::tests::sample};

    fn sheet() -> Sheet {
        Sheet::new(Arc::new(File::new(Arc::new(sample(&["x"])), "").unwrap()), 0)
    }

    #[test]
    fn large_pages_come_in_parts() {
        let s = sheet();
        assert_eq!(tiles(&s, 2.0, (0, 0, 10, 10)).len(), 1);
        let t = tiles(&s, 10.0, (1500, 100, 100, 100)); // 4000 x 6000
        assert_eq!(t.iter().map(|t| (t.view.x, t.view.y, t.view.w)).collect::<Vec<_>>(), [(0, 0, 1536), (1536, 0, 1536)]);
        let t = tiles(&s, 10.0, (3900, 5900, 900, 900));
        assert_eq!((t.len(), t[0].view.w, t[0].view.h), (1, 4000 - 3072, 6000 - 4608));
    }

    #[test]
    fn old_pictures_go_but_not_those_on_the_screen() {
        let s = sheet();
        let t = |scale| tiles(&s, scale, (0, 0, 1, 1)).remove(0);
        let img = |n| Some(Image { w: n, h: 1, px: vec![0; n as usize] });
        let mut p = Pictures::new(25);
        p.put(t(1.0), img(10));
        p.round();
        p.put(t(2.0), img(10));
        assert_eq!(p.instead(&t(1.9)).unwrap().0.scale, 2.0);
        p.put(t(3.0), img(10));
        assert!(p.get(&t(1.0)).is_none() && p.get(&t(2.0)).is_some() && p.get(&t(3.0)).is_some());
        p.put(t(4.0), None);
        assert_eq!(p.get(&t(4.0)), Some(None));
        // other marks: another picture, but the old one is shown until then
        let new = Tile { marks: Arc::new(Vec::new()), ..t(3.0) };
        assert!(p.get(&new).is_none() && p.instead(&new).is_some());
        p.put(new.clone(), img(1));
        assert!(p.get(&t(3.0)).is_none() && p.get(&new).is_some());
        assert_eq!(p.instead(&Tile { view: View { turn: Turn::new(1), ..new.view }, ..new }), None);
    }
}

use crate::{dups, grew, toolbar::Cmd, types::{self, Type, ext_of}};
use std::{cell::RefCell, collections::HashMap};
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use winrust_common::mft::*;
use winrust_common::t;

pub(crate) const MAX_CELLS: usize = 300;

pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub(crate) struct Tree {
    pub(crate) recs: HashMap<u32, Rec>,
    pub(crate) tot: HashMap<u32, u64>,
    pub(crate) kids: HashMap<u32, Vec<u32>>, // biggest first; the ones without a size (empty, or kept in the MFT itself) come last
    pub(crate) types: Vec<Type>,
}

impl Tree {
    pub(crate) fn size(&self, id: u32) -> u64 { self.tot.get(&id).copied().unwrap_or(0) }

    /// What the map shows of a folder: the children that take space, biggest first.
    pub(crate) fn shown(&self, dir: u32) -> &[u32] {
        let ids = self.kids.get(&dir).map_or(&[][..], Vec::as_slice);
        &ids[..ids.partition_point(|&id| self.size(id) > 0)]
    }
}

pub(crate) fn build(recs: HashMap<u32, Rec>) -> Tree {
    let tot = totals(&recs, false);
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&id, r) in &recs {
        if id != ROOT {
            kids.entry(r.parent).or_default().push(id);
        }
    }
    // Look up each size once per sort. Reuse the keys across folders and keep only ids in the tree.
    let mut keys = Vec::new();
    for ids in kids.values_mut() {
        if ids.len() < 2 { continue; }
        keys.clear();
        keys.extend(ids.iter().map(|&id| (std::cmp::Reverse(tot.get(&id).copied().unwrap_or(0)), id)));
        keys.sort_unstable();
        for (slot, &(_, id)) in ids.iter_mut().zip(&keys) {
            *slot = id;
        }
    }
    let types = types::group(&recs, &tot);
    Tree { recs, tot, kids, types }
}

// ROOT never occurs in kids, so it can represent the remaining siblings within a layout.
pub(crate) const OTHER: u32 = ROOT;

#[derive(Default)]
pub(crate) struct Page {
    pub(crate) items: Vec<(u32, u64)>,
    pub(crate) rest: u64,
    pub(crate) count: usize,
}

pub(crate) fn page(t: &Tree, dir: u32, offset: usize) -> Page {
    let ids = t.shown(dir).get(offset..).unwrap_or_default();
    let (shown, rest) = ids.split_at(if ids.len() > MAX_CELLS { MAX_CELLS - 1 } else { ids.len() });
    let mut items: Vec<_> = shown.iter().map(|&id| (id, t.tot[&id])).collect();
    let bytes = rest.iter().map(|id| t.tot[id]).sum();
    if !rest.is_empty() {
        let at = items.partition_point(|&(_, size)| size >= bytes);
        items.insert(at, (OTHER, bytes));
    }
    Page { items, rest: bytes, count: rest.len() }
}

pub(crate) fn other(count: usize) -> String {
    let label = t!("Остальное", "Other", ja: "その他", pt: "Outros", zh: "其他", cs: "Ostatní", es: "Otros",
        de: "Sonstige", fr: "Autres", tr: "Diğer", tw: "其他", ko: "기타", uk: "Інше");
    format!("{label} ({count})")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum View { #[default] Map, Types, Files, Dups, Grew }

#[derive(Default)]
pub(crate) struct App {
    pub(crate) tree: Option<Tree>,
    pub(crate) drive: char,
    pub(crate) cur: u32,
    pub(crate) offset: usize,
    pub(crate) history: Vec<(u32, usize)>,
    pub(crate) page: Option<Page>,
    pub(crate) status: String,
    pub(crate) cells: Vec<(RECT, u32)>,
    pub(crate) hot: Option<usize>,
    pub(crate) dpi: i32,
    pub(crate) font: isize,
    pub(crate) scan: usize, // the newest scan: an older one that finishes later is dropped
    pub(crate) mouse: LPARAM, // where the last mouse move was: Windows repeats it, and that must not undo a choice made with the keys
    pub(crate) deleting: bool,
    pub(crate) view: View,
    pub(crate) ext: String, // the type whose files `View::Files` lists
    pub(crate) row: usize, // the lists' chosen row and first row on screen
    pub(crate) top: usize,
    pub(crate) back_to: (usize, usize), // the same of the types while one type's files are shown
    pub(crate) drag: bool, // the lists' scroll bar is held
    pub(crate) buttons: Vec<(RECT, Cmd)>, // of the view, where they were painted
    pub(crate) over: Option<usize>, // the button under the pointer
    pub(crate) dups: dups::State,
    pub(crate) grew: grew::State,
}
impl App {
    pub(crate) fn navigate(&mut self, dir: u32, offset: usize) {
        (self.cur, self.offset, self.page, self.hot) = (dir, offset, None, None);
        self.cells.clear();
    }

    pub(crate) fn enter(&mut self, id: u32) {
        self.history.push((self.cur, self.offset));
        if id == OTHER { self.navigate(self.cur, self.offset + MAX_CELLS - 1); }
        else { self.navigate(id, 0); }
    }

    pub(crate) fn back(&mut self) {
        match self.view {
            View::Files => return self.show(View::Types),
            View::Types | View::Dups | View::Grew => return self.show(View::Map),
            View::Map => {}
        }
        if let Some((dir, offset)) = self.history.pop() {
            self.navigate(dir, offset);
        }
    }

    /// The highlighted file or folder; not the cell of the smaller ones.
    pub(crate) fn target(&self) -> Option<u32> {
        match self.view {
            View::Map => self.cells.get(self.hot?).map(|c| c.1).filter(|&id| id != OTHER),
            View::Types => None,
            View::Files => self.chosen()?.files.get(self.row).copied(),
            View::Dups => self.dups.copy(self.row).map(|c| c.id),
            View::Grew => self.grew.rows.get(self.row)?.id.filter(|&id| id != ROOT),
        }
    }

    /// The tree changed: folders that are gone leave the way back, and a page past the end starts over.
    pub(crate) fn settle(&mut self) {
        let Some(t) = &self.tree else { return };
        let fits = |&(dir, offset): &(u32, usize)| (dir == ROOT || t.recs.contains_key(&dir)) && (offset == 0 || offset < t.shown(dir).len());
        self.history.retain(fits);
        self.grew.stale = true;
        if self.view == View::Grew { self.grew.renew(t); }
        let (dir, offset) = if fits(&(self.cur, self.offset)) { (self.cur, self.offset) } else { self.history.pop().unwrap_or((ROOT, 0)) };
        self.navigate(dir, offset);
        if self.view == View::Files && self.rows() == 0 { self.show(View::Types); }
        self.row = self.row.min(self.rows().saturating_sub(1));
    }

    pub(crate) fn hit(&self, lp: LPARAM) -> Option<usize> {
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
        self.cells.iter().position(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    /// The heights of the path bar above the map and the hint bar below it.
    pub(crate) fn bars(&self) -> (i32, i32) {
        let k = self.dpi as f64 / 96.0;
        ((44.0 * k) as i32, (30.0 * k) as i32)
    }

    /// Moves the hover to the cell under `lp`. When it changes, returns what to repaint in the client rect `rc`:
    /// the cell it left, the cell it entered and the hint bar, not the whole map.
    pub(crate) fn hover(&mut self, lp: LPARAM, rc: RECT) -> Vec<RECT> {
        let n = self.hit(lp);
        let old = std::mem::replace(&mut self.hot, n);
        if old == n { return vec![]; }
        let mut dirty: Vec<RECT> = [old, n].into_iter().flatten().filter_map(|i| self.cells.get(i)).map(|c| c.0).collect();
        dirty.push(RECT { top: rc.bottom - self.bars().1, ..rc });
        dirty
    }
}

thread_local! { pub(crate) static APP: RefCell<App> = RefCell::new(App { drive: 'C', cur: ROOT, dpi: 96, ..Default::default() }) }

/// Squarified treemap: `items` (id, size) biggest first, laid out in the rectangle (x, y, w, h).
pub(crate) fn squarify(items: &[(u32, u64)], (mut x, mut y, mut w, mut h): (f64, f64, f64, f64)) -> Vec<(u32, [f64; 4])> {
    let total: f64 = items.iter().map(|i| i.1 as f64).sum();
    let mut out = vec![];
    if total <= 0.0 || w <= 0.0 || h <= 0.0 {
        return out;
    }
    let scale = w * h / total;
    let area = |k: usize| items[k].1 as f64 * scale;
    let mut i = 0;
    while i < items.len() {
        let side = w.min(h);
        let worst = |s: f64, mx: f64, mn: f64| (side * side * mx / (s * s)).max(s * s / (side * side * mn));
        let (mut j, mut s, mut mx, mut mn) = (i + 1, area(i), area(i), area(i));
        let mut cur = worst(s, mx, mn);
        while j < items.len() {
            let a = area(j);
            let next = worst(s + a, mx.max(a), mn.min(a));
            if next > cur {
                break;
            }
            (s, mx, mn, cur, j) = (s + a, mx.max(a), mn.min(a), next, j + 1);
        }
        if w >= h {
            // a column on the left
            let (cw, mut yy) = (s / h, y);
            for k in i..j {
                let ch = area(k) / cw;
                out.push((items[k].0, [x, yy, x + cw, yy + ch]));
                yy += ch;
            }
            x += cw;
            w -= cw;
        } else {
            // a row on top
            let (rh, mut xx) = (s / w, x);
            for k in i..j {
                let cw = area(k) / rh;
                out.push((items[k].0, [xx, y, xx + cw, y + rh]));
                xx += cw;
            }
            y += rh;
            h -= rh;
        }
        i = j;
    }
    out
}

/// Stable colour per extension / folder name (folders darker than files).
pub(crate) fn color(name: &str, dir: bool) -> u32 {
    let key = if dir { name } else { ext_of(name) };
    let hue = (key.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.to_ascii_lowercase() as u32)) % 360) as f64;
    let (s, v) = if dir { (0.28, 0.36) } else { (0.42, 0.66) }; // muted: the map reads calm, the labels stay legible
    let f = |n: f64| {
        let k = (n + hue / 60.0) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0) as u8
    };
    rgb(f(5.0), f(3.0), f(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_sizes_keep_id_order_across_pages() {
        let recs = (100..401).rev().map(|id| (id, Rec {
            parent: ROOT, name: id.to_string(), dir: false, alloc: 10, logical: 0,
        })).collect();
        let tree = build(recs);
        let first = page(&tree, ROOT, 0);
        assert_eq!(first.items[0], (OTHER, 20));
        assert!(first.items[1..].iter().copied().eq((100..399).map(|id| (id, 10))));
        assert_eq!(page(&tree, ROOT, MAX_CELLS - 1).items, [(399, 10), (400, 10)]);
    }

    #[test]
    fn hover_repaints_two_cells_and_the_hint_bar() {
        let mut a = App { dpi: 96, ..Default::default() };
        let rc = RECT { left: 0, top: 0, right: 1280, bottom: 800 };
        let (top, bot) = a.bars();
        let items: Vec<_> = (1..=MAX_CELLS as u32).map(|id| (id, u64::from(1000 - id))).collect();
        for (id, r) in squarify(&items, (8.0, top as f64, 1264.0, (800 - top - bot) as f64 - 8.0)) {
            a.cells.push((RECT { left: r[0] as i32, top: r[1] as i32, right: r[2] as i32, bottom: r[3] as i32 }, id));
        }
        let at = |n: usize| ((a.cells[n].0.top as isize + 1) << 16) | (a.cells[n].0.left as isize + 1);
        let (c0, c1) = (at(0), at(1));
        // the cells a paint of these rects draws (paint skips a cell RectVisible says lies outside them)
        let drawn = |a: &App, dirty: &[RECT]| a.cells.iter().filter(|(c, _)| dirty.iter().any(|d| {
            c.left < d.right && d.left < c.right && c.top < d.bottom && d.top < c.bottom
        })).count();
        let xy = |d: &[RECT]| d.iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect::<Vec<_>>();
        let hint = RECT { left: 0, top: 800 - bot, right: 1280, bottom: 800 };
        let d = a.hover(c0, rc);
        assert_eq!((a.hot, drawn(&a, &d)), (Some(0), 1));
        assert!(a.hover(c0, rc).is_empty());
        let d = a.hover(c1, rc);
        assert_eq!(xy(&d), xy(&[a.cells[0].0, a.cells[1].0, hint]));
        assert_eq!((a.hot, drawn(&a, &d), a.cells.len()), (Some(1), 2, MAX_CELLS));
        let d = a.hover((5 << 16) | 5, rc); // the path bar
        assert_eq!((a.hot, xy(&d)), (None, xy(&[a.cells[1].0, hint])));
    }
}

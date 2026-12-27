//! Where everything on the right side stands, in pixels from the top of the page. Without Windows calls: texts are
//! measured by the caller.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Box4 {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Columns of tiles in `width`: as many as fit, at least one, each at least `least` wide.
pub fn columns(width: i32, least: i32, gap: i32) -> i32 {
    ((width + gap) / (least + gap)).max(1)
}

/// The tiles of groups of `sizes` items below each other: a heading of `head` before each group that is not empty.
/// Gives the top of each heading (None for an empty group), each tile, and the height of all.
pub fn tiles(sizes: &[usize], width: i32, least: i32, tile: i32, gap: i32, head: i32) -> (Vec<Option<i32>>, Vec<Box4>, i32) {
    let cols = columns(width, least, gap);
    let w = ((width - gap * (cols - 1)) / cols).max(1);
    let (mut heads, mut boxes, mut y) = (vec![], vec![], 0);
    for &n in sizes {
        if n == 0 {
            heads.push(None);
            continue;
        }
        heads.push(Some(y));
        y += head;
        for i in 0..n as i32 {
            boxes.push(Box4 { x: i % cols * (w + gap), y: y + i / cols * (tile + gap), w, h: tile });
        }
        y += (n as i32 + cols - 1) / cols * (tile + gap) + gap;
    }
    (heads, boxes, y)
}

/// The tile an arrow key leads to: the nearest one in that direction, else the same.
pub fn step(boxes: &[Box4], from: usize, dx: i32, dy: i32) -> usize {
    let Some(a) = boxes.get(from) else { return 0 };
    if dx != 0 {
        return (from as i32 + dx).clamp(0, boxes.len() as i32 - 1) as usize;
    }
    let ahead = |b: &Box4| (b.y - a.y) * dy > 0;
    let best = boxes.iter().enumerate().filter(|(_, b)| ahead(b)).min_by_key(|(_, b)| ((b.y - a.y).abs(), (b.x - a.x).abs()));
    best.map_or(from, |b| b.0)
}

/// The scroll position that shows `b`, as close to `now` as can be.
pub fn show(now: i32, b: Box4, view: i32) -> i32 {
    now.min(b.y).max(b.y + b.h - view)
}

/// The scroll bar's thumb in a track of `view`: top and height. None when all fits.
pub fn thumb(scroll: i32, total: i32, view: i32, least: i32) -> Option<(i32, i32)> {
    if total <= view || view <= 0 {
        return None;
    }
    let h = (view as i64 * view as i64 / total as i64).max(least as i64).min(view as i64) as i32;
    Some((((view - h) as i64 * scroll as i64 / (total - view) as i64) as i32, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_the_width_and_skip_empty_groups() {
        let (heads, b, h) = tiles(&[4, 0, 1], 320, 100, 50, 10, 30);
        assert_eq!(heads, [Some(0), None, Some(160)]);
        assert_eq!(b[0], Box4 { x: 0, y: 30, w: 100, h: 50 });
        assert_eq!(b[2].x, 220);
        assert_eq!((b[3].x, b[3].y), (0, 90));
        assert_eq!((b[4].y, h), (190, 260));
        assert_eq!(tiles(&[2], 20, 100, 50, 10, 30).1[1].y, 90); // narrower than one tile
    }

    #[test]
    fn arrows_go_to_the_tile_in_that_direction() {
        let b = tiles(&[4, 0, 1], 320, 100, 50, 10, 30).1;
        assert_eq!(step(&b, 2, 1, 0), 3);
        assert_eq!(step(&b, 0, -1, 0), 0);
        assert_eq!(step(&b, 1, 0, 1), 3);
        assert_eq!(step(&b, 3, 0, 1), 4);
        assert_eq!(step(&b, 4, 0, 1), 4);
        assert_eq!(step(&b, 4, 0, -1), 3);
        assert_eq!(step(&[], 7, 0, 1), 0);
    }

    #[test]
    fn scrolls_only_as_far_as_needed() {
        let b = Box4 { x: 0, y: 300, w: 10, h: 50 };
        assert_eq!(show(0, b, 200), 150);
        assert_eq!(show(320, b, 200), 300);
        assert_eq!(show(250, b, 200), 250);
        assert_eq!(thumb(0, 100, 100, 20), None);
        assert_eq!(thumb(300, 400, 100, 20), Some((75, 25)));
        assert_eq!(thumb(9900, 10000, 100, 20), Some((80, 20)));
    }
}

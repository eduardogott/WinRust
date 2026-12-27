//! Align consecutive views using vertical transitions in three independent
//! horizontal strips. Static chrome and uniform margins carry no votes.
const MAX_PIXELS: usize = 32 * 1024 * 1024;
const MAX_HEIGHT: usize = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Added,
    Still,
    NoOverlap,
    Limit,
}

type Row = [u32; 3];

fn signature(row: &[u32]) -> Row {
    // Exclude window borders and the right-hand scrollbar.
    let margin = (row.len() / 24).max(2);
    let third = (row.len() - 2 * margin) / 3;
    std::array::from_fn(|i| {
        let x = margin + third * i;
        row[x..x + third].iter().step_by((third / 56).max(1)).fold(0u32, |sum, p|
            sum.rotate_left(5).wrapping_mul(16777619) ^ (p & 0x00fcfcfc))
    })
}

// Return (scroll distance, splice row in new view). Compare *transitions*
// rather than plain rows: whitespace alone must never determine an offset.
fn align(old: &[Row], new: &[Row]) -> Option<(usize, usize)> {
    let h = old.len();
    let min_overlap = (h / 7).clamp(12, 80);
    let mut best = 0;
    let mut runner_up = 0;
    let mut result = None;
    let step = (h / 480).max(1);
    for shift in 1..=h - min_overlap {
        let (mut hits, mut misses) = (0, 0);
        let (mut first, mut last) = (h, 0);
        for y in (1..h - shift).step_by(step) {
            let prev = y + shift;
            for k in 0..3 {
                if new[y][k] == new[y - 1][k] || new[y][k] == old[y][k] {
                    continue;
                }
                if old[prev][k] == new[y][k] && old[prev - 1][k] == new[y - 1][k] {
                    hits += 1;
                    first = first.min(y);
                    last = y;
                } else {
                    misses += 1;
                }
            }
        }
        if hits < 4 || hits * 2 < misses || last <= first + 2 {
            continue;
        }
        let score = hits * 3 - misses;
        if score > best {
            runner_up = best;
            best = score;
            result = Some((shift, (first + last) / 2));
        } else {
            runner_up = runner_up.max(score);
        }
    }
    // Repeated patterns without a unique alignment are safer to retry with
    // a smaller wheel increment than to silently skip a section.
    result.filter(|_| best > runner_up)
}

pub(super) struct Stitch {
    pub pixels: Vec<u32>,
    pub frames: usize,
    width: usize,
    previous: Vec<Row>,
}

impl Stitch {
    pub fn fits(width: usize, height: usize) -> bool {
        height <= MAX_HEIGHT && width * height <= MAX_PIXELS
    }

    pub fn new(width: usize) -> Self {
        Self { pixels: Vec::new(), frames: 0, width, previous: Vec::new() }
    }

    pub fn height(&self) -> usize { self.pixels.len() / self.width }

    pub fn push(&mut self, pixels: &[u32]) -> Change {
        let rows: Vec<_> = pixels.chunks_exact(self.width).map(signature).collect();
        let h = rows.len();
        let (cut, from) = if self.frames == 0 {
            (0, 0)
        } else {
            if rows == self.previous { return Change::Still; }
            let Some((shift, seam)) = align(&self.previous, &rows) else {
                // a caret, a spinner, a small animation: nothing scrolled
                let changed = rows.iter().zip(&self.previous).filter(|(a, b)| a != b).count();
                return if changed * 10 < h { Change::Still } else { Change::NoOverlap };
            };
            // Cut INSIDE the moving overlap. This replaces the old sticky
            // footer and skips the new sticky header, including partial rows.
            (self.height() - h + shift + seam, seam)
        };
        let total = cut + h - from;
        if !Self::fits(self.width, total) { return Change::Limit; }
        // Small wheel steps should not reallocate the entire long image.
        let needed = total * self.width;
        if needed > self.pixels.capacity() {
            let len = self.pixels.len();
            let target = needed.max(len + len / 2).min(MAX_PIXELS);
            if self.pixels.try_reserve_exact(target - len).is_err() { return Change::Limit; }
        }
        self.pixels.truncate(cut * self.width);
        self.pixels.extend_from_slice(&pixels[from * self.width..]);
        self.previous = rows;
        self.frames += 1;
        Change::Added
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 96;
    const H: usize = 160;
    fn page(start: usize, height: usize) -> Vec<u32> {
        (0..height).flat_map(|y| (0..W).map(move |x| {
            if y < 23 { 0xfe0101 }
            else if y >= height - 17 { 0x431192 }
            else if (y + start)%21 < 9 { 0xffffff }
            else { (((y + start) as u32 * 17837) ^ (x as u32 * 789)) & 0xffffff }
        })).collect()
    }

    #[test]
    fn sticky_edges_appear_once_and_small_final_steps_are_preserved() {
        let mut s = Stitch::new(W);
        for y in [0, 47, 100, 171, 173] {
            let frame = page(y, H);
            assert_eq!(s.push(&frame), Change::Added);
            assert_eq!(s.push(&frame), Change::Still);
            assert_eq!(s.pixels, page(0, H + y));
        }
        assert_eq!(s.frames, 5);
    }

    #[test]
    fn ignores_a_fixed_sidebar_and_a_changing_scrollbar() {
        let mut s = Stitch::new(W);
        for y in [0, 39, 74] {
            let mut view = page(y, H);
            for (i, row) in view.chunks_exact_mut(W).enumerate() {
                row[..W / 3].fill((i * 47741) as u32);
                row[W - 2..].fill((y * 4721) as u32);
            }
            assert_eq!(s.push(&view), Change::Added);
            assert_eq!(s.height(), H + y);
        }
    }

    #[test]
    fn missed_or_reverse_scroll_does_not_poison_the_last_good_view() {
        let mut s = Stitch::new(W);
        s.push(&page(0, H));
        s.push(&page(60, H));
        assert_eq!(s.push(&page(40, H)), Change::NoOverlap);
        assert_eq!(s.push(&page(900, H)), Change::NoOverlap);
        assert_eq!(s.push(&page(90, H)), Change::Added);
        assert_eq!(s.pixels, page(0, H + 90));
        assert!(!Stitch::fits(5000, 8500));
        assert!(!Stitch::fits(100, 30001));
    }

    /// Lines of "text": 8 rows of ink, 5 blank, unique per line unless `same` says otherwise. `top`/`bottom` rows stay put.
    fn doc(start: usize, top: usize, bottom: usize, same: fn(usize) -> usize) -> Vec<u32> {
        (0..H).flat_map(|y| (0..W).map(move |x| {
            if y < top { return 0x202020 + (y * 7 + x / 9) as u32 * 0x10101; }
            if y >= H - bottom { return 0x602010 + ((H - y) * 5 + x / 7) as u32 * 0x10101; }
            let at = y + start;
            let line = same(at / 13);
            if at % 13 >= 8 || (x * 31 + line * 17) % 11 < 4 { 0xffffff } else { ((line * 7919 + (at % 13) * 131 + x / 3 * 17) as u32 * 2654) & 0xfcfcfc }
        })).collect()
    }

    fn follow(top: usize, bottom: usize, same: fn(usize) -> usize, steps: &[usize]) {
        let mut s = Stitch::new(W);
        for &at in steps {
            assert_eq!(s.push(&doc(at, top, bottom, same)), Change::Added, "at {at}");
        }
        let last = *steps.last().unwrap();
        assert_eq!(s.height(), H + last);
        // every scrolled line once, the fixed rows once
        let want: Vec<u32> = (0..H + last).flat_map(|y| {
            let (frame, row) = if y < H - bottom { (0, y) } else if y >= last + top { (last, y - last) } else {
                (*steps.iter().find(|&&at| y >= at + top && y < at + H - bottom).unwrap(), 0)
            };
            let row = if y >= H - bottom && y < last + top { y - frame } else { row };
            doc(frame, top, bottom, same)[row * W..(row + 1) * W].to_vec()
        }).collect();
        assert!(s.pixels == want);
    }

    #[test]
    fn plain_text_a_sticky_header_or_footer_and_a_shorter_last_step() {
        follow(0, 0, |line| line, &[0, 61, 122, 131]);
        follow(30, 0, |line| line, &[0, 55, 110, 117]);
        follow(0, 26, |line| line, &[0, 55, 110, 117]);
    }

    #[test]
    fn repeated_lines_between_different_ones() {
        // every third line is the same "----" separator
        follow(0, 0, |line| if line % 3 == 0 { 1 } else { line }, &[0, 50, 104, 150]);
    }

    #[test]
    fn what_cannot_be_told_apart_is_not_guessed_long() {
        // a page that repeats exactly every two lines: whatever is made of it must not run ahead of the scrolling
        let mut s = Stitch::new(W);
        s.push(&doc(0, 0, 0, |line| line % 2));
        let change = s.push(&doc(40, 0, 0, |line| line % 2));
        assert!(s.height() <= H + 40, "{change:?} {}", s.height());
    }

    #[test]
    fn nothing_moves_or_only_something_small_blinks() {
        let mut s = Stitch::new(W);
        let view = doc(0, 0, 0, |line| line);
        s.push(&view);
        assert_eq!(s.push(&view), Change::Still);
        for colour in [0, 0xff00, 0] {
            let mut blink = view.clone();
            for y in 70..80 { blink[y * W + 20..y * W + 40].fill(colour); }
            assert_eq!(s.push(&blink), Change::Still);
        }
        assert_eq!(s.pixels, view);
        assert_eq!(s.push(&doc(2000, 0, 0, |line| line)), Change::NoOverlap);
    }
}

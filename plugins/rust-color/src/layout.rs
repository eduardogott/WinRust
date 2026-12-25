//! Where everything in the window is. Two columns: the colour and what changes it; its texts and the history.
use windows_sys::Win32::Foundation::RECT;

/// The smallest window (100 %, with frame) in which nothing is cut off, and the one it opens with.
pub const MIN: (i32, i32) = (620, 440);
pub const START: (i32, i32) = (760, 590);

#[derive(Clone, Copy)]
pub struct Layout {
    /// The colour with its name, and the one before it at the right end.
    pub swatch: RECT,
    pub before: RECT,
    pub pick: RECT,
    pub type_label: RECT,
    pub edit: RECT,
    pub light_label: RECT,
    pub less: RECT,
    pub slider: RECT,
    pub more: RECT,
    pub shades: RECT,
    /// On white, on black, on the colour before.
    pub contrast: [RECT; 3],
    pub format_label: RECT,
    pub format: RECT,
    pub list: RECT,
    pub history_label: RECT,
    pub clear: RECT,
    pub history: RECT,
    pub stay: RECT,
    pub keys: RECT,
    pub status: RECT,
}

fn at(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w.max(0), bottom: y + h.max(0) }
}

/// `px`: logical to real pixels. `history`: the height the history needs at a width. `keys`: width of the button at the
/// bottom, 0 without it; `clear`: width of the button over the history.
pub fn layout(cx: i32, cy: i32, px: impl Fn(i32) -> i32, history: impl Fn(i32) -> i32, keys: i32, clear: i32) -> Layout {
    let (m, gap, label) = (px(12), px(8), px(18));
    let left = ((cx - 3 * m) * 45 / 100).max(px(200));
    let (x, right) = (m + left + m, cx - m - (m + left + m));

    // the bottom rows, over the whole width
    let status = at(m, cy - px(6) - px(20), cx - 2 * m, px(20));
    let stay = at(m, status.top - px(2) - px(26), cx - 2 * m - if keys > 0 { keys + gap } else { 0 }, px(26));
    let bottom = stay.top - px(6);

    // the left column from the bottom up: the swatch takes what is left
    let row = px(24);
    let contrast = [3, 2, 1].map(|i| at(m, bottom - i * row, left, row));
    let shades = at(m, contrast[0].top - px(6) - px(26), left, px(26));
    let slider_top = shades.top - px(6) - px(26);
    let button = px(30);
    let less = at(m, slider_top, button, px(26));
    let more = at(m + left - button, slider_top, button, px(26));
    let slider = at(less.right, slider_top, more.left - less.right, px(26));
    let light_label = at(m, slider_top - label, left, label);
    let edit = at(m, light_label.top - px(6) - px(26), left, px(26));
    let type_label = at(m, edit.top - label, left, label);
    let pick = at(m, type_label.top - px(6) - px(32), left, px(32));
    let swatch = at(m, m, left, pick.top - gap - m);
    let before = RECT { left: swatch.right - left / 4, ..swatch };

    // the right one from both ends: the list takes what is left
    let format_label = at(x, m, right, label);
    let format = at(x, format_label.bottom, right, px(26));
    let history = at(x, bottom - history(right), right, history(right));
    let head = px(26);
    let clear = at(x + right - clear, history.top - px(4) - head, clear, head);
    let history_label = at(x, clear.top + (head - label) / 2, clear.left - x, label);
    let list = at(x, format.bottom + gap, right, clear.top - px(4) - format.bottom - gap);
    Layout {
        swatch, before, pick, type_label, edit, light_label, less, slider, more, shades, contrast, format_label, format, list,
        history_label, clear, history, stay, keys: at(cx - m - keys, stay.top, keys, px(26)), status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(l: &Layout) -> Vec<(&'static str, RECT)> {
        let mut v = vec![
            ("swatch", l.swatch), ("pick", l.pick), ("type", l.type_label), ("edit", l.edit), ("light", l.light_label), ("less", l.less),
            ("slider", l.slider), ("more", l.more), ("shades", l.shades), ("format label", l.format_label), ("format", l.format), ("list", l.list),
            ("history label", l.history_label), ("clear", l.clear), ("history", l.history), ("stay", l.stay), ("keys", l.keys), ("status", l.status),
        ];
        v.extend(l.contrast.map(|r| ("contrast", r)));
        v
    }

    #[test]
    fn nothing_overlaps_or_leaves_the_window_at_any_size_and_scale() {
        for scale in [100, 125, 150, 175, 200, 300] {
            let px = |v: i32| v * scale / 100;
            let history = |w: i32| 30i32.div_euclid(((w + px(5)) / px(31)).max(1)).max(1) * px(31) + px(31);
            // the frame takes about 16 x 39
            for (w, h) in [(MIN.0 - 16, MIN.1 - 39), START, (1900, 1000), (MIN.0 - 16, 1000), (1900, MIN.1 - 39)] {
                let (cx, cy) = (px(w), px(h));
                let l = layout(cx, cy, px, history, px(130), px(110));
                let v = all(&l);
                for (i, (name, r)) in v.iter().enumerate() {
                    assert!(r.left >= 0 && r.top >= 0 && r.right <= cx && r.bottom <= cy, "{name} {scale} {w}x{h}");
                    assert!(r.right - r.left >= px(20) && r.bottom - r.top >= px(16), "{name} is too small, {scale} {w}x{h}: {} x {}", r.right - r.left, r.bottom - r.top);
                    for (other, o) in &v[i + 1..] {
                        assert!(r.right <= o.left || o.right <= r.left || r.bottom <= o.top || o.bottom <= r.top, "{name} over {other}, {scale} {w}x{h}");
                    }
                }
                assert!(l.list.bottom - l.list.top >= px(100), "list, {scale} {w}x{h}");
                assert!(l.swatch.bottom - l.swatch.top >= px(40), "swatch, {scale} {w}x{h}");
            }
        }
    }
}

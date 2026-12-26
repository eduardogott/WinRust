//! The tags of a file in the icon views: a few small coloured dots on the corner of its picture. A tag has no colour of its
//! own, so it gets one from its text: the same tag has the same dot everywhere. Only the list in memory is asked.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{*, tags::names};
use windows_sys::Win32::Graphics::Gdi::HDC;

/// More tags than this show as this many dots; the details pane names them all.
const MOST: usize = 3;

/// Mid tones, told apart on light and dark backgrounds and on the accent of a selection. COLORREF (0x00BBGGRR).
const COLOURS: [u32; 8] = [0x004D48E5, 0x00156BF7, 0x0000B4F0, 0x0058A746, 0x00FF9000, 0x00C64E8E, 0x009F40D6, 0x0094A512];

fn colour(tag: &str) -> u32 {
    // FNV-1a: unlike std's hasher it gives the same colour in every version
    let hash = names::key(tag).bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    COLOURS[hash as usize % COLOURS.len()]
}

/// The square the picture stands in, inside the list's icon rectangle `area` whose top `pad` pixels are blank.
fn picture(area: RECT, side: i32, pad: i32) -> RECT {
    let (w, h) = (area.right - area.left, area.bottom - area.top - pad);
    let side = side.min(w).min(h).max(0);
    let (left, top) = (area.left + (w - side) / 2, area.top + pad + (h - side) / 2);
    RECT { left, top, right: left + side, bottom: top + side }
}

/// `n` dots of diameter `d` in the bottom right corner of `picture`, each over a third of the one before it.
fn places(picture: RECT, d: i32, n: usize) -> Vec<RECT> {
    let (n, step) = (n.min(MOST) as i32, d * 2 / 3);
    let first = picture.right - d - step * (n - 1).max(0);
    (0..n).map(|k| RECT { left: first + step * k, top: picture.bottom - d, right: first + step * k + d, bottom: picture.bottom }).collect()
}

/// The dots of row `i`, over what the list has painted of it.
pub(crate) unsafe fn draw(list: HWND, dc: HDC, i: usize, tags: &[String]) {
    let mut area = RECT { left: LVIR_ICON as i32, ..std::mem::zeroed() };
    if SendMessageW(list, LVM_GETITEMRECT, i, &mut area as *mut _ as isize) == 0 { return; }
    let small = viewmode::small();
    let grouped = ST.with(|c| c.try_borrow().is_ok_and(|s| s.grouped_icons && s.glist == list));
    let pad = if grouped && !small { ui::sc(GROUP_HEAD_PAD) } else { 0 };
    let side = if small { ui::sc(16) } else { thumb() };
    let d = ui::sc(if small { 7 } else if side < ui::sc(96) { 9 } else { 12 });
    let ring = ui::sc(1).max(1);
    for (r, tag) in places(picture(area, side, pad), d, tags.len()).into_iter().zip(tags) {
        // a ring of the list's background keeps the dot off a picture of its own colour
        ui::fill(dc, RECT { left: r.left - ring, top: r.top - ring, right: r.right + ring, bottom: r.bottom + ring }, ui::listbg(), d + 2 * ring);
        ui::fill(dc, r, colour(tag), d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT { RECT { left, top, right, bottom } }
    fn at(r: &RECT) -> (i32, i32, i32, i32) { (r.left, r.top, r.right, r.bottom) }

    #[test]
    fn a_tag_keeps_its_colour_whatever_its_case() {
        assert_eq!(colour("Invoice"), colour("invoice"));
        assert!((0..40).map(|i| colour(&i.to_string())).collect::<std::collections::HashSet<_>>().len() > 4);
    }

    #[test]
    fn the_picture_is_centred_below_the_blank_top() {
        assert_eq!(at(&picture(r(0, 0, 104, 100), 96, 0)), (4, 2, 100, 98));
        assert_eq!(at(&picture(r(10, 20, 106, 146), 96, 30)), (10, 50, 106, 146));
    }

    #[test]
    fn at_most_three_dots_end_in_the_corner() {
        let v = places(r(0, 0, 96, 96), 9, 5);
        assert_eq!(v.iter().map(at).collect::<Vec<_>>(), [(75, 87, 84, 96), (81, 87, 90, 96), (87, 87, 96, 96)]);
        assert_eq!(places(r(0, 0, 16, 16), 7, 1).iter().map(at).collect::<Vec<_>>(), [(9, 9, 16, 16)]);
        assert!(places(r(0, 0, 16, 16), 7, 0).is_empty());
        assert!(places(r(0, 0, 16, 16), 7, 3)[0].left >= 0);
    }
}

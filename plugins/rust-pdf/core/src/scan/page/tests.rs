use super::*;
use crate::draw::{View, draw};
use crate::text::tests::sample;
use hayro::{RenderCache, hayro_interpret::InterpreterSettings};
use std::sync::Arc;

const TEXT: &str = "The quick brown fox jumps over\nthe lazy dog, but the shepherd\nholds the flock behind the hill.\nLight falls through the tall birch\nand the field lies in deep shadow.\nAll that is told of the old bridge\nhas been heard before by children.";

/// A scan of 150 pixels per inch: `skew` in degrees counter-clockwise, `turn` as it lay in the feeder.
fn scan(text: &str, skew: f32, turn: Turn, spots: &[(u32, u32, u32)]) -> Scanned {
    let f = File::new(Arc::new(sample(&[text])), "").unwrap();
    let v = View::whole(&f, 0, Turn::default(), 150.0 / 72.0).unwrap();
    let i = draw(&f, &RenderCache::new(), &InterpreterSettings::default(), v, &[]).unwrap();
    let (w, h) = (i.w as u32, i.h as u32);
    let (sin, cos) = skew.to_radians().sin_cos();
    let mut page = image::RgbImage::from_fn(w, h, |x, y| {
        // paper that is not quite white and not quite even
        let paper = 240 - ((x * 7 + y * 13) % 5) as u8;
        let (dx, dy) = (x as f32 - w as f32 / 2.0, y as f32 - h as f32 / 2.0);
        let (sx, sy) = ((dx * cos - dy * sin + w as f32 / 2.0) as i32, (dx * sin + dy * cos + h as f32 / 2.0) as i32);
        let ink = if sx >= 0 && sy >= 0 && sx < i.w && sy < i.h { (i.px[(sy * i.w + sx) as usize] & 0xFF) as u8 } else { 255 };
        image::Rgb([paper.min(ink); 3])
    });
    for (x, y, r) in spots {
        image::imageops::replace(&mut page, &image::RgbImage::from_pixel(*r, *r, image::Rgb([40; 3])), *x as i64, *y as i64);
    }
    let page = match turn.quarters() {
        1 => image::imageops::rotate90(&page),
        2 => image::imageops::rotate180(&page),
        3 => image::imageops::rotate270(&page),
        _ => page,
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(&page).unwrap();
    Scanned::new(out, 150).unwrap()
}

#[test]
fn crooked_pages_and_those_on_their_head_are_seen() {
    for q in 0..4 {
        let s = scan(TEXT, 0.0, Turn::new(q), &[]);
        assert_eq!((s.empty, s.pose.turn), (false, Some(Turn::new(q).back())), "{q}");
        assert!(s.pose.skew.to_degrees().abs() < 0.15, "{:?}", s.pose);
    }
    for deg in [2.5, -1.2, 5.0] {
        let s = scan(TEXT, deg, Turn::default(), &[]);
        assert!((s.pose.skew.to_degrees() - deg).abs() < 0.2 && s.pose.turn == Some(Turn::default()), "{deg}: {:?}", s.pose);
        // straightened, there is nothing left to do
        let f = s.file(true).unwrap();
        let v = View::whole(&f, 0, Turn::default(), 150.0 / 72.0).unwrap();
        let i = draw(&f, &RenderCache::new(), &InterpreterSettings::default(), v, &[]).unwrap();
        let g = image::GrayImage::from_fn(i.w as u32, i.h as u32, |x, y| image::Luma([(i.px[(y as i32 * i.w + x as i32) as usize] & 0xFF) as u8]));
        assert!(pose::pose(&g).skew.to_degrees().abs() < 0.2, "{deg}");
    }
}

#[test]
fn empty_pages_may_have_dust_but_no_page_number() {
    assert!(scan("", 0.0, Turn::default(), &[]).empty);
    assert!(scan("", 0.0, Turn::default(), &[(500, 800, 3)]).empty);
    assert!(!scan("7", 0.0, Turn::default(), &[]).empty);
    assert!(!scan("page 3 of 7", 0.0, Turn::default(), &[]).empty);
    let s = scan("", 0.0, Turn::default(), &[]);
    assert!(s.ground.iter().all(|c| (236..=241).contains(c)), "{:?}", s.ground);
    assert!(Scanned::new(b"no picture".to_vec(), 300).is_err());
}

use super::*;
use lopdf::{Document, Object, Stream, dictionary};
use std::sync::Arc;

/// A file with a page of 400 x 600 points for each text; its lines stand at 72 points from the left, the first at 100 from the top.
pub(crate) fn sample(pages: &[&str]) -> Vec<u8> {
    let mut d = Document::with_version("1.5");
    let tree = d.new_object_id();
    let font = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let kids: Vec<Object> = pages.iter().map(|t| {
        let mut s = String::from("BT /F1 20 Tf 24 TL 72 500 Td\n");
        for line in t.lines() {
            s += "(";
            line.chars().for_each(|c| if c.is_ascii() { s.push(c) } else { s += &format!("\\{:03o}", c as u32) });
            s += ") Tj T*\n";
        }
        s += "ET";
        let body = d.add_object(Stream::new(dictionary! {}, s.into_bytes()));
        d.add_object(dictionary! { "Type" => "Page", "Parent" => tree, "Contents" => body, "MediaBox" => vec![0.into(), 0.into(), 400.into(), 600.into()], "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } }).into()
    }).collect();
    let n = kids.len() as i64;
    d.objects.insert(tree, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => n }));
    let root = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    d.trailer.set("Root", root);
    let mut out = Vec::new();
    d.save_to(&mut out).unwrap();
    out
}

fn text(s: &str) -> Text {
    read(&File::new(Arc::new(sample(&[s])), "").unwrap(), 0)
}

#[test]
fn letters_have_their_place_and_lines_their_end() {
    let t = text("Hello world\nInforma\u{E7}\u{E3}o 2");
    assert_eq!(t.string(0, usize::MAX), "Hello world\nInforma\u{E7}\u{E3}o 2");
    let h = t.letters[0].at;
    assert!((h.x0 - 72.0).abs() < 0.5 && h.y0 > 80.0 && h.y1 < 110.0 && h.w() > 10.0, "{h:?}");
    let r = t.rects(0, t.letters.len());
    assert_eq!(r.len(), 2);
    assert!(r[1].y0 > r[0].y0 + 20.0);
    assert_eq!(t.rects(3, 3), []);
}

#[test]
fn a_point_finds_its_gap() {
    let t = text("Hello world\nsecond line");
    let l = t.letters[4].at; // o
    assert_eq!((t.place(l.x0 + 1.0, l.y0 + 5.0), t.place(l.x1 - 1.0, l.y0 + 5.0)), (4, 5));
    assert_eq!(t.place(390.0, l.y0 + 5.0), 11, "behind the end of the line");
    assert_eq!(t.place(0.0, 590.0), 12);
    assert!(t.over(l.x0 + 1.0, l.y0 + 5.0) && !t.over(1.0, 1.0));
    assert_eq!((t.word(1), t.word(5), t.word(11), t.word(8)), ((0, 5), (0, 5), (6, 11), (6, 11)));
    assert_eq!((t.line(3), t.line(14)), ((0, 11), (12, 23)));
    let none = Text::default();
    assert_eq!((none.place(1.0, 1.0), none.word(3), none.line(3), none.string(0, 9)), (0, (0, 0), (0, 0), String::new()));
}

#[test]
fn a_page_that_is_not_there_has_no_text() {
    assert_eq!(read(&File::new(Arc::new(sample(&["x"])), "").unwrap(), 7), Text::default());
}

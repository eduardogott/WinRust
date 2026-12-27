//! Text over the picture of a page: nobody sees it, but it can be found, selected and copied.
use super::broken;
use crate::text::{Letter, Text};
use crate::{Failure, Rect};
use hayro::kurbo::{Affine, Point};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// A word on the page as it is seen; `ends`: the last one of its line.
#[derive(Clone, Debug, PartialEq)]
pub struct Word { pub text: String, pub at: Rect, pub ends: bool }

const FONT: &str = "WrWords";

/// The words of a text that a page already has.
pub fn of_text(t: &Text) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut fresh = true;
    for l in &t.letters {
        if l.c.is_whitespace() {
            fresh = true;
            if let (true, Some(w)) = (l.c == '\n', out.last_mut()) {
                w.ends = true;
            }
            continue;
        }
        match out.last_mut().filter(|_| !fresh) {
            Some(w) => {
                w.text.push(l.c);
                w.at = w.at.with(l.at);
            }
            None => out.push(Word { text: l.c.into(), at: l.at, ends: false }),
        }
        fresh = false;
    }
    out
}

impl Text {
    pub fn of_words(words: &[Word]) -> Text {
        let mut letters = Vec::new();
        for w in words {
            let n = w.text.chars().count().max(1) as f32;
            letters.extend(w.text.chars().enumerate().map(|(i, c)| Letter { c, at: Rect { x0: w.at.x0 + w.at.w() * i as f32 / n, x1: w.at.x0 + w.at.w() * (i + 1) as f32 / n, ..w.at } }));
            letters.push(Letter { c: if w.ends { '\n' } else { ' ' }, at: Rect { x0: w.at.x1, ..w.at } });
        }
        Text { letters }
    }
}

/// A font without letters: each code is the character itself, so one font does for every script.
fn font(doc: &mut Document) -> Result<ObjectId, Failure> {
    let info = dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 };
    let look = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => "ArialMT", "Flags" => 32, "ItalicAngle" => 0, "Ascent" => 905, "Descent" => -212, "CapHeight" => 716, "StemV" => 80,
        "FontBBox" => vec![(-665).into(), (-325).into(), 2000.into(), 1040.into()],
    });
    let cid = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "ArialMT", "CIDSystemInfo" => info, "FontDescriptor" => look, "DW" => 500, "CIDToGIDMap" => "Identity",
    });
    let mut map = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
    // a range must stay within one first byte, and there are 100 ranges in a block at most
    for block in (0..=255u32).collect::<Vec<_>>().chunks(100) {
        map += &format!("{} beginbfrange\n", block.len());
        block.iter().for_each(|b| map += &format!("<{b:02X}00> <{b:02X}FF> <{b:02X}00>\n"));
        map += "endbfrange\n";
    }
    map += "endcmap CMapName currentdict /CMap defineresource pop end end";
    let mut map = Stream::new(dictionary! {}, map.into_bytes());
    map.compress().map_err(broken)?;
    let map = doc.add_object(map);
    Ok(doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "ArialMT", "Encoding" => "Identity-H", "DescendantFonts" => vec![cid.into()], "ToUnicode" => map }))
}

/// One font for the whole document.
fn shared_font(doc: &mut Document) -> Result<ObjectId, Failure> {
    if let Ok(id) = doc.trailer.get(FONT.as_bytes()).and_then(Object::as_reference) {
        return Ok(id);
    }
    let id = font(doc)?;
    doc.trailer.set(FONT, id);
    Ok(id)
}

/// Taken out of the trailer again, where it only was a note to this module.
pub fn end(doc: &mut Document) {
    doc.trailer.remove(FONT.as_bytes());
}

fn dictionary(doc: &Document, o: Option<&Object>) -> Dictionary {
    o.and_then(|o| doc.dereference(o).ok()).and_then(|(_, o)| o.as_dict().ok().cloned()).unwrap_or_default()
}

/// `back` leads from the way the page is seen to its own measure.
pub fn add(doc: &mut Document, page: ObjectId, words: &[Word], back: Affine) -> Result<(), Failure> {
    if words.is_empty() {
        return Ok(());
    }
    let mut s = String::from("q BT 3 Tr\n");
    for w in words {
        let mut codes: Vec<u16> = w.text.chars().map(|c| u16::try_from(c as u32).unwrap_or(0xFFFD)).collect();
        let n = codes.len().max(1) as f32;
        codes.push(if w.ends { 10 } else { 32 });
        // letters half as wide as high, then stretched to the width of the word
        let size = (w.at.h() * 0.95).max(1.0);
        let wide = (w.at.w() / (n * 0.5 * size) * 100.0).clamp(1.0, 5000.0);
        let c = (back * Affine::translate(Point::new(w.at.x0 as f64, (w.at.y1 - w.at.h() * 0.22) as f64).to_vec2()) * Affine::scale_non_uniform(1.0, -1.0)).as_coeffs();
        let hex: String = codes.iter().map(|c| format!("{c:04X}")).collect();
        s += &format!("/{FONT} {size:.2} Tf {wide:.1} Tz {:.4} {:.4} {:.4} {:.4} {:.2} {:.2} Tm <{hex}> Tj\n", c[0], c[1], c[2], c[3], c[4], c[5]);
    }
    s += "ET Q\n";
    let font = shared_font(doc)?;
    let mut d = doc.get_dictionary(page).map_err(broken)?.clone();
    // the resources may be shared with other pages: this page gets its own
    let mut res = dictionary(doc, d.get(b"Resources").ok());
    let mut fonts = dictionary(doc, res.get(b"Font").ok());
    fonts.set(FONT, font);
    res.set("Font", fonts);
    d.set("Resources", res);
    let old = match d.get(b"Contents").ok() {
        Some(Object::Reference(r)) => match doc.get_object(*r) {
            Ok(Object::Array(a)) => a.clone(),
            _ => vec![Object::Reference(*r)],
        },
        Some(Object::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    let mut part = |b: Vec<u8>| -> Result<Object, Failure> {
        let mut s = Stream::new(Dictionary::new(), b);
        s.compress().map_err(broken)?;
        Ok(doc.add_object(s).into())
    };
    let mut all = vec![part(b"q\n".to_vec())?];
    all.extend(old);
    all.push(part(format!("\nQ\n{s}").into_bytes())?);
    d.set("Contents", all);
    doc.objects.insert(page, d.into());
    Ok(())
}

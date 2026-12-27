//! Marks as the notes of a PDF: other programs show them and can take them off again.
use super::{broken, photo};
use crate::Failure;
use crate::mark::{Kind, Mark, Picture};
use hayro::kurbo::{Affine, BezPath, PathEl, Shape};
use lopdf::{Document, Object, ObjectId, Stream, StringFormat, dictionary};

pub fn string(s: &str) -> Object {
    let mut b = vec![0xFE, 0xFF];
    s.encode_utf16().for_each(|u| b.extend(u.to_be_bytes()));
    Object::String(b, StringFormat::Hexadecimal)
}

fn path(p: &BezPath) -> String {
    let mut s = String::new();
    let mut at = hayro::kurbo::Point::ZERO;
    for e in p.elements() {
        match *e {
            PathEl::MoveTo(p) => s += &format!("{:.2} {:.2} m ", p.x, p.y),
            PathEl::LineTo(p) => s += &format!("{:.2} {:.2} l ", p.x, p.y),
            PathEl::QuadTo(c, p) => {
                // the same curve with two handles
                let (a, b) = (at.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0));
                s += &format!("{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ", a.x, a.y, b.x, b.y, p.x, p.y);
            }
            PathEl::CurveTo(a, b, p) => s += &format!("{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ", a.x, a.y, b.x, b.y, p.x, p.y),
            PathEl::ClosePath => s += "h ",
        }
        at = e.end_point().unwrap_or(at);
    }
    s
}

fn picture(doc: &mut Document, p: &Picture) -> Result<ObjectId, Failure> {
    let (w, h) = (p.w as i64, p.h as i64);
    let alpha: Vec<u8> = p.px.iter().map(|p| (p >> 24) as u8).collect();
    let mut image = Stream::new(photo::image_dict(w, h, "DeviceRGB"), p.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect());
    if alpha.iter().any(|a| *a != 255) {
        let mut mask = Stream::new(photo::image_dict(w, h, "DeviceGray"), alpha);
        mask.compress().map_err(broken)?;
        let mask = doc.add_object(mask);
        image.dict.set("SMask", mask);
    }
    image.compress().map_err(broken)?;
    Ok(doc.add_object(image))
}

/// `back` leads from the way the page is seen to its own measure.
pub fn add(doc: &mut Document, page: ObjectId, marks: &[Mark], back: Affine) -> Result<(), Failure> {
    let mut made: Vec<Object> = Vec::new();
    for m in marks {
        let p = back * (*m.path).clone();
        let b = p.bounding_box();
        let w = m.width as f64 / 2.0;
        let area: Vec<Object> = [b.x0 - w, b.y0 - w, b.x1 + w, b.y1 + w].into_iter().map(|v| Object::Real(v as _)).collect();
        let [_, r, g, bl] = m.colour.to_be_bytes().map(|c| c as f64 / 255.0);
        let mut res = dictionary! {};
        let body = if let Some(pic) = &m.picture {
            res.set("XObject", dictionary! { "Im" => picture(doc, pic)? });
            // the unit square of the picture, its top at the top of the mark
            let s = m.path.bounding_box();
            let c = (back * Affine::new([s.width(), 0.0, 0.0, -s.height(), s.x0, s.y1])).as_coeffs();
            format!("q {:.4} {:.4} {:.4} {:.4} {:.3} {:.3} cm /Im Do Q", c[0], c[1], c[2], c[3], c[4], c[5])
        } else if m.width > 0.0 {
            format!("{r:.3} {g:.3} {bl:.3} RG {:.2} w 1 J 1 j {}S", m.width, path(&p))
        } else {
            format!("{r:.3} {g:.3} {bl:.3} rg {}f", path(&p))
        };
        let body = if m.kind == Kind::Highlight {
            res.set("ExtGState", dictionary! { "M" => dictionary! { "BM" => "Multiply" } });
            format!("/M gs {body}")
        } else {
            body
        };
        let mut look = Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => area.clone(), "Resources" => res,
            "Group" => dictionary! { "S" => "Transparency" },
        }, body.into_bytes());
        look.compress().map_err(broken)?;
        let look = doc.add_object(look);
        let kind = match m.kind {
            Kind::Highlight => "Highlight",
            Kind::Pen => "Ink",
            _ => "Stamp",
        };
        let mut d = dictionary! {
            "Type" => "Annot", "Subtype" => kind, "Rect" => area, "F" => 4, "P" => page,
            "C" => vec![Object::Real(r as _), Object::Real(g as _), Object::Real(bl as _)],
            "AP" => dictionary! { "N" => look },
        };
        if !m.note.is_empty() {
            d.set("Contents", string(&m.note));
        }
        match m.kind {
            Kind::Highlight => d.set("QuadPoints", quads(m, back)),
            Kind::Pen => d.set("InkList", vec![Object::Array(line(&p))]),
            _ => {}
        }
        made.push(doc.add_object(d).into());
    }
    if made.is_empty() {
        return Ok(());
    }
    let old = doc.get_dictionary(page).map_err(broken)?.get(b"Annots").ok().cloned();
    let mut all = match old {
        Some(Object::Reference(r)) => doc.get_object(r).and_then(Object::as_array).cloned().unwrap_or_default(),
        Some(Object::Array(a)) => a,
        _ => Vec::new(),
    };
    all.extend(made);
    doc.get_dictionary_mut(page).map_err(broken)?.set("Annots", all);
    Ok(())
}

/// The four corners of every line: above left, above right, below left, below right.
fn quads(m: &Mark, back: Affine) -> Vec<Object> {
    let mut out = Vec::new();
    for one in m.path.elements().split(|e| matches!(e, PathEl::ClosePath)).filter(|e| !e.is_empty()) {
        let b = BezPath::from_vec(one.to_vec()).bounding_box();
        for (x, y) in [(b.x0, b.y0), (b.x1, b.y0), (b.x0, b.y1), (b.x1, b.y1)] {
            let p = back * hayro::kurbo::Point::new(x, y);
            out.extend([Object::Real(p.x as _), Object::Real(p.y as _)]);
        }
    }
    out
}

fn line(p: &BezPath) -> Vec<Object> {
    p.elements().iter().filter_map(|e| e.end_point()).flat_map(|p| [Object::Real(p.x as _), Object::Real(p.y as _)]).collect()
}

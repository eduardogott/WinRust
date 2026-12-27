//! Pictures and scanned pages as pages of a PDF. A JPEG goes in as it is.
use super::broken;
use crate::{Failure, Turn, draw};
use image::{DynamicImage, ImageDecoder, ImageReader, metadata::Orientation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use std::io::Cursor;

/// How large the page of a picture is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Paper {
    /// As large as the picture says it is.
    #[default]
    Picture,
    /// Points, upright; it lies when the picture does.
    Fixed(f32, f32),
}

impl Paper {
    pub const A4: Paper = Paper::Fixed(595.28, 841.89);
    pub const LETTER: Paper = Paper::Fixed(612.0, 792.0);
}

#[derive(Clone, Default)]
pub struct Photo<'a> {
    pub bytes: &'a [u8],
    /// Pixels per inch, when it is known from elsewhere.
    pub dpi: Option<f32>,
    pub turn: Turn,
    /// Straightened by this angle, clockwise, in radians.
    pub skew: f32,
    /// What fills the corners then.
    pub ground: [u8; 3],
    pub paper: Paper,
}

pub fn image_dict(w: i64, h: i64, colours: &str) -> Dictionary {
    dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w, "Height" => h, "ColorSpace" => colours, "BitsPerComponent" => 8 }
}

/// The segments of a JPEG before its pixels: marker and content.
fn segments(b: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut i = 2;
    std::iter::from_fn(move || {
        while b.get(i) == Some(&0xFF) && b.get(i + 1) == Some(&0xFF) {
            i += 1;
        }
        let (Some(0xFF), Some(&m), Some(l)) = (b.get(i), b.get(i + 1), b.get(i + 2..i + 4)) else { return None };
        let end = i + 2 + u16::from_be_bytes([l[0], l[1]]) as usize;
        let body = b.get(i + 4..end).filter(|_| b.starts_with(&[0xFF, 0xD8]) && m != 0xDA)?;
        i = end;
        Some((m, body))
    })
}

/// Colours per pixel of a JPEG that any reader shows: 1 or 3 of 8 bits.
fn jpeg_colours(b: &[u8]) -> Option<u8> {
    let (_, f) = segments(b).find(|(m, _)| matches!(m, 0xC0..=0xC2))?;
    (f.first() == Some(&8)).then(|| f.get(5).copied()).flatten().filter(|n| *n == 1 || *n == 3)
}

pub fn jpeg_dpi(b: &[u8]) -> Option<f32> {
    let (_, f) = segments(b).find(|(m, f)| *m == 0xE0 && f.starts_with(b"JFIF\0"))?;
    let d = u16::from_be_bytes([*f.get(8)?, *f.get(9)?]) as f32;
    match f[7] {
        1 => Some(d),
        2 => Some(d * 2.54),
        _ => None,
    }
    .filter(|d| (50.0..=2400.0).contains(d))
}

fn stream(p: &Photo) -> Result<(Stream, u32, u32, Turn), Failure> {
    let system = |e: image::ImageError| Failure::System(e.to_string());
    let mut dec = ImageReader::new(Cursor::new(p.bytes)).with_guessed_format().map_err(|e| Failure::System(e.to_string()))?.into_decoder().map_err(system)?;
    let turned = dec.orientation().unwrap_or(Orientation::NoTransforms);
    let quarter = match turned {
        Orientation::NoTransforms => Some(0),
        Orientation::Rotate90 => Some(1),
        Orientation::Rotate180 => Some(2),
        Orientation::Rotate270 => Some(3),
        _ => None,
    };
    if let (Some(n), Some(q)) = (jpeg_colours(p.bytes), quarter) {
        let (w, h) = dec.dimensions();
        let mut d = image_dict(w as i64, h as i64, if n == 1 { "DeviceGray" } else { "DeviceRGB" });
        d.set("Filter", "DCTDecode");
        return Ok((Stream::new(d, p.bytes.to_vec()), w, h, Turn::new(q)));
    }
    let mut img = DynamicImage::from_decoder(dec).map_err(system)?;
    img.apply_orientation(turned);
    let grey = !img.color().has_color();
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    let mut data = Vec::with_capacity(w as usize * h as usize * if grey { 1 } else { 3 });
    for px in rgba.pixels() {
        let on = |c: u8| ((c as u32 * px[3] as u32 + 255 * (255 - px[3] as u32)) / 255) as u8;
        data.extend(px.0[..if grey { 1 } else { 3 }].iter().map(|c| on(*c)));
    }
    let mut s = Stream::new(image_dict(w as i64, h as i64, if grey { "DeviceGray" } else { "DeviceRGB" }), data);
    s.compress().map_err(broken)?;
    Ok((s, w, h, Turn::default()))
}

pub fn document(p: &Photo) -> Result<Document, Failure> {
    let (mut s, w, h, own) = stream(p)?;
    let turn = own.then(p.turn);
    let (w, h) = (w as f32, h as f32);
    // the page before it is turned, and the picture in its middle
    let (page, size) = match p.paper {
        Paper::Fixed(a, b) => {
            let lies = { let (w, h) = turn.size((w, h)); w > h };
            let page = turn.size(if lies { (b, a) } else { (a, b) });
            let k = (page.0 / w).min(page.1 / h);
            (page, (w * k, h * k))
        }
        Paper::Picture => {
            let k = 72.0 / p.dpi.or_else(|| jpeg_dpi(p.bytes)).unwrap_or(150.0).clamp(20.0, 4800.0);
            ((w * k, h * k), (w * k, h * k))
        }
    };
    let (x, y) = ((page.0 - size.0) / 2.0, (page.1 - size.1) / 2.0);
    let mut c = String::new();
    if p.skew != 0.0 {
        s.dict.set("Interpolate", true); // the pixels of a turned picture show their edges otherwise
        let [r, g, b] = p.ground.map(|v| v as f32 / 255.0);
        let (sin, cos) = (-p.skew).sin_cos();
        let (mx, my) = (page.0 / 2.0, page.1 / 2.0);
        c += &format!("{r:.3} {g:.3} {b:.3} rg 0 0 {:.2} {:.2} re f 1 0 0 1 {mx:.3} {my:.3} cm {cos:.6} {sin:.6} {:.6} {cos:.6} 0 0 cm 1 0 0 1 {:.3} {:.3} cm ", page.0, page.1, -sin, -mx, -my);
    }
    c += &format!("{:.3} 0 0 {:.3} {x:.3} {y:.3} cm /Im Do", size.0, size.1);
    let mut doc = Document::with_version("1.7");
    let tree = doc.new_object_id();
    let id = page_with(&mut doc, s, page, c, turn, tree)?;
    doc.objects.insert(tree, dictionary! { "Type" => "Pages", "Kids" => vec![id.into()], "Count" => 1 }.into());
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", root);
    Ok(doc)
}

fn page_with(doc: &mut Document, image: Stream, size: (f32, f32), content: String, turn: Turn, tree: ObjectId) -> Result<ObjectId, Failure> {
    let image = doc.add_object(image);
    let content = doc.add_object(Stream::new(dictionary! {}, format!("q {content} Q").into_bytes()));
    Ok(doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => tree, "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), Object::Real(size.0 as _), Object::Real(size.1 as _)],
        "Resources" => dictionary! { "XObject" => dictionary! { "Im" => image } },
        "Rotate" => turn.quarters() as i64 * 90,
    }))
}

/// A drawn page as the picture of a new one.
pub fn image_page(doc: &mut Document, i: &draw::Image, size: (f32, f32), turn: Turn, tree: ObjectId) -> Result<ObjectId, Failure> {
    let rgb: Vec<u8> = i.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 88).encode(&rgb, i.w as u32, i.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| Failure::System(e.to_string()))?;
    let mut d = image_dict(i.w as i64, i.h as i64, "DeviceRGB");
    d.set("Filter", "DCTDecode");
    page_with(doc, Stream::new(d, jpeg), size, format!("{:.3} 0 0 {:.3} 0 0 cm /Im Do", size.0, size.1), turn, tree)
}

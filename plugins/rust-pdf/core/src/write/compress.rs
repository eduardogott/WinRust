//! Smaller files: photos and scans lose the pixels nobody sees. Text and drawings stay as they are.
use image::{DynamicImage, GrayImage, RgbImage, imageops::FilterType};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Light, Medium, Strong }

impl Level {
    /// Pixels per inch at most, and the quality of the JPEG.
    fn values(self) -> (f32, u8) {
        match self {
            Level::Light => (300.0, 70),
            Level::Medium => (200.0, 55),
            Level::Strong => (150.0, 40),
        }
    }
}

const REPLACED: [&[u8]; 8] = [b"Filter", b"DecodeParms", b"ColorSpace", b"BitsPerComponent", b"Width", b"Height", b"Length", b"Interpolate"];

/// Pixels that need no knowledge about colours to be written anew.
fn decode(doc: &Document, s: &Stream) -> Option<DynamicImage> {
    let d = &s.dict;
    let get = |k: &[u8]| d.get(k).ok().and_then(|o| doc.dereference(o).ok()).map(|(_, o)| o);
    if get(b"ImageMask").and_then(|o| o.as_bool().ok()) == Some(true) || d.has(b"Decode") || d.has(b"Mask") {
        return None;
    }
    let side = |k| get(k).and_then(|o| o.as_i64().ok()).and_then(|v| u32::try_from(v).ok()).filter(|v| (64..30_000).contains(v));
    let (w, h) = (side(b"Width")?, side(b"Height")?);
    let colours = match get(b"ColorSpace")? {
        Object::Name(n) if n == b"DeviceRGB" => 3,
        Object::Name(n) if n == b"DeviceGray" => 1,
        Object::Array(a) if a.first().and_then(|o| o.as_name().ok()) == Some(b"ICCBased") => doc.dereference(a.get(1)?).ok()?.1.as_stream().ok()?.dict.get(b"N").ok()?.as_i64().ok()?,
        _ => return None,
    };
    let filter = match get(b"Filter") {
        Some(Object::Array(a)) if a.len() == 1 => a[0].as_name().ok(),
        Some(Object::Array(_)) => return None,
        o => o.and_then(|o| o.as_name().ok()),
    };
    match (filter, colours) {
        (Some(b"DCTDecode"), 1 | 3) => image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg).ok().filter(|i| i.color().channel_count() as i64 == colours),
        (None | Some(b"FlateDecode"), 1 | 3) if get(b"BitsPerComponent")?.as_i64().ok()? == 8 => {
            let data = if filter.is_none() { s.content.clone() } else { s.decompressed_content_with_limit(1 << 30).ok()? };
            if colours == 1 { GrayImage::from_raw(w, h, data).map(Into::into) } else { RgbImage::from_raw(w, h, data).map(Into::into) }
        }
        _ => None,
    }
}

fn smaller(doc: &Document, id: ObjectId, dpi: f32, level: Level, grey: bool) -> Option<Stream> {
    let s = doc.get_object(id).ok()?.as_stream().ok()?;
    let mut img = decode(doc, s)?;
    let (most, quality) = level.values();
    if dpi > most * 1.1 {
        let to = |v: u32| ((v as f32 * most / dpi).round() as u32).max(1);
        img = img.resize_exact(to(img.width()), to(img.height()), FilterType::CatmullRom);
    }
    let grey = grey || !img.color().has_color();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    if grey { enc.encode_image(&img.to_luma8()) } else { enc.encode_image(&img.to_rgb8()) }.ok()?;
    if out.len() * 10 > s.content.len() * 9 {
        return None;
    }
    let mut d: Dictionary = s.dict.clone();
    REPLACED.iter().for_each(|k| _ = d.remove(k));
    let new = super::photo::image_dict(img.width() as i64, img.height() as i64, if grey { "DeviceGray" } else { "DeviceRGB" });
    new.iter().for_each(|(k, v)| d.set(k.clone(), v.clone()));
    d.set("Filter", "DCTDecode");
    Some(Stream::new(d, out))
}

pub fn shrink(doc: &mut Document, level: Level, grey: bool) {
    // how fine a picture is, as if it covered its page: never more than it is. The largest page it is on counts.
    let mut found: HashMap<ObjectId, f32> = HashMap::new();
    for page in doc.get_pages().into_values() {
        let inches = area(doc, page) / (72.0 * 72.0);
        for i in doc.get_page_images(page).unwrap_or_default() {
            let dpi = ((i.width as f32 * i.height as f32) / inches.max(0.5)).sqrt();
            found.entry(i.id).and_modify(|d| *d = d.min(dpi)).or_insert(dpi);
        }
    }
    let list: Vec<(ObjectId, f32)> = found.into_iter().collect();
    let (next, made) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(6);
    let shared = &*doc;
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some((id, dpi)) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // a picture that cannot be read stays as it is
                    if let Some(new) = crate::file::guarded(|| smaller(shared, *id, *dpi, level, grey)).flatten() {
                        made.lock().unwrap_or_else(|e| e.into_inner()).push((*id, new));
                    }
                }
            });
        }
    });
    for (id, s) in made.into_inner().unwrap_or_else(|e| e.into_inner()) {
        doc.objects.insert(id, s.into());
    }
    doc.compress();
}

fn area(doc: &Document, page: ObjectId) -> f32 {
    let sides = || -> Option<f32> {
        let d = doc.get_dictionary(page).ok()?;
        let (_, a) = doc.dereference(d.get(b"MediaBox").ok()?).ok()?;
        let v: Vec<f32> = a.as_array().ok()?.iter().filter_map(|o| o.as_float().ok()).collect();
        (v.len() == 4).then(|| ((v[2] - v[0]) * (v[3] - v[1])).abs())
    };
    sides().unwrap_or(595.0 * 842.0)
}

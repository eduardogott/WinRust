//! A page as the scanner sent it, and what can be told from it.
mod blank;
mod blobs;
mod lines;
mod pose;

pub use pose::Pose;

use crate::write::{Photo, from_photo, jpeg_dpi};
use crate::{Failure, File, Turn};
use image::{DynamicImage, imageops::FilterType};

#[derive(Clone, Debug)]
pub struct Scanned {
    pub bytes: Vec<u8>,
    /// Pixels per inch.
    pub dpi: f32,
    pub pose: Pose,
    pub empty: bool,
    /// The colour of the paper.
    pub ground: [u8; 3],
}

fn shrunk(img: &DynamicImage, width: u32) -> DynamicImage {
    if img.width() <= width { img.clone() } else { img.resize_exact(width, (img.height() as u64 * width as u64 / img.width() as u64).max(1) as u32, FilterType::Triangle) }
}

impl Scanned {
    /// `dpi`: what was asked for; the picture itself may know better.
    pub fn new(bytes: Vec<u8>, dpi: u32) -> Result<Scanned, Failure> {
        let looked = crate::file::guarded(|| {
            let img = image::load_from_memory(&bytes).ok()?;
            let dpi = jpeg_dpi(&bytes).unwrap_or(dpi as f32);
            let empty = blank::ink(&shrunk(&img, 1240).to_luma8()) < blank::EMPTY;
            let pose = if empty { Pose::default() } else { pose::pose(&shrunk(&img, (img.width() as f32 * 150.0 / dpi).max(1.0) as u32).to_luma8()) };
            Some((dpi, pose, empty, ground(&shrunk(&img, 240))))
        });
        let (dpi, pose, empty, ground) = looked.flatten().ok_or(Failure::Broken)?;
        Ok(Scanned { bytes, dpi, pose, empty, ground })
    }

    /// A file of one page; `right`: straightened and upright.
    pub fn file(&self, right: bool) -> Result<File, Failure> {
        let (skew, turn) = if right { (self.pose.skew, self.pose.turn.unwrap_or_default()) } else { (0.0, Turn::default()) };
        from_photo(&Photo { bytes: &self.bytes, dpi: Some(self.dpi), turn, skew, ground: self.ground, ..Default::default() })
    }
}

/// The mean of the brightest quarter.
fn ground(img: &DynamicImage) -> [u8; 3] {
    let mut px: Vec<[u8; 3]> = img.to_rgb8().pixels().map(|p| p.0).collect();
    px.sort_unstable_by_key(|p| std::cmp::Reverse(p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32));
    px.truncate(px.len().div_ceil(4));
    let n = px.len().max(1) as u32;
    [0, 1, 2].map(|c| (px.iter().map(|p| p[c] as u32).sum::<u32>() / n) as u8)
}


/// Some drivers only give plain pixels: a JPEG of them, or what it was already.
pub fn compact(b: Vec<u8>) -> Vec<u8> {
    if !b.starts_with(b"BM") {
        return b;
    }
    let mut out = Vec::new();
    let done = crate::file::guarded(|| {
        let i = image::load_from_memory_with_format(&b, image::ImageFormat::Bmp).ok()?.to_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&i).ok()
    });
    if done.flatten().is_some() { out } else { b }
}

#[cfg(test)]
mod tests;

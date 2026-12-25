//! The frames of an animated picture, decoded one by one as they are asked for: the thread that decoded the picture stays
//! and is one frame ahead of the screen. It ends when the viewer drops its end of the channel (another picture, the window
//! closed).
use super::{Ask, Shot, WM_SHOT, compose::{self, After, Area, Canvas}};
use crate::{BG, cache::ScaleKey, decode::{self, Img}};
use std::{fs::File, sync::mpsc::Receiver};
use windows::{
    Win32::{Graphics::Imaging::*, System::{Com::StructuredStorage::PROPVARIANT, Variant::{VT_UI1, VT_VECTOR}}},
    core::*,
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::PostMessageW};

/// Some seven copies of a frame are held at the worst; a picture past this is shown standing still.
const MAX_PIXELS: i64 = 50_000_000;

pub(crate) struct Film {
    factory: IWICImagingFactory,
    decoder: IWICBitmapDecoder,
    _file: File, // the decoder reads through its handle, so it goes last
    canvas: Canvas,
    count: u32,
    next: u32,
    repeats: Option<u32>, // as in the file; None = for ever
    left: Option<u32>,
    webp: bool,
}

fn number(q: &IWICMetadataQueryReader, name: PCWSTR) -> Option<u32> {
    let mut v = PROPVARIANT::default();
    unsafe { q.GetMetadataByName(name, &mut v).ok()? };
    u32::try_from(&v).ok()
}

/// A block of bytes (VT_VECTOR | VT_UI1).
fn bytes(q: &IWICMetadataQueryReader, name: &str) -> Option<Vec<u8>> {
    let mut v = PROPVARIANT::default();
    unsafe {
        q.GetMetadataByName(&HSTRING::from(name), &mut v).ok()?;
        let raw = &v.Anonymous.Anonymous;
        if raw.vt.0 != VT_VECTOR.0 | VT_UI1.0 || raw.Anonymous.caub.pElems.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(raw.Anonymous.caub.pElems, raw.Anonymous.caub.cElems as usize).to_vec())
    }
}

/// The loop count of the NETSCAPE2.0 block; other application blocks (XMP, a colour profile) can stand before it.
fn gif_loop(q: &IWICMetadataQueryReader) -> Option<u16> {
    (0..8).find_map(|i| {
        let name = bytes(q, &format!("/[{i}]appext/Application"))?;
        if !name.starts_with(b"NETSCAPE2.0") && !name.starts_with(b"ANIMEXTS1.0") {
            return None;
        }
        loop_count(&bytes(q, &format!("/[{i}]appext/Data"))?)
    })
}

/// The data: its length, 1 for "loop", the count.
fn loop_count(data: &[u8]) -> Option<u16> {
    match data {
        [len, 1, lo, hi, ..] if *len >= 3 => Some(u16::from_le_bytes([*lo, *hi])),
        _ => None,
    }
}

impl Film {
    /// None = not animated, or too big to play: the ordinary decoder shows it.
    pub(crate) fn open(factory: &IWICImagingFactory, decoder: &IWICBitmapDecoder, file: File) -> Option<Film> {
        unsafe {
            let format = decoder.GetContainerFormat().ok()?;
            let (gif, webp) = (format == GUID_ContainerFormatGif, format == GUID_ContainerFormatWebp);
            let count = decoder.GetFrameCount().ok()?;
            // a GIF of one frame also needs the canvas: the frame may be smaller than the picture
            if !gif && !(webp && count > 1) {
                return None;
            }
            let meta = decoder.GetMetadataQueryReader().ok();
            let of = |name| meta.as_ref().and_then(|q| number(q, name));
            let first = area_of(&decoder.GetFrame(0).ok()?, webp)?;
            let (w, h) = if webp {
                (first.w, first.h)
            } else {
                let side = |n: Option<u32>| n.unwrap_or(0).min(0xFFFF) as i32;
                compose::canvas_size((side(of(w!("/logscrdesc/Width"))), side(of(w!("/logscrdesc/Height")))), first)
            };
            if w <= 0 || h <= 0 || w as i64 * h as i64 > MAX_PIXELS {
                return None;
            }
            let repeats = if webp {
                compose::webp_repeats(of(w!("/ANIM/LoopCount")).map(|n| n.min(0xFFFF) as u16))
            } else {
                compose::gif_repeats(meta.as_ref().and_then(gif_loop))
            };
            Some(Film { factory: factory.clone(), decoder: decoder.clone(), _file: file, canvas: Canvas::new(w, h), count, next: 0, repeats, left: repeats, webp })
        }
    }

    pub(crate) fn frames(&self) -> u32 {
        self.count
    }

    fn rewind(&mut self) {
        (self.next, self.left) = (0, self.repeats);
        self.canvas.reset();
    }

    /// Draws the next frame on the canvas and returns how long it stays; None after the last one of the last round.
    fn advance(&mut self) -> Option<u32> {
        loop {
            if self.next >= self.count {
                if self.count < 2 || self.left == Some(0) {
                    return None;
                }
                self.left = self.left.map(|n| n - 1);
                self.next = 0;
                self.canvas.reset();
            }
            if let Ok(delay) = self.lay(self.next) {
                self.next += 1;
                return Some(delay);
            }
            // a damaged or cut-off file: what came before it is the whole animation
            if self.next == 0 {
                return None;
            }
            self.count = self.next;
        }
    }

    fn lay(&mut self, i: u32) -> Result<u32> {
        unsafe {
            let frame = self.decoder.GetFrame(i)?;
            let meta = frame.GetMetadataQueryReader().ok();
            let of = |name| meta.as_ref().and_then(|q| number(q, name));
            let whole = area_of(&frame, self.webp).ok_or_else(|| Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
            let (delay, then) = if self.webp {
                (of(w!("/ANMF/FrameDuration")).unwrap_or(100), After::Clear) // Windows gives them finished
            } else {
                (of(w!("/grctlext/Delay")).unwrap_or(0).saturating_mul(10), compose::after(of(w!("/grctlext/Disposal")).unwrap_or(0) as u16))
            };
            let seen = compose::visible(whole, self.canvas.w, self.canvas.h);
            let mut patch = Vec::new();
            if let Some(a) = seen {
                let conv = self.factory.CreateFormatConverter()?;
                conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
                patch.resize(a.w as usize * a.h as usize * 4, 0);
                conv.CopyPixels(&WICRect { X: a.x - whole.x, Y: a.y - whole.y, Width: a.w, Height: a.h }, a.w as u32 * 4, &mut patch)?;
            }
            self.canvas.draw(seen, &patch, then);
            Ok(compose::delay_ms(delay))
        }
    }

    /// The canvas as the viewer keeps pictures.
    fn picture(&self) -> Img {
        Img::over(self.canvas.w, self.canvas.h, self.canvas.px.clone(), BG)
    }

    /// The first frame and its delay.
    pub(crate) fn first(&mut self) -> Option<(Img, u32)> {
        let delay = self.advance()?;
        Some((self.picture(), delay))
    }

    /// Width, height and pixels of frame `n`, premultiplied and with its transparency.
    pub(crate) fn canvas_at(mut self, n: u32) -> Option<(i32, i32, Vec<u8>)> {
        while self.next <= n.min(self.count - 1) {
            self.lay(self.next).ok()?;
            self.next += 1;
        }
        Some((self.canvas.w, self.canvas.h, self.canvas.px))
    }

    /// The next frame, turned as the picture is on the screen and already scaled to its size there.
    pub(super) fn shot(&mut self, ask: &Ask) -> Option<Shot> {
        if ask.restart {
            self.rewind();
        }
        let delay = self.advance()?;
        let img = decode::turned_by(self.picture(), ask.turns);
        let fits = |k: &ScaleKey| k.src_x + k.src_w <= img.w && k.src_y + k.src_h <= img.h;
        let small = ask.scale.filter(fits).and_then(|k| Some((k, decode::scaled_rect(&img, k.src_x, k.src_y, k.src_w, k.src_h, k.dst_w, k.dst_h)?)));
        Some(Shot { img, at: self.next - 1, delay, turns: ask.turns, small })
    }

    /// Answers the viewer's requests until it hangs up.
    pub(crate) fn serve(mut self, hwnd: isize, id: u32, asks: Receiver<Ask>) {
        while let Ok(ask) = asks.recv() {
            let answer = Box::into_raw(Box::new((id, self.shot(&ask))));
            if unsafe { PostMessageW(hwnd as HWND, WM_SHOT, 0, answer as isize) } == 0 {
                drop(unsafe { Box::from_raw(answer) });
                return;
            }
        }
    }
}

/// Where a frame lies on the canvas.
fn area_of(frame: &IWICBitmapFrameDecode, whole: bool) -> Option<Area> {
    let (mut w, mut h) = (0u32, 0u32);
    unsafe { frame.GetSize(&mut w, &mut h).ok()? };
    let (w, h) = (i32::try_from(w).ok()?, i32::try_from(h).ok()?);
    let meta = unsafe { frame.GetMetadataQueryReader() }.ok().filter(|_| !whole);
    let of = |name| meta.as_ref().and_then(|q| number(q, name)).unwrap_or(0).min(0xFFFF) as i32;
    Some(Area { x: of(w!("/imgdesc/Left")), y: of(w!("/imgdesc/Top")), w, h })
}

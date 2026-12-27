//! The pictures of a page, read by a thread of their own. Only files of this PC and its network: never an address of the web.
use super::gfx::Gfx;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::SystemTime;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::{HSTRING, Interface, Result};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_PICTURE: u32 = WM_APP + 1;
/// Larger ones are read smaller.
const MOST: u32 = 1600;
/// Pixels that are kept.
const KEEP: usize = 60_000_000;

struct Pixels { w: u32, h: u32, px: Vec<u8> }
struct Come { path: PathBuf, got: Option<Pixels> }
enum State { Asked, Gone, Here { bitmap: Option<ID2D1Bitmap>, px: Pixels, used: u64 } }

#[derive(Default)]
pub struct Pictures {
    all: HashMap<PathBuf, (State, Option<SystemTime>)>,
    ask: Option<Sender<PathBuf>>,
    come: Option<Receiver<Come>>,
    pub window: isize,
    clock: u64,
}

fn time(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Pictures {
    /// None: not there, or not yet.
    pub fn size(&mut self, p: &Path) -> Option<(u32, u32)> {
        match self.all.get(p) {
            Some((State::Here { px, .. }, _)) => Some((px.w, px.h)),
            Some(_) => None,
            None => {
                self.all.insert(p.to_path_buf(), (State::Asked, None));
                if self.ask.is_none() { self.start() }
                if let Some(s) = &self.ask { _ = s.send(p.to_path_buf()) }
                None
            }
        }
    }

    fn start(&mut self) {
        let (ask, asked) = channel::<PathBuf>();
        let (give, come) = channel();
        let window = self.window;
        std::thread::spawn(move || {
            unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
            for path in asked {
                let got = read(&path).ok();
                if give.send(Come { path, got }).is_err() { return }
                unsafe { PostMessageW(window as _, WM_PICTURE, 0, 0) };
            }
        });
        (self.ask, self.come) = (Some(ask), Some(come));
    }

    /// Takes what the thread has read. true: there was something.
    pub fn take(&mut self) -> bool {
        let Some(c) = &self.come else { return false };
        let mut any = false;
        for n in c.try_iter() {
            let t = time(&n.path);
            self.clock += 1;
            let s = n.got.map_or(State::Gone, |px| State::Here { bitmap: None, px, used: self.clock });
            self.all.insert(n.path, (s, t));
            any = true;
        }
        any
    }

    /// Files that are other ones by now, or have come, are read again. true: there are such.
    pub fn look_again(&mut self) -> bool {
        let before = self.all.len();
        self.all.retain(|p, (s, t)| matches!(s, State::Asked) || time(p) == *t);
        self.all.len() != before
    }

    pub fn bitmap(&mut self, g: &Gfx, p: &Path) -> Option<ID2D1Bitmap> {
        self.clock += 1;
        let (State::Here { bitmap, px, used }, _) = self.all.get_mut(p)? else { return None };
        *used = self.clock;
        if bitmap.is_none() { *bitmap = g.bitmap(&px.px, px.w, px.h) }
        bitmap.clone()
    }

    /// After a page was drawn: lets the pictures go that were not seen for longest.
    pub fn tidy(&mut self) {
        let size = |s: &State| if let State::Here { px, .. } = s { px.px.len() / 4 } else { 0 };
        let mut all: usize = self.all.values().map(|s| size(&s.0)).sum();
        while all > KEEP {
            let Some((p, n)) = self.all.iter().filter_map(|(p, s)| if let State::Here { used, .. } = &s.0 { Some((used, p, size(&s.0))) } else { None }).min_by_key(|x| x.0).map(|x| (x.1.clone(), x.2)) else { return };
            self.all.remove(&p);
            all -= n.max(1);
        }
    }

    /// Bitmaps belong to the target they were made for.
    pub fn forget(&mut self) {
        self.all.clear();
    }
}

fn read(p: &Path) -> Result<Pixels> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let d = f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let mut src: IWICBitmapSource = d.GetFrame(0)?.cast()?;
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h)?;
        if w > MOST || h > MOST {
            let s = MOST as f64 / w.max(h) as f64;
            (w, h) = (((w as f64 * s) as u32).max(1), ((h as f64 * s) as u32).max(1));
            let small = f.CreateBitmapScaler()?;
            small.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
            src = small.cast()?;
        }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0; w as usize * h as usize * 4];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(Pixels { w, h, px })
    }
}

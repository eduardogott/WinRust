//! A still picture of all monitors, read pixel by pixel. What GDI gives: on an HDR monitor Windows' own SDR version of the
//! picture, black where a program forbids captures, and the colours before Night light.
use super::lens::Rect;
use crate::colour::Rgb;
use std::ptr::null_mut;
use winrust_gui::gui::*;
use windows_sys::Win32::Graphics::Gdi::*;

/// A 32-bit picture in memory with a DC to draw from and into; rows from the top, 0x00RRGGBB.
pub struct Picture {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
}

impl Picture {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 || w as i64 * h as i64 > 1 << 29 {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Picture { dc, bmp, old, bits: bits.cast(), w, h })
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            GdiFlush(); // GDI may still be drawing into it
            std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize)
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        let inside = (0..self.w).contains(&x) && (0..self.h).contains(&y);
        inside.then(|| Rgb::from_hex(unsafe { *self.bits.add(y as usize * self.w as usize + x as usize) }))
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

/// The screens and where their picture starts: left of or above the main monitor that is negative.
pub struct Frame {
    pub picture: Picture,
    pub x: i32,
    pub y: i32,
}

impl Frame {
    /// The thread must be per-monitor aware, else the sizes are not the real ones.
    pub fn capture() -> Option<Self> {
        unsafe {
            let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let mut picture = Picture::new(GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN))?;
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return None;
            }
            let ok = BitBlt(picture.dc, 0, 0, picture.w, picture.h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0; // layered windows too
            ReleaseDC(null_mut(), screen);
            picture.pixels(); // waits for GDI
            ok.then_some(Frame { picture, x, y })
        }
    }
}

/// The scale of a monitor, 96 = 100 %. The thread must be per-monitor aware.
pub fn dpi(m: HMONITOR) -> u32 {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let (mut x, mut y) = (0, 0);
    if unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) } < 0 || x == 0 { 96 } else { x }
}

/// The monitor at a point of the picture, in the picture's coordinates, and its scale.
pub fn monitor(frame: &Frame, at: (i32, i32)) -> (Rect, u32) {
    unsafe {
        let m = MonitorFromPoint(POINT { x: at.0 + frame.x, y: at.1 + frame.y }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut info) == 0 {
            return (Rect { left: 0, top: 0, right: frame.picture.w, bottom: frame.picture.h }, 96);
        }
        let r = info.rcMonitor;
        (Rect { left: r.left - frame.x, top: r.top - frame.y, right: r.right - frame.x, bottom: r.bottom - frame.y }, dpi(m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_holds_what_gdi_draws_and_ends_at_its_edges() {
        let mut p = Picture::new(4, 3).unwrap();
        unsafe { SetPixel(p.dc, 3, 2, 0xCC6633) }; // a COLORREF
        assert_eq!(p.pixels()[11] & 0xFF_FFFF, 0x3366CC);
        assert_eq!(p.get(3, 2), Some(Rgb::from_hex(0x3366CC)));
        for (x, y) in [(-1, 0), (0, -1), (4, 0), (0, 3), (i32::MIN, i32::MAX)] {
            assert_eq!(p.get(x, y), None);
        }
        assert!(Picture::new(0, 5).is_none() && Picture::new(-1, 5).is_none() && Picture::new(i32::MAX, i32::MAX).is_none());
    }
}

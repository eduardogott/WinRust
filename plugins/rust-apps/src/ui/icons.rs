//! Program icons, loaded in a worker.
use crate::{com::Com, store, ui::rows::Source};
use std::ptr::{null, null_mut};
use windows::{Win32::{Foundation::SIZE, UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY}}, core::HSTRING};
use windows_sys::Win32::{
    Graphics::Gdi::{BITMAP, CreateBitmap, DeleteObject, GetObjectW, HBITMAP},
    UI::{Shell::{SHGSI_ICON, SHGSI_SMALLICON, SHGetStockIconInfo, SHSTOCKICONINFO, SIID_APPLICATION}, WindowsAndMessaging::*},
};

/// The general program icon; the caller destroys it.
pub fn plain() -> HICON {
    unsafe {
        let mut i: SHSTOCKICONINFO = std::mem::zeroed();
        i.cbSize = size_of::<SHSTOCKICONINFO>() as u32;
        if SHGetStockIconInfo(SIID_APPLICATION, SHGSI_ICON | SHGSI_SMALLICON, &mut i) == 0 { i.hIcon } else { null_mut() }
    }
}

fn from_file(file: &str, index: i32, px: i32) -> HICON {
    let mut f: Vec<u16> = file.encode_utf16().collect();
    if f.len() >= 260 {
        return null_mut();
    }
    f.resize(260, 0);
    let mut icon = null_mut();
    unsafe { PrivateExtractIconsW(f.as_ptr(), index, px, px, &mut icon, null_mut(), 1, 0) };
    icon
}

fn from_shell(name: &str, px: i32) -> Option<HICON> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(name), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?.0 as HBITMAP;
        let mut b: BITMAP = std::mem::zeroed();
        let mut icon = null_mut();
        if GetObjectW(bmp, size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) != 0 {
            let mask = CreateBitmap(b.bmWidth, b.bmHeight, 1, 1, null());
            icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: bmp });
            DeleteObject(mask);
        }
        DeleteObject(bmp);
        (!icon.is_null()).then_some(icon)
    }
}

/// Loads the icon of each row and hands it to `out` (which owns it then) until that says stop.
pub fn load(rows: Vec<Source>, px: i32, out: impl Fn(usize, HICON) -> bool) {
    let _com = Com::shared();
    for (i, s) in rows.iter().enumerate() {
        let icon = match s {
            Source::Classic(e) => e.icon().map_or(null_mut(), |(f, n)| from_file(&f, n, px)),
            Source::Store(a) => store::icon_name(&a.full).and_then(|n| from_shell(&n, px)).unwrap_or(null_mut()),
        };
        if !icon.is_null() && !out(i, icon) {
            return;
        }
    }
}

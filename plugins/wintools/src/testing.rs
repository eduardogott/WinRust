//! For the tests that open a real window: waiting for its messages, and a picture of it.
use crate::gui::*;
use std::path::PathBuf;
use windows_sys::Win32::Graphics::Gdi::*;

/// One window test at a time: they share the screen, the focus and the mouse, and a program has only one thread with windows.
pub fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn pump(until: impl Fn() -> bool) {
    let begin = std::time::Instant::now();
    let mut m: MSG = unsafe { std::mem::zeroed() };
    loop {
        while unsafe { PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&m) };
            assert!(begin.elapsed().as_secs() < 20, "the messages do not end: {:#x}", m.message);
        }
        if until() {
            return;
        }
        assert!(begin.elapsed().as_secs() < 20, "waited in vain");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// A picture of the window, for a person to look at: only where WINRUST_SHOTS names a folder.
pub fn shot(h: HWND, name: &str) {
    let Some(dir) = std::env::var_os("WINRUST_SHOTS") else { return };
    unsafe {
        RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
        let (cx, cy) = client(h);
        let screen = GetDC(h);
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: cx, biHeight: -cy, biPlanes: 1, biBitCount: 32, ..bi.bmiHeader };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, cx, cy, screen, 0, 0, SRCCOPY);
        GdiFlush();
        let data = std::slice::from_raw_parts(bits as *const u8, (cx * cy * 4) as usize);
        let mut out = vec![b'B', b'M'];
        out.extend((54 + data.len() as u32).to_le_bytes());
        out.extend([0; 4]);
        out.extend(54u32.to_le_bytes());
        out.extend(std::slice::from_raw_parts(&bi.bmiHeader as *const _ as *const u8, 40));
        out.extend(data);
        std::fs::write(PathBuf::from(dir).join(name), out).unwrap();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(h, screen);
    }
}

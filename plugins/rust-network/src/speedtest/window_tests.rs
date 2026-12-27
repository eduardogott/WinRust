//! The window with made-up numbers. It sends nothing; `WINRUST_SHOTS=<folder>` keeps pictures of it.
use super::*;
use windows_sys::Win32::Graphics::Gdi::*;

fn shot(h: HWND, name: &str) {
    let Some(dir) = std::env::var_os("WINRUST_SHOTS") else { return };
    unsafe {
        let start = std::time::Instant::now();
        let mut m: MSG = std::mem::zeroed();
        while start.elapsed().as_millis() < 600 {
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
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
        std::fs::write(std::path::PathBuf::from(dir).join(name), out).unwrap();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(h, screen);
    }
}

#[test]
fn the_window_shows_a_test_and_esc_ends_only_the_test() {
    let h = make(true);
    unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    assert_eq!(text(item(h, START)), words::start());
    assert_eq!(text(item(h, STATUS)), "", "nothing runs before Start");
    let list = item(h, LIST);
    row(list, &["2026-12-27 10:00", "Ethernet", "12,4", "1,1", "93,2", "18,0"]);
    let curve = |high: f64| (1..=50).map(|i| (i as f64 * 0.2, high * (1.0 - (-(i as f64) / 6.0).exp()) + (i % 4) as f64)).collect::<Vec<_>>();
    let shared = Arc::new(Shared::default());
    *shared.live() = Live { stage: Stage::Up, ping: Some(12.4), jitter: Some(1.1), down: curve(94.0), up: curve(19.0)[..20].to_vec(), down_result: Some(93.2), up_result: None, used: 131_000_000 };
    let theirs = shared.clone();
    JOB.set(Some(Job { shared, finished: Arc::default(), written: Arc::default() }));
    tick(h);
    assert_eq!(text(item(h, START)), words::cancel());
    shot(h, "speed-running.bmp");
    OPEN.set(true);
    send(h, WM_COMMAND, IDCANCEL as usize, 0);
    assert!(theirs.cancel.load(Relaxed) && OPEN.get(), "Esc cancels first");
    assert_eq!(text(item(h, START)), words::start());
    send(h, WM_COMMAND, IDCANCEL as usize, 0);
    assert!(!OPEN.get());
    unsafe { SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(640), px(500), SWP_NOMOVE | SWP_NOZORDER) };
    shot(h, "speed-small.bmp");
    unsafe { DestroyWindow(h) };
}

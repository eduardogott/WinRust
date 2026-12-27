//! The real window with windows of the test's own standing for other programs', and a picture of it.
use super::*;
use crate::testing::{alone, pump, shot};
use std::ptr::{null, null_mut};

fn other(title: &str, x: i32, y: i32) -> HWND {
    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    unsafe {
        let class = w("winrust-test-other");
        let wc = WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        CreateWindowExW(0, class.as_ptr(), w(title).as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, x, y, 400, 300, null_mut(), null_mut(), null_mut(), null())
    }
}

fn top(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

fn at(h: HWND) -> (i32, i32, i32, i32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(h, &mut r) };
    (r.left, r.top, r.right, r.bottom)
}

#[test]
fn pin_fade_save_restore_and_leave_as_found() {
    let _one = alone();
    // the files of the person who runs the tests are left alone
    let dir = std::env::temp_dir().join(format!("winrust-windows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    unsafe {
        std::env::set_var("APPDATA", &dir);
        std::env::set_var("WINRUST_SHORTCUTS", dir.join("shortcuts.txt"));
    }
    OWN.set(0); // the test's own windows stand for other programs'
    let (a, b) = (other("Letter - Notepad", 40, 40), other("Budget - Calc", 300, 200));
    let h = make();
    unsafe { ShowWindow(h, SW_SHOW) };
    refresh(h);
    pump(|| true);
    assert!(sys::list(0).iter().any(|x| x.h == a as isize && x.title == "Letter - Notepad"));
    assert!(sys::ordinary(a, std::process::id()).is_none(), "own windows are left alone");

    actions::pin(h, a);
    assert!(top(a) && change::is_pinned(a as isize));
    assert_eq!(frame::windows().iter().map(|f| f.0).collect::<Vec<_>>(), [a as isize]);
    change::set_opacity(b, 60).unwrap();
    assert_eq!(change::opacity_of(b), 60);
    change::set_opacity(b, 10).unwrap();
    assert_eq!(change::opacity_of(b), opacity::LEAST);
    change::set_opacity(b, 100).unwrap();
    assert_eq!(unsafe { GetWindowLongW(b, GWL_EXSTYLE) } as u32 & WS_EX_LAYERED, 0, "as it was");
    change::set_opacity(b, 70).unwrap();

    // a window layered by its program gets that back
    unsafe {
        SetWindowLongW(a, GWL_EXSTYLE, GetWindowLongW(a, GWL_EXSTYLE) | WS_EX_LAYERED as i32);
        SetLayeredWindowAttributes(a, 0, 200, LWA_ALPHA);
    }
    change::set_opacity(a, 50).unwrap();
    change::set_opacity(a, 100).unwrap();
    assert_eq!(change::opacity_of(a), opacity::percent(200));

    // the layout: saved, windows moved and put back
    let saved = layouts::capture("Test".into(), 0);
    assert!(saved.windows.len() >= 2);
    layouts::change(|f| _ = f.put(saved)).unwrap();
    let before = (at(a), at(b));
    unsafe {
        MoveWindow(a, 500, 300, 420, 320, 1);
        ShowWindow(b, SW_MAXIMIZE);
    }
    actions::restore(h, "Test");
    pump(|| true);
    assert_eq!((at(a), at(b)), before);
    view::layouts(h);
    assert_eq!(view::chosen_layout(h).as_deref(), Some("Test"));
    view::windows(h);
    view::select(ui::item(h, ui::LIST), 0);
    pump(|| true);
    shot(h, "windows.bmp");

    // another keeper's marks are taken over, and everything is undone at the end
    change::adopt();
    unsafe { DestroyWindow(h) };
    assert!(!top(a));
    assert_eq!(change::opacity_of(b), 100);
    assert!(frame::windows().is_empty());
    unsafe {
        DestroyWindow(a);
        DestroyWindow(b);
    }
    pump(|| true);
    let _ = std::fs::remove_dir_all(&dir);
}

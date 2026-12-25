use super::*;
use crate::{loading, wide, wndproc};
use std::{path::PathBuf, ptr::{null, null_mut}};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct F { at: (u16, u16), size: (u16, u16), px: &'static [u8], delay: u16, disposal: u8 }

/// A GIF of four colours: 0 = transparent, 1 = red, 2 = green, 3 = blue.
fn gif(screen: (u16, u16), looped: Option<u16>, frames: &[F]) -> Vec<u8> {
    let mut g = b"GIF89a".to_vec();
    let le = |v: u16| v.to_le_bytes();
    g.extend([le(screen.0), le(screen.1)].concat());
    g.extend([0b1000_0001, 0, 0]); // a global table of 4 colours
    g.extend([0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]);
    g.extend(b"\x21\xFF\x0BXMP DataXMP\x02hi\x00"); // another program's block before the loop block
    if let Some(n) = looped {
        g.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01");
        g.extend(le(n));
        g.push(0);
    }
    for f in frames {
        g.extend([0x21, 0xF9, 4, f.disposal << 2 | 1]);
        g.extend(le(f.delay));
        g.extend([0, 0, 0x2C]);
        g.extend([le(f.at.0), le(f.at.1), le(f.size.0), le(f.size.1)].concat());
        g.extend([0, 2]);
        // LZW that never packs: a clear code before every second pixel keeps the codes at 3 bits
        let mut bits: Vec<u8> = Vec::new();
        let codes = f.px.chunks(2).flat_map(|p| std::iter::once(4).chain(p.iter().copied())).chain([5]);
        codes.for_each(|c| (0..3).for_each(|b| bits.push(c >> b & 1)));
        let data: Vec<u8> = bits.chunks(8).map(|b| b.iter().enumerate().fold(0, |v, (i, x)| v | x << i)).collect();
        g.push(data.len() as u8);
        g.extend(data);
        g.push(0);
    }
    g.push(0x3B);
    g
}

fn file(name: &str, data: &[u8]) -> PathBuf {
    let p = std::env::temp_dir().join(name);
    std::fs::write(&p, data).unwrap();
    p
}

const BACK: [u8; 4] = [crate::BG[0], crate::BG[1], crate::BG[2], 255];
const RED: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

fn three_frames() -> Vec<u8> {
    gif((3, 1), Some(1), &[
        F { at: (0, 0), size: (2, 1), px: &[1, 1], delay: 0, disposal: 1 },
        F { at: (1, 0), size: (2, 1), px: &[0, 2], delay: 3, disposal: 3 },
        F { at: (0, 0), size: (1, 1), px: &[2], delay: 50, disposal: 2 },
    ])
}

#[test]
fn a_gif_is_put_together_and_loops_as_often_as_it_says() {
    decode::com_init();
    let p = file("photoview-anim.gif", &three_frames());
    let l = decode::load(&p, 0, crate::BG).unwrap();
    assert_eq!((l.img.w, l.img.h, l.pages, l.img.alpha), (3, 1, 1, true), "the size of the picture, not of its first frame");
    assert_eq!(l.img.bgra, [RED, RED, BACK].concat());
    assert_eq!(decode::transparent(&p, 0, Some(2)).unwrap().bgra, [GREEN, RED, [0; 4]].concat());
    let (mut film, delay) = l.film.unwrap();
    assert_eq!((film.frames(), delay), (3, 100));
    let ask = || Ask { restart: false, turns: 0, scale: None };
    let s = film.shot(&ask()).unwrap();
    assert_eq!((s.img.bgra, s.at, s.delay), ([RED, RED, GREEN].concat(), 1, 30));
    let s = film.shot(&ask()).unwrap();
    assert_eq!((s.img.bgra, s.at, s.delay), ([GREEN, RED, BACK].concat(), 2, 500));
    // once more from the start, then it is over
    let s = film.shot(&Ask { restart: false, turns: 1, scale: Some(ScaleKey::full(0, 1, 3, 1, 1)) }).unwrap();
    assert_eq!((s.img.w, s.img.h, s.at, s.small.map(|(_, px)| px.len())), (1, 3, 0, Some(4)));
    assert!(film.shot(&ask()).is_some() && film.shot(&ask()).is_some());
    assert!(film.shot(&ask()).is_none());
    assert_eq!(film.shot(&Ask { restart: true, ..ask() }).unwrap().at, 0);
    // the file is not locked while it plays
    std::fs::remove_file(&p).unwrap();
}

#[test]
fn a_cut_off_gif_plays_what_is_there_and_a_still_one_has_no_film() {
    decode::com_init();
    let mut data = three_frames();
    data.truncate(data.len() - 12);
    let p = file("photoview-cut.gif", &data);
    // Wine refuses the whole file, Windows gives the frames before the cut
    if let Some((mut film, _)) = decode::load(&p, 0, crate::BG).ok().and_then(|l| l.film) {
        for _ in 0..10 {
            film.shot(&Ask { restart: false, turns: 0, scale: None }); // no endless loop
        }
    }
    let still = file("photoview-still.gif", &gif((2, 1), None, &[F { at: (1, 0), size: (1, 1), px: &[1], delay: 0, disposal: 0 }]));
    let l = decode::load(&still, 0, crate::BG).unwrap();
    assert_eq!((l.img.bgra, l.film.is_none()), ([BACK, RED].concat(), true));
    let _ = (std::fs::remove_file(p), std::fs::remove_file(still));
}

/// Little-endian TIFF with a 1x1 grey picture on each page.
fn tiff(pages: &[u8]) -> Vec<u8> {
    let mut t = b"II*\0\x08\0\0\0".to_vec();
    for (i, grey) in pages.iter().enumerate() {
        let start = t.len() as u32;
        let tags: [(u16, u16, u32); 9] = [(256, 3, 1), (257, 3, 1), (258, 3, 8), (259, 3, 1), (262, 3, 1), (273, 4, start + 2 + 9 * 12 + 4), (277, 3, 1), (278, 3, 1), (279, 4, 1)];
        t.extend((tags.len() as u16).to_le_bytes());
        for (tag, kind, value) in tags {
            t.extend(tag.to_le_bytes());
            t.extend(kind.to_le_bytes());
            t.extend(1u32.to_le_bytes());
            t.extend(value.to_le_bytes());
        }
        let next = if i + 1 < pages.len() { start + 2 + 9 * 12 + 4 + 4 } else { 0 };
        t.extend(next.to_le_bytes());
        t.extend([*grey, 0, 0, 0]);
    }
    t
}

/// The viewer's window, message-only, with `files` open; `until` looks at it after every message.
fn view(files: Vec<PathBuf>, mut until: impl FnMut(HWND) -> bool) -> bool {
    decode::com_init();
    unsafe {
        let class = wide("PhotoviewTest");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc::proc), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(0, class.as_ptr(), null(), WS_OVERLAPPEDWINDOW, 0, 0, 400, 300, HWND_MESSAGE, null_mut(), null_mut(), null());
        assert!(!hwnd.is_null());
        APP.with_borrow_mut(|a| (a.files, a.idx) = (files, 0));
        loading::load(hwnd);
        let (start, mut done) = (Instant::now(), false);
        while !done && start.elapsed() < Duration::from_secs(10) {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
                done |= until(hwnd);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        APP.with_borrow_mut(|a| (a.player, a.files) = (None, Vec::new()));
        DestroyWindow(hwnd);
        done
    }
}

#[test]
fn the_window_plays_pauses_and_pages() {
    // one test: both parts use the program's counters of running decoders
    let p = file("photoview-play.gif", &three_frames());
    let mut seen = Vec::new();
    let mut paused = false;
    assert!(view(vec![p.clone()], |hwnd| {
        let Some(at) = APP.with_borrow(|a| a.player.as_ref().map(|p| p.at)) else { return false };
        if seen.last() != Some(&at) {
            seen.push(at);
        }
        if at == 1 && !paused {
            paused = true;
            wndproc::run(hwnd, crate::keys::KeyAction::Play);
            assert!(!APP.with_borrow(|a| a.player.as_ref().unwrap().playing()));
            wndproc::run(hwnd, crate::keys::KeyAction::Rotate(true));
            wndproc::run(hwnd, crate::keys::KeyAction::Play);
        }
        APP.with_borrow(|a| a.player.as_ref().unwrap().ended)
    }), "it ends after its two rounds; seen {seen:?}");
    assert_eq!(seen, [0, 1, 2, 0, 1, 2]);
    assert_eq!(APP.with_borrow(|a| (a.turns, a.img.as_ref().unwrap().w)), (1, 1), "frames after the turn are turned too");
    let _ = std::fs::remove_file(p);

    let p = file("photoview-pages.tif", &tiff(&[10, 20, 30]));
    let mut seen = Vec::new();
    assert!(view(vec![p.clone()], |hwnd| {
        let Some((page, pages, grey)) = APP.with_borrow(|a| (!a.loading()).then(|| (a.page, a.pages, a.img.as_ref().map(|i| i.bgra[0])))) else { return false };
        assert_eq!(pages, 3);
        if seen.last() != Some(&(page, grey)) {
            seen.push((page, grey));
            wndproc::run(hwnd, crate::keys::KeyAction::Page(true));
        }
        seen.len() == 3
    }), "{seen:?}");
    assert_eq!(seen, [(0, Some(10)), (1, Some(20)), (2, Some(30))]);
    let _ = std::fs::remove_file(p);
}

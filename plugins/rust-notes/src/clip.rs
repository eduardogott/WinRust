//! Cut, copy and paste. Copied text goes out as Markdown and, for mail and Word, as it looks.
use crate::{pictures, state::*};
use notes_core::html;
use std::path::PathBuf;
use windows_sys::Win32::System::{DataExchange::*, Memory::*, Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT}};
use windows_sys::Win32::UI::Shell::DragQueryFileW;
use winrust_gui::gui::*;

/// Open while it lives. Another program may have it for a moment.
struct Clipboard;

impl Clipboard {
    fn open() -> Option<Clipboard> {
        (0..10).find_map(|i| {
            if i > 0 { std::thread::sleep(std::time::Duration::from_millis(20)) }
            (unsafe { OpenClipboard(main_h()) } != 0).then_some(Clipboard)
        })
    }

    fn get(&self, format: u32) -> Option<Vec<u8>> {
        unsafe {
            if IsClipboardFormatAvailable(format) == 0 { return None }
            let g = GetClipboardData(format);
            if g.is_null() { return None }
            let (p, n) = (GlobalLock(g) as *const u8, GlobalSize(g));
            if p.is_null() { return None }
            let v = std::slice::from_raw_parts(p, n).to_vec();
            GlobalUnlock(g);
            Some(v)
        }
    }

    fn put(&self, format: u32, b: &[u8]) {
        unsafe {
            let g = GlobalAlloc(GMEM_MOVEABLE, b.len());
            if g.is_null() { return }
            let p = GlobalLock(g) as *mut u8;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
                GlobalUnlock(g);
                if !SetClipboardData(format, g).is_null() { return } // Windows owns it now
            }
            GlobalFree(g);
        }
    }

    fn files(&self) -> Vec<PathBuf> {
        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP as u32) == 0 { return Vec::new() }
            let g = GetClipboardData(CF_HDROP as u32);
            if g.is_null() { return Vec::new() }
            let mut b = vec![0u16; 32768];
            (0..DragQueryFileW(g, u32::MAX, std::ptr::null_mut(), 0)).filter_map(|i| (DragQueryFileW(g, i, b.as_mut_ptr(), 32768) > 0).then(|| from_w(&b).into())).collect()
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

fn named(s: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(w(s).as_ptr()) }
}

pub fn copy() -> bool {
    let Some((s, source)) = with(|a| (a.doc.selected().to_string(), a.doc.source)).filter(|s| !s.0.is_empty()) else { return false };
    let Some(c) = Clipboard::open() else { return false };
    unsafe { EmptyClipboard() };
    let wide: Vec<u8> = s.replace('\n', "\r\n").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    c.put(CF_UNICODETEXT as u32, &wide);
    if !source { c.put(named("HTML Format"), &html::clipboard(&s)) }
    true
}

pub fn cut() {
    if copy() { edit(|d| d.insert("")) }
}

pub fn paste() {
    let Some(c) = Clipboard::open() else { return };
    let text = c.get(CF_UNICODETEXT as u32).map(|b| from_w(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()));
    let (files, png) = (c.files(), c.get(named("PNG")));
    let dib = if text.is_none() && png.is_none() { c.get(CF_DIB as u32) } else { None };
    drop(c);
    // a cell copied in Excel has a picture of itself, too: the text is what was meant
    match text.filter(|t| !t.is_empty()) {
        Some(t) => put(&t),
        None if !files.is_empty() => files.iter().filter(|f| pictures::is_picture(f)).for_each(|f| pictures::from(f)),
        None if png.is_some() || dib.is_some() => pictures::from_clipboard(png, dib),
        None => {}
    }
}

fn is_address(s: &str) -> bool {
    ["https://", "http://", "mailto:"].iter().any(|p| s.len() > p.len() && s.starts_with(p)) && !s.contains(char::is_whitespace)
}

fn put(t: &str) {
    let selected = with(|a| (!a.doc.selected().is_empty() && !a.doc.selected().contains('\n') && !a.doc.source, a.doc.in_table().is_some())).unwrap_or_default();
    let line = t.trim();
    if selected.0 && is_address(line) && !with(|a| is_address(a.doc.selected())).unwrap_or(false) { return edit(|d| d.set_link(line)) }
    // a cell is one line, and `|` would end it
    if selected.1 { return edit(|d| d.insert(&line.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|"))) }
    edit(|d| d.insert(t));
}

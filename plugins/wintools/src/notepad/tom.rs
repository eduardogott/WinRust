//! The few calls of the Text Object Model (tom.h) that Notepad needs. The colours are "temporary" formatting: only how the
//! text is shown. It is not in the undo list, does not make the text modified and cannot be copied or saved.
use crate::gui::*;
use std::{ffi::c_void, ptr::null_mut};
use windows_sys::core::GUID;

const EM_GETOLEINTERFACE: u32 = 0x400 + 60;
const ITEXTDOCUMENT: GUID = GUID::from_u128(0x8CC497C0_A1DF_11CE_8098_00AA0047BE5D);
const APPLY_TMP: i32 = 4; // tomApplyTmp

// slots of the vtables, counted from IUnknown and IDispatch (7) on
const QUERY: usize = 0;
const RELEASE: usize = 2;
const DOC_FREEZE: usize = 18;
const DOC_UNFREEZE: usize = 19;
const DOC_RANGE: usize = 24;
const RANGE_FONT: usize = 18;
const FONT_RESET: usize = 11;
const FONT_COLOUR: usize = 25;

/// A COM object that is released when it goes.
struct Com(*mut c_void);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void) -> u32>(self.slot(RELEASE))(self.0) };
    }
}
impl Com {
    fn new(p: *mut c_void) -> Option<Self> {
        (!p.is_null()).then_some(Self(p))
    }
    fn slot(&self, i: usize) -> *const c_void {
        unsafe { *(*(self.0 as *const *const *const c_void)).add(i) }
    }
    /// A method that takes one address, or gives one back through it.
    fn with_ptr(&self, slot: usize, p: *mut c_void) -> i32 {
        unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32>(self.slot(slot))(self.0, p) }
    }
    fn with_number(&self, slot: usize, n: i32) -> i32 {
        unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void, i32) -> i32>(self.slot(slot))(self.0, n) }
    }
}

pub(super) struct Text(Com);
impl Text {
    pub(super) fn of(edit: HWND) -> Option<Self> {
        let mut ole = null_mut::<c_void>();
        send(edit, EM_GETOLEINTERFACE, 0, &mut ole as *mut _ as isize);
        let ole = Com::new(ole)?;
        let mut doc = null_mut::<c_void>();
        let query = unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32>(ole.slot(QUERY)) };
        if unsafe { query(ole.0, &ITEXTDOCUMENT, &mut doc) } < 0 {
            return None;
        }
        Com::new(doc).map(Self)
    }

    fn font(&self, from: i32, to: i32) -> Option<Com> {
        let range = unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32>(self.0.slot(DOC_RANGE)) };
        let mut r = null_mut();
        if unsafe { range(self.0.0, from, to, &mut r) } < 0 {
            return None;
        }
        let r = Com::new(r)?;
        let mut f = null_mut::<c_void>();
        if r.with_ptr(RANGE_FONT, &mut f as *mut _ as *mut c_void) < 0 {
            return None;
        }
        Com::new(f)
    }

    /// Shows the characters `from..to` in a colour.
    pub(super) fn paint(&self, from: i32, to: i32, colour: u32) -> bool {
        self.font(from, to).is_some_and(|f| f.with_number(FONT_RESET, APPLY_TMP) >= 0 && f.with_number(FONT_COLOUR, colour as i32) >= 0)
    }

    /// Runs `f` without the control painting in between.
    pub(super) fn frozen(&self, f: impl FnOnce(&Self)) {
        let mut n = 0i32;
        self.0.with_ptr(DOC_FREEZE, &mut n as *mut _ as *mut c_void);
        f(self);
        self.0.with_ptr(DOC_UNFREEZE, &mut n as *mut _ as *mut c_void);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::richedit::*;
    use windows_sys::Win32::{Graphics::Gdi::*, System::LibraryLoader::LoadLibraryW};

    pub(crate) fn editor(style: u32) -> HWND {
        unsafe {
            LoadLibraryW(w("Msftedit.dll").as_ptr());
            CreateWindowExW(0, w("RICHEDIT50W").as_ptr(), w("").as_ptr(), WS_POPUP | WS_VSCROLL | WS_HSCROLL | style | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32, 0, 0, 300, 200, null_mut(), null_mut(), null_mut(), std::ptr::null())
        }
    }

    /// How many pixels of the control have the colour (no smoothing, so that a letter has some).
    fn pixels(e: HWND, colour: u32) -> usize {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, 300, 200);
            let old = SelectObject(dc, bmp);
            send(e, WM_PRINTCLIENT, dc as usize, 0x4 | 0x8);
            let n = (0..200).flat_map(|y| (0..300).map(move |x| (x, y))).filter(|&(x, y)| GetPixel(dc, x, y) == colour).count();
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            n
        }
    }

    fn shown(e: HWND, colour: u32) -> usize {
        unsafe {
            RedrawWindow(e, std::ptr::null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
            let dc = GetDC(e);
            let n = (0..60).flat_map(|y| (0..200).map(move |x| (x, y))).filter(|&(x, y)| GetPixel(dc, x, y) == colour).count();
            ReleaseDC(e, dc);
            n
        }
    }

    #[test]
    fn probe() {
        let font = unsafe { CreateFontW(-40, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, NONANTIALIASED_QUALITY as u32, 0, w("Consolas").as_ptr()) };
        let red = 0x0000FF;
        let e = editor(ES_AUTOHSCROLL as u32);
        send(e, EM_SETTEXTMODE, TM_PLAINTEXT as usize, 0);
        for n in [1000usize, 5000, 40_000, 200_000] {
            set_text(e, &"ab ".repeat(n / 3));
            send(e, 0x400 + 72, 0, 1);
            eprintln!("PROBE one line of {n}: {} lines", send(e, EM_GETLINECOUNT, 0, 0));
        }
        for rich in [false, true] {
            for way in ["none", "all", "tmp", "tmp-noreset", "now-suspended", "charformat-suspended"] {
                let e = editor(0);
                send(e, EM_SETTEXTMODE, if rich { 2 } else { TM_PLAINTEXT as usize }, 0);
                send(e, WM_SETFONT, font as usize, 0);
                unsafe { ShowWindow(e, SW_SHOW) };
                set_text(e, "mmmm nnnn");
                send(e, EM_EMPTYUNDOBUFFER, 0, 0);
                send(e, EM_REPLACESEL, 1, w("x").as_ptr() as isize);
                send(e, EM_SETMODIFY, 0, 0);
                let t = Text::of(e).unwrap();
                let undo = |n: i32| {
                    let f = unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void, i32, *mut i32) -> i32>(t.0.slot(22)) };
                    let mut c = 0;
                    unsafe { f(t.0.0, n, &mut c) }
                };
                let mut f: CHARFORMATW = unsafe { std::mem::zeroed() };
                f.cbSize = size_of::<CHARFORMATW>() as u32;
                f.dwMask = CFM_COLOR;
                f.crTextColor = red;
                let r = match way {
                    "all" => { crate::theme::text_colour(e, red); 0 }
                    "tmp" => t.paint(0, 4, red) as i32,
                    "tmp-noreset" => { let x = t.font(0, 4).unwrap(); let a = x.with_number(FONT_RESET, 3); let b = x.with_number(FONT_COLOUR, red as i32); eprintln!("  {a:x} {b:x}"); x.with_number(FONT_RESET, 2) }
                    "now-suspended" => { let u = undo(-9999995); let r = t.font(0, 4).unwrap().with_number(FONT_COLOUR, red as i32); eprintln!("  {u:x} {r:x} {:x}", undo(-9999994)); r }
                    "charformat-suspended" => {
                        undo(-9999995);
                        send(e, EM_SETSEL, 0, 4);
                        let r = send(e, EM_SETCHARFORMAT, 1, &f as *const _ as isize);
                        undo(-9999994);
                        r as i32
                    }
                    _ => 0,
                };
                let mut got = 0i32;
                t.font(1, 2).unwrap().with_ptr(24, &mut got as *mut _ as *mut c_void);
                eprintln!("PROBE rich {rich} {way}: result {r:x}, colour read {got:x}, seen {}, printed {}, modified {}, can undo {}", shown(e, red), pixels(e, red), send(e, EM_GETMODIFY, 0, 0), send(e, EM_CANUNDO, 0, 0));
                send(e, 0xC7, 0, 0);
                eprintln!("  text after undo: {:?}", text(e));
                drop(t);
                unsafe { DestroyWindow(e) };
            }
        }
    }
}

//! The few calls of the Text Object Model (tom.h) that Notepad needs. A control for plain text takes colours only this way
//! (EM_SETCHARFORMAT for a part is refused). They are kept out of the undo list, and do not make the text modified.
use crate::{gui::*, richedit::EM_SETEVENTMASK};
use std::{ffi::c_void, ptr::null_mut};
use windows_sys::core::GUID;

const EM_GETOLEINTERFACE: u32 = 0x400 + 60;
const ITEXTDOCUMENT: GUID = GUID::from_u128(0x8CC497C0_A1DF_11CE_8098_00AA0047BE5D);
const SUSPEND: i32 = -9_999_995; // tomSuspend
const RESUME: i32 = -9_999_994; // tomResume

// slots of the vtables, counted from IUnknown and IDispatch (7) on
const QUERY: usize = 0;
const RELEASE: usize = 2;
const DOC_FREEZE: usize = 18;
const DOC_UNFREEZE: usize = 19;
const DOC_UNDO: usize = 22;
const DOC_RANGE: usize = 24;
const RANGE_FONT: usize = 18;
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

pub(super) struct Text(Com, HWND);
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
        Com::new(doc).map(|d| Self(d, edit))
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
    pub(super) fn paint(&self, from: u32, to: u32, colour: u32) -> bool {
        self.font(from as i32, to as i32).is_some_and(|f| f.with_number(FONT_COLOUR, colour as i32) >= 0)
    }

    /// Runs `f`, which only colours: nothing is painted in between, told to the window or remembered for Undo.
    pub(super) fn quietly(&self, f: impl FnOnce(&Self)) {
        let mut n = 0i32;
        let events = send(self.1, EM_SETEVENTMASK, 0, 0);
        self.undo(SUSPEND);
        self.0.with_ptr(DOC_FREEZE, &mut n as *mut _ as *mut c_void);
        f(self);
        self.undo(RESUME);
        self.0.with_ptr(DOC_UNFREEZE, &mut n as *mut _ as *mut c_void);
        send(self.1, EM_SETEVENTMASK, 0, events);
    }

    fn undo(&self, what: i32) {
        let undo = unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void, i32, *mut i32) -> i32>(self.0.slot(DOC_UNDO)) };
        unsafe { undo(self.0.0, what, &mut 0) };
    }

    #[cfg(test)]
    pub(super) fn colour_at(&self, at: u32) -> u32 {
        let mut c = 0i32;
        self.font(at as i32, at as i32 + 1).unwrap().with_ptr(FONT_COLOUR - 1, &mut c as *mut _ as *mut c_void);
        c as u32
    }
}

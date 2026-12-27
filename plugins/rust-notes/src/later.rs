//! Work beside the window: it runs in a thread, and what comes of it is handled in the window's thread again.
use crate::state::main_h;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use winrust_gui::gui::*;

pub const WM_LATER: u32 = WM_APP + 2;

type Thing = Box<dyn Any + Send>;
type After = Box<dyn FnOnce(Thing)>;

thread_local! {
    static WAITING: RefCell<HashMap<usize, After>> = RefCell::default();
    static NEXT: Cell<usize> = const { Cell::new(1) };
}

pub fn run<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, after: impl FnOnce(T) + 'static) {
    let id = NEXT.replace(NEXT.get() + 1);
    WAITING.with_borrow_mut(|w| w.insert(id, Box::new(move |t| if let Ok(t) = t.downcast::<T>() { after(*t) })));
    let main = main_h() as isize;
    std::thread::spawn(move || {
        let b = Box::into_raw(Box::new(Box::new(work()) as Thing));
        if unsafe { PostMessageW(main as HWND, WM_LATER, id, b as LPARAM) } == 0 { drop(unsafe { Box::from_raw(b) }) }
    });
}

pub fn done(wp: WPARAM, lp: LPARAM) {
    let t = *unsafe { Box::from_raw(lp as *mut Thing) };
    let after = WAITING.with_borrow_mut(|w| w.remove(&wp));
    if let Some(f) = after { f(t) }
}

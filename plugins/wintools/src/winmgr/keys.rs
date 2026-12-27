//! The global shortcuts, as `shortcuts.txt` has them.
use crate::gui::*;
use std::cell::{Cell, RefCell};
use winrust_common::shortcuts::{self as sc, Action, Shortcut};

pub const ACTIONS: [Action; 4] = [Action::WindowPin, Action::WindowMoreOpaque, Action::WindowSeeThrough, Action::WindowRestoreLayout];

thread_local! {
    static HELD: Cell<[Shortcut; 4]> = const { Cell::new([sc::NONE; 4]) };
    /// Those that could not be had, as last reported.
    static TAKEN: RefCell<Vec<Shortcut>> = const { RefCell::new(Vec::new()) };
}

/// Registers what is set now. The shortcuts that another program holds are returned, once each time that changes: a
/// timer calls this again and again.
pub fn register(h: HWND) -> Vec<Shortcut> {
    let mut held = HELD.get();
    let mut taken = vec![];
    // all that changed are let go first: two of them may have swapped keys
    for (i, a) in ACTIONS.into_iter().enumerate() {
        if held[i] != sc::get(a) && !held[i].is_none() {
            unsafe { UnregisterHotKey(h, i as i32 + 1) };
            held[i] = sc::NONE;
        }
    }
    for (i, a) in ACTIONS.into_iter().enumerate() {
        let want = sc::get(a);
        if held[i] == want {
            continue;
        }
        if unsafe { RegisterHotKey(h, i as i32 + 1, want.mods | MOD_NOREPEAT, want.vk) } != 0 {
            held[i] = want;
        } else {
            taken.push(want);
        }
    }
    HELD.set(held);
    if TAKEN.with_borrow(|t| *t == taken) {
        return vec![];
    }
    TAKEN.set(taken.clone());
    taken
}

pub fn release(h: HWND) {
    TAKEN.take();
    for (i, s) in HELD.replace([sc::NONE; 4]).into_iter().enumerate() {
        if !s.is_none() {
            unsafe { UnregisterHotKey(h, i as i32 + 1) };
        }
    }
}

/// The action of a WM_HOTKEY.
pub fn action(id: usize) -> Option<Action> {
    ACTIONS.get(id.checked_sub(1)?).copied()
}

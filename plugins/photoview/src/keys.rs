//! What the keys of the viewer do.
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeyAction { Close, Next, Prev, First, Last, Delete, ActualSize, Fit, Rotate(bool), Play, Page(bool), Copy, Details, Crop, Resize, Save, Undo, Menu, Location, Compare, Swap, Side }

/// Space stops and goes on in an animation, unless it was given to something else; otherwise it is the next picture.
pub(crate) fn key_action(table: &winrust_common::shortcuts::Table, vk: u32, mods: u32, animated: bool) -> Option<KeyAction> {
    use winrust_common::shortcuts::{ALL, Tool};
    let free = || !ALL.iter().any(|&a| a.tool() == Tool::PhotoView && table[a as usize].matches(mods, vk));
    if animated && vk == VK_SPACE as u32 && mods == 0 && free() {
        return Some(KeyAction::Play);
    }
    photo_key_action(table, vk, mods)
}

/// Maps a key press in PhotoView to its action, keeping navigation alternatives free from other tools' shortcuts.
pub(crate) fn photo_key_action(table: &winrust_common::shortcuts::Table, vk: u32, mods: u32) -> Option<KeyAction> {
    use winrust_common::shortcuts::{ALL, Action, Tool};
    let is = |a: Action| table[a as usize].matches(mods, vk);
    if vk == VK_ESCAPE as u32 && mods == 0 {
        return Some(KeyAction::Close);
    }
    if is(Action::PhotoNext) { return Some(KeyAction::Next); }
    if is(Action::PhotoPrev) { return Some(KeyAction::Prev); }
    if is(Action::PhotoFirst) { return Some(KeyAction::First); }
    if is(Action::PhotoLast) { return Some(KeyAction::Last); }
    if is(Action::PhotoDelete) { return Some(KeyAction::Delete); }
    if is(Action::PhotoActualSize) { return Some(KeyAction::ActualSize); }
    if is(Action::PhotoFit) { return Some(KeyAction::Fit); }
    if is(Action::PhotoRotateCw) { return Some(KeyAction::Rotate(true)); }
    if is(Action::PhotoRotateCcw) { return Some(KeyAction::Rotate(false)); }
    if is(Action::PhotoPlay) { return Some(KeyAction::Play); }
    if is(Action::PhotoDetails) { return Some(KeyAction::Details); }
    if is(Action::PhotoCrop) { return Some(KeyAction::Crop); }
    if is(Action::PhotoResize) { return Some(KeyAction::Resize); }
    if is(Action::PhotoSave) { return Some(KeyAction::Save); }
    if is(Action::PhotoCompare) { return Some(KeyAction::Compare); }
    if is(Action::PhotoNextPage) { return Some(KeyAction::Page(true)); }
    if is(Action::PhotoPrevPage) { return Some(KeyAction::Page(false)); }
    let taken = |m: u32, k: u32| ALL.iter().any(|&a| a.tool() == Tool::PhotoView && table[a as usize].matches(m, k));
    if mods == winrust_common::shortcuts::MOD_CONTROL && (vk == b'C' as u32 || vk == VK_INSERT as u32) && !taken(mods, vk) {
        return Some(KeyAction::Copy);
    }
    if mods == winrust_common::shortcuts::MOD_CONTROL && vk == b'Z' as u32 && !taken(mods, vk) {
        return Some(KeyAction::Undo);
    }
    if mods == winrust_common::shortcuts::MOD_SHIFT && vk == VK_F10 as u32 && !taken(mods, vk) {
        return Some(KeyAction::Menu); // the menu key comes as WM_CONTEXTMENU
    }
    if mods == winrust_common::shortcuts::MOD_ALT && vk == VK_RETURN as u32 && !taken(mods, vk) {
        return Some(KeyAction::Details); // Explorer's key for them
    }
    if mods == 0 {
        return match vk as u16 {
            VK_SPACE | VK_NEXT if !taken(0, vk) => Some(KeyAction::Next),
            VK_BACK | VK_PRIOR if !taken(0, vk) => Some(KeyAction::Prev),
            k if k == b'0' as u16 && !taken(0, vk) => Some(KeyAction::Fit),
            _ => None,
        };
    }
    None
}


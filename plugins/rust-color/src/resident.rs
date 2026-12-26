//! The global hotkey (`color.pick` in the shared shortcut list) and the switch that keeps the program running for it:
//! the value WinRustColor under HKCU Run. The installer deletes that value when it removes the program.
use std::cell::Cell;
use winrust_common::{reg, shortcuts::{self as sc, Action, Shortcut}, startup::{self, Scope}};
use winrust_gui::gui::*;

const NAME: &str = "WinRustColor";
/// How Run starts it: no window, only the hotkey.
pub const BACKGROUND: &str = "--background";
const HOTKEY: i32 = 1;

fn run_key() -> String {
    format!(r"HKCU\{}", startup::RUN_KEY)
}

fn command(exe: &str) -> String {
    format!("\"{exe}\" {BACKGROUND}")
}

/// Whether Windows starts it at sign-in; switched off in Task Manager counts as off.
pub fn on() -> bool {
    reg::get_text(&run_key(), NAME).is_some() && startup::is_approved(Scope::HkcuRun, NAME)
}

pub fn set(on: bool) -> bool {
    if !on {
        return reg::delete_value(&run_key(), NAME);
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let written = reg::set_text(&run_key(), NAME, &command(&exe.to_string_lossy()));
    written && (startup::is_approved(Scope::HkcuRun, NAME) || startup::set_approved(Scope::HkcuRun, NAME, true).is_ok())
}

pub fn shortcut() -> Shortcut {
    sc::get(Action::ColorPick)
}

thread_local!(static HELD: Cell<Shortcut> = const { Cell::new(sc::NONE) });

/// Registers the shortcut as it is set now. false: another program has it.
pub fn register(h: HWND) -> bool {
    let want = shortcut();
    if want == HELD.get() {
        return true;
    }
    release(h);
    if want.is_none() {
        return true;
    }
    let ok = unsafe { RegisterHotKey(h, HOTKEY, want.mods | MOD_NOREPEAT, want.vk) } != 0;
    if ok {
        HELD.set(want);
    }
    ok
}

pub fn release(h: HWND) {
    if !HELD.replace(sc::NONE).is_none() {
        unsafe { UnregisterHotKey(h, HOTKEY) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_survives_spaces_in_the_path() {
        assert_eq!(command(r"C:\Program Files\rust-color\rust-color.exe"), r#""C:\Program Files\rust-color\rust-color.exe" --background"#);
    }
}

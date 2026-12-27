//! rust-explorer in place of Explorer's folder windows: what still belongs to Explorer, and what goes back to it after a crash.
use super::*;
use winrust_common::{crash, fallback, launch};

const TOOL: &str = "rust-explorer";
/// `--explorer <folder>`: this process only opens the folder in Explorer. The one that crashed starts it.
const BACK: &str = "--explorer";

/// Call first in `main`; true = this start is done.
pub(super) fn begin() -> bool {
    let args: Vec<String> = launch::args().skip(1).collect();
    if args.first().is_some_and(|a| a == BACK) {
        explore(args.get(1).map_or("C:\\", |s| s));
        return true;
    }
    // the desktop is looked after by rs-shell; the settings and the Recycle Bin are not Explorer's folder windows
    let folder = !args.is_empty() && args.first().is_some_and(|a| !a.starts_with("--"));
    if folder && fallback::paused(TOOL) {
        hand_back();
        return true;
    }
    crash::log_panics(TOOL);
    if folder {
        let log = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log(info);
            give_up();
        }));
        fallback::on_fault(give_up);
    }
    false
}

fn give_up() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        fallback::crashed(TOOL);
        hand_back();
    });
}

fn hand_back() {
    let (dir, _) = start_target();
    if let Ok(exe) = env::current_exe() {
        let _ = std::process::Command::new(exe).arg(BACK).arg(dir).spawn();
    }
}

/// Only the "open" verb of folders is ours: control.exe and explorer.exe <address> both come back here through it
/// (an endless control.exe <-> rust-explorer loop, flickering cursor). The "explore" verb still has Explorer's own
/// handler, so it shows the folder, the panel or the Recycle Bin in a real Explorer window. The hop mark stops any loop that remains.
pub(super) fn explore(addr: &str) {
    if env::var_os("RX_NS_HOP").is_some() { return; }
    unsafe { env::set_var("RX_NS_HOP", "1") }; // inherited by whatever the shell starts from here
    let (f, v) = (w(addr), w("explore"));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = 0x0000_0100 | 0x0000_0400; // SEE_MASK_NOASYNC (we exit right after) | SEE_MASK_FLAG_NO_UI
    sei.lpVerb = v.as_ptr();
    sei.lpFile = f.as_ptr();
    sei.nShow = SW_SHOWNORMAL;
    unsafe { ShellExecuteExW(&mut sei) };
}

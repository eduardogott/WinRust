//! One keeper per user session: a second start hands its command to the first.
use super::plan::Command;
use crate::gui::*;
use windows_sys::Win32::System::{DataExchange::COPYDATASTRUCT, Threading::CreateMutexW};

pub const CLASS: &str = "wintools-awake";
const MAGIC: usize = 0x5752_4157;

pub(super) fn encode(c: Command) -> (usize, u32) {
    match c {
        Command::Show => (0, 0),
        Command::Off => (1, 0),
        Command::Start(m) => (2, m),
    }
}

/// What a WM_COPYDATA asks, when it is ours and makes sense.
pub(super) fn decode(data: usize, bytes: &[u8]) -> Option<Command> {
    if data != MAGIC {
        return None;
    }
    let [kind, a, b, c, d] = bytes else { return None };
    let m = u32::from_le_bytes([*a, *b, *c, *d]);
    match kind {
        0 => Some(Command::Show),
        1 => Some(Command::Off),
        2 => (1..=super::plan::MOST_MINUTES).contains(&m).then_some(Command::Start(m)),
        _ => None,
    }
}

pub fn received(lp: LPARAM) -> Option<Command> {
    if lp == 0 {
        return None;
    }
    let c = unsafe { &*(lp as *const COPYDATASTRUCT) };
    if c.lpData.is_null() || c.cbData != 5 {
        return None;
    }
    decode(c.dwData, unsafe { std::slice::from_raw_parts(c.lpData as *const u8, 5) })
}

/// true: this is the first keeper and it goes on. false: another one has the command now.
pub fn claim(command: Command) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    // the handle stays open as long as the process does
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, w("Local\\WinRustAwake").as_ptr()) };
    if mutex.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return true;
    }
    for _ in 0..40 {
        let other = unsafe { FindWindowW(w(CLASS).as_ptr(), std::ptr::null()) };
        if !other.is_null() {
            hand(other, command);
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    true // it has no window: it is on its way out
}

fn hand(other: HWND, command: Command) {
    let (kind, m) = encode(command);
    let mut bytes = [kind as u8, 0, 0, 0, 0];
    bytes[1..].copy_from_slice(&m.to_le_bytes());
    let c = COPYDATASTRUCT { dwData: MAGIC, cbData: 5, lpData: bytes.as_mut_ptr().cast() };
    let (mut pid, mut r) = (0, 0usize);
    unsafe {
        GetWindowThreadProcessId(other, &mut pid);
        AllowSetForegroundWindow(pid);
        SendMessageTimeoutW(other, WM_COPYDATA, 0, &c as *const _ as isize, SMTO_ABORTIFHUNG, 3000, &mut r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_known_message_is_a_command() {
        assert_eq!(decode(MAGIC, &[2, 60, 0, 0, 0]), Some(Command::Start(60)));
        assert_eq!(decode(MAGIC, &[1, 0, 0, 0, 0]), Some(Command::Off));
        for (d, b) in [(0, &[1u8, 0, 0, 0, 0][..]), (MAGIC, &[2, 0, 0, 0, 0]), (MAGIC, &[2, 255, 255, 255, 255]), (MAGIC, &[9, 0, 0, 0, 0]), (MAGIC, &[1])] {
            assert_eq!(decode(d, b), None);
        }
    }
}

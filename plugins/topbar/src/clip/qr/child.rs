//! The decoder in its own process. `rqrr` has assertions and indexing a hostile picture might trip, and this program
//! aborts on a panic: so `topbar --qr-scan` (rust-snip.exe likewise) takes a grey picture on its input, answers with the
//! codes and ends. Nothing is written to disk. If it dies or hangs, there are simply no codes.
use super::{scan, wire::{self, Found}};
use std::{io::{Read, Write}, process::{Command, Stdio}, sync::mpsc, time::Duration};

const FLAG: &str = "--qr-scan";
const PATIENCE: Duration = Duration::from_secs(8);

/// The first argument only: a file name later on the line must not turn the bar into a decoder.
pub(crate) fn asked() -> bool {
    winrust_common::launch::args().nth(1).is_some_and(|a| a == FLAG)
}

pub(crate) fn run() {
    // a crash here is expected to be silent: no error report box
    unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(1 | 2); }
    // and nobody waits forever: the parent may be gone
    let _ = std::thread::Builder::new().spawn(|| {
        std::thread::sleep(PATIENCE * 2);
        std::process::exit(2);
    });
    let mut input = std::io::stdin().lock();
    let mut head = [0; 12];
    if input.read_exact(&mut head).is_err() { return; }
    let Some((w, h)) = wire::size(&head) else { return };
    let mut gray = Vec::new();
    if gray.try_reserve_exact(w * h).is_err() { return; }
    if input.take((w * h) as u64).read_to_end(&mut gray).is_err() || gray.len() != w * h { return; }
    let _ = std::io::stdout().write_all(&wire::reply(&scan::scan(w, h, &gray)));
}

/// The codes of `gray` (`w` × `h` bytes). Waits for the child process: for a worker thread.
pub(crate) fn ask(w: usize, h: usize, gray: &[u8]) -> Vec<Found> {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return Vec::new() };
    let Ok(mut child) = Command::new(exe).arg(FLAG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .creation_flags(0x0800_0000 | 0x0000_4000) // no window, below normal priority
        .spawn() else { return Vec::new() };
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return Vec::new() };
    let (send, receive) = mpsc::channel();
    let mut data = wire::header(w, h).to_vec();
    data.extend_from_slice(gray);
    // on a thread of its own, so that a child that neither reads nor ends can be killed
    let started = crate::shared::spawn(move || {
        let _ = to.write_all(&data);
        drop(to);
        let mut reply = Vec::new();
        let _ = from.take(wire::MAX_REPLY as u64).read_to_end(&mut reply);
        let _ = send.send(reply);
    });
    let reply = if started { receive.recv_timeout(PATIENCE).ok() } else { None };
    let _ = child.kill(); // nothing to do for one that has ended
    let _ = child.wait();
    reply.map_or_else(Vec::new, |r| wire::parse(&r, w, h))
}

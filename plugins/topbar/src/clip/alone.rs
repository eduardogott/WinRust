//! The clipper without a bar: `topbar --clip [video]`, and the copy of this program called `rust-snip.exe` that lies next to
//! Smooth. The program stays until everything it began is over: a recording, a text being read, the last pinned picture.
//! There is no bar to say how it went, so whoever started it reads that from the standard output, a line each:
//! `recording<TAB>file` and `say<TAB>text`. A picture speaks for itself: it is on the clipboard.
use super::*;
use std::{io::Write, path::Path, thread, time::Duration};
use windows_sys::Win32::UI::WindowsAndMessaging::SetProcessDPIAware;

/// Called by its own name it must never become a second taskbar, whatever the arguments say.
const NAME: &str = "rust-snip";

fn named(exe: &Path) -> bool {
    exe.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(NAME))
}

pub(crate) fn asked() -> bool {
    std::env::current_exe().is_ok_and(|e| named(&e)) || winrust_common::launch::args().any(|a| a == "--clip")
}

pub(crate) unsafe fn run() {
    SetProcessDPIAware();
    winrust_common::style::load_private_fonts();
    let (mut tok, mut inp): (usize, windows_sys::Win32::Graphics::GdiPlus::GdiplusStartupInput) = (0, zeroed());
    inp.GdiplusVersion = 1;
    windows_sys::Win32::Graphics::GdiPlus::GdiplusStartup(&mut tok, &inp, null_mut());
    capture::run(winrust_common::launch::args().any(|a| a == "video"));
    loop {
        // asked before the last look: what a worker leaves behind is there once it has ended
        let over = !crate::shared::working() && !crate::rec::running();
        news().iter().for_each(|l| tell(l));
        if over {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn news() -> Vec<String> {
    let mut v = vec![];
    match crate::rec::DONE.lock().ok().and_then(|mut d| d.take()) {
        Some(Ok((file, why))) => {
            v.push(line("recording", &file));
            v.extend(why.map(|w| line("say", &w))); // it broke off: the file holds what was recorded until then
        }
        Some(Err(e)) => v.push(line("say", &e)),
        None => {}
    }
    v.extend(text::message().map(|m| line("say", &m)));
    v
}

fn line(what: &str, text: &str) -> String {
    format!("{what}\t{}", text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))
}

/// Nobody may be listening, and `println!` would end the program then.
fn tell(l: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{l}").and_then(|_| out.flush());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_own_name_is_enough() {
        assert!(named(Path::new("rust-snip.exe")) && named(Path::new("Rust-Snip.EXE")));
        assert!(!named(Path::new("topbar.exe")) && !named(Path::new("rust-snip-old.exe")));
    }

    #[test]
    fn a_message_is_one_line() {
        assert_eq!(line("say", "Could not read:\r\n  no language\n"), "say\tCould not read: no language");
        assert_eq!(line("recording", r"C:\a b\c.mp4"), "recording\tC:\\a b\\c.mp4");
    }
}

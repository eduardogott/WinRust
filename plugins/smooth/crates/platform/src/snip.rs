//! The capture tool of WinRust (`topbar --clip`), which lies next to this program as `rust-snip.exe`: region, window or
//! whole screen, drawing, text recognition, long pages, pinned pictures and video. Pictures come back over the clipboard.
//! What does not, it says line by line: see `clip/alone.rs` over there.
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use windows::core::w;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// A video is ready.
    Recording(String),
    /// Something the user should read.
    Word(String),
}

pub fn tool() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|e| e.with_file_name("rust-snip.exe")).filter(|p| p.is_file())
}
/// Choose something on the screen, for a picture or a `video`. Comes back when all of that is over, which may take as
/// long as a picture stays pinned. False if the tool is not there.
pub fn run(video: bool, said: impl Fn(Said)) -> bool {
    let Some(tool) = tool() else { return false };
    // It is already open: a second one would lie over it.
    if unsafe { FindWindowW(w!("WinRustClip"), None) }.is_ok_and(|h| !h.is_invalid()) {
        return true;
    }
    let mut c = Command::new(tool);
    c.arg("--clip").args(video.then_some("video")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let Ok(mut p) = c.spawn() else { return false };
    if let Some(out) = p.stdout.take() {
        BufReader::new(out).lines().map_while(|l| l.ok()).filter_map(|l| parse(&l)).for_each(said);
    }
    let _ = p.wait();
    true
}
fn parse(line: &str) -> Option<Said> {
    let (what, rest) = line.trim_end().split_once('\t')?;
    match what {
        "recording" => Some(Said::Recording(rest.into())),
        "say" => Some(Said::Word(rest.into())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands_the_tool() {
        assert_eq!(parse("recording\tC:\\Videos\\a b.mp4\r"), Some(Said::Recording(r"C:\Videos\a b.mp4".into())));
        assert_eq!(parse("say\tText copied"), Some(Said::Word("Text copied".into())));
        assert_eq!([parse(""), parse("something\telse"), parse("say")], [None, None, None]);
    }
}

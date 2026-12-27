//! FFmpeg on this PC: where it is, what it can do, running it.
use convert_core::{caps::{self, Caps}, probe::{self, Info}};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL: u32 = 0x4000;

#[derive(Clone, Debug, PartialEq)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Tools {
    /// Both programs must lie side by side.
    pub fn at(ffmpeg: &Path) -> Option<Tools> {
        let probe = ffmpeg.with_file_name("ffprobe.exe");
        (ffmpeg.is_absolute() && ffmpeg.is_file() && probe.is_file()).then(|| Tools { ffmpeg: ffmpeg.into(), ffprobe: probe })
    }

    /// The one the user chose, else one on the PATH, else where the package managers put it.
    pub fn find(chosen: &str) -> Option<Tools> {
        if let Some(t) = Tools::at(Path::new(chosen)) {
            return Some(t);
        }
        let env = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
        dirs.push(env("LOCALAPPDATA").join(r"Microsoft\WinGet\Links"));
        dirs.push(env("ProgramFiles").join(r"WinGet\Links"));
        dirs.push(env("ProgramData").join(r"chocolatey\bin"));
        dirs.push(env("USERPROFILE").join(r"scoop\shims"));
        dirs.push(env("ProgramFiles").join(r"ffmpeg\bin"));
        dirs.push(PathBuf::from(r"C:\ffmpeg\bin"));
        for base in [env("LOCALAPPDATA").join(r"Microsoft\WinGet\Packages"), env("ProgramFiles").join(r"WinGet\Packages")] {
            for p in sub(&base).into_iter().filter(|p| p.to_string_lossy().contains("FFmpeg")) {
                dirs.extend(sub(&p).into_iter().map(|d| d.join("bin")));
            }
        }
        dirs.iter().find_map(|d| Tools::at(&d.join("ffmpeg.exe")))
    }

    pub fn probe(&self, file: &Path) -> Result<Info, String> {
        let mut c = quiet(&self.ffprobe);
        c.args(probe::ARGS).args(convert_core::args::LOCAL).arg("-i").arg(file);
        let (ok, out, err) = output(c)?;
        if ok { Ok(probe::parse(&out)) } else { Err(last_line(&err)) }
    }

    /// What it can write. None: it does not run.
    pub fn caps(&self) -> Option<Caps> {
        let mut c = quiet(&self.ffmpeg);
        c.args(["-hide_banner", "-encoders"]);
        output(c).ok().filter(|o| o.0).map(|o| Caps::parse(&o.1)).filter(|c| c.has("aac") && !c.has("no such encoder"))
    }

    /// Tries the encoders of graphics cards that this FFmpeg lists; those that fail are taken out.
    pub fn try_hardware(&self, caps: &mut Caps) {
        for e in caps.hardware() {
            let mut c = quiet(&self.ffmpeg);
            c.args(caps::test(&e));
            if !output(c).is_ok_and(|o| o.0) {
                caps.remove(&e);
            }
        }
    }

    pub fn run(&self, args: &[String], low: bool) -> Command {
        let mut c = quiet(&self.ffmpeg);
        c.args(args).creation_flags(NO_WINDOW | if low { BELOW_NORMAL } else { 0 });
        c
    }
}

fn sub(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|d| d.filter_map(|f| Some(f.ok()?.path())).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

fn quiet(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    // FFREPORT would make it write a log beside the files
    c.creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).env_remove("FFREPORT");
    c
}

fn output(mut c: Command) -> Result<(bool, String, String), String> {
    let o = c.output().map_err(|e| e.to_string())?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Ok((o.status.success(), text(&o.stdout), text(&o.stderr)))
}

/// The line that says why: the last one that is not only about where.
pub fn last_line(err: &str) -> String {
    let lines: Vec<&str> = err.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let general = ["Conversion failed!", "Error splitting the argument list", "Error parsing", "Error while filtering", "Nothing was written", "Terminating thread", "Task finished", "Error opening output files", "Error opening input files"];
    let best = lines.iter().rev().find(|l| !general.iter().any(|g| l.contains(g))).or(lines.last()).copied().unwrap_or("");
    // "[libx264 @ 000001f2] too many threads": the address says nothing
    let best = match (best.starts_with('['), best.find("] ")) {
        (true, Some(at)) => &best[at + 2..],
        _ => best,
    };
    best.chars().filter(|c| !c.is_control()).take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_reason() {
        let e = "[aac @ 00aa] Unsupported channel layout\r\n[out#0 @ 1] Nothing was written into output file\r\nConversion failed!\r\n";
        assert_eq!(last_line(e), "Unsupported channel layout");
        assert_eq!((last_line("Conversion failed!"), last_line("")), ("Conversion failed!".into(), String::new()));
    }

    #[test]
    fn a_name_alone_is_not_trusted() {
        assert_eq!(Tools::at(Path::new("ffmpeg.exe")), None);
    }
}

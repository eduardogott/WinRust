//! Where a result goes. Nothing that exists is ever overwritten.
use std::path::{Path, PathBuf};

/// `folder\stem.ext`, or `stem (2).ext`... for the first name that `taken` does not know.
pub fn free(folder: &Path, stem: &str, ext: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let dot = if ext.is_empty() { "" } else { "." };
    let name = |n: u32| folder.join(if n < 2 { format!("{stem}{dot}{ext}") } else { format!("{stem} ({n}){dot}{ext}") });
    (1..).map(name).find(|p| !taken(p)).expect("a free name")
}

/// The name a result has while it is written: FFmpeg goes by the ending, so that stays.
pub fn unfinished(out: &Path) -> PathBuf {
    let ext = out.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    out.with_file_name(format!("{}.unfinished{ext}", out.file_stem().unwrap_or_default().to_string_lossy()))
}

/// The command as somebody would type it.
pub fn command_line(exe: &str, args: &[String]) -> String {
    let quote = |a: &str| if a.is_empty() || a.contains([' ', '"', '&', '|', '<', '>', '^', '(', ')', ';', '\'']) { format!("\"{}\"", a.replace('"', "\\\"")) } else { a.to_string() };
    std::iter::once(quote(exe)).chain(args.iter().map(|a| quote(a))).collect::<Vec<_>>().join(" ")
}

/// Extra arguments as typed: split at spaces, "..." keeps them.
pub fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut some) = (vec![], String::new(), false, false);
    for c in s.chars() {
        match c {
            '"' => (quoted, some) = (!quoted, true),
            ' ' if !quoted => {
                if some {
                    out.push(std::mem::take(&mut cur));
                }
                some = false;
            }
            c => {
                cur.push(c);
                some = true;
            }
        }
    }
    if some {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_free_name() {
        let taken = |p: &Path| matches!(p.file_name().unwrap().to_str().unwrap(), "a.mp4" | "a (2).mp4");
        assert_eq!(free(Path::new("x"), "a", "mp4", taken), Path::new("x").join("a (3).mp4"));
        assert_eq!(free(Path::new("x"), "b.c", "", taken), Path::new("x").join("b.c"));
        assert_eq!(unfinished(Path::new("x/a.b.mp4")), Path::new("x/a.b.unfinished.mp4"));
    }

    #[test]
    fn quotes_and_splits() {
        assert_eq!(command_line("ffmpeg", &["-i".into(), "a b.mp4".into(), "".into()]), r#"ffmpeg -i "a b.mp4" """#);
        assert_eq!(split_args(r#" -a  "b c" d"e f" "" "#), ["-a", "b c", "de f", ""]);
        assert!(split_args("  ").is_empty());
    }
}

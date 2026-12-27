//! What is remembered: the folder, FFmpeg's place, the last options, and the user's own ready choices.
use convert_core::opts::Opts;
use std::path::PathBuf;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Kept {
    /// Empty: beside each file.
    pub folder: String,
    pub ffmpeg: String,
    pub opts: Opts,
}

fn file(name: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None; // tests neither depend on the settings of the person at the computer nor change them
    }
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("WinRust").join(name))
}

fn read(name: &str) -> String {
    use std::io::Read;
    let mut b = vec![];
    if let Some(f) = file(name).and_then(|p| std::fs::File::open(p).ok()) {
        let _ = f.take(1 << 20).read_to_end(&mut b);
    }
    String::from_utf8_lossy(&b).into_owned()
}

fn write(name: &str, text: &str) {
    let Some(p) = file(name) else { return };
    let new = p.with_extension("new");
    let _ = p.parent().map(std::fs::create_dir_all);
    if std::fs::write(&new, text).is_ok() {
        let _ = std::fs::rename(&new, &p);
    }
}

const SETTINGS: &str = "convert.txt";
const PRESETS: &str = "convert-presets.txt";

pub fn parse(text: &str) -> Kept {
    let get = |k: &str| text.lines().filter_map(|l| l.split_once('=')).find(|l| l.0 == k).map_or(String::new(), |l| l.1.trim().to_string());
    let mut opts = Opts::read(text);
    // the last file's own things are not wanted for the next
    for k in convert_core::presets::OWN {
        opts.set(k, convert_core::opts::field(k).map_or("", |f| f.default()));
    }
    Kept { folder: get("@folder"), ffmpeg: get("@ffmpeg"), opts }
}

pub fn text(k: &Kept) -> String {
    format!("@folder={}\n@ffmpeg={}\n{}", k.folder, k.ffmpeg, k.opts.write())
}

pub fn load() -> Kept {
    parse(&read(SETTINGS))
}

pub fn save(k: &Kept) {
    write(SETTINGS, &text(k));
}

/// "[name]" and then its options.
pub fn parse_presets(text: &str) -> Vec<(String, Opts)> {
    let mut v: Vec<(String, Opts)> = vec![];
    for l in text.lines().map(str::trim) {
        if let Some(name) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')).filter(|n| !n.is_empty()) {
            v.push((name.to_string(), Opts::default()));
        } else if let (Some((k, val)), Some(last)) = (l.split_once('='), v.last_mut()) {
            last.1.set(k, val);
        }
    }
    v
}

pub fn presets_text(v: &[(String, Opts)]) -> String {
    v.iter().map(|(n, o)| format!("[{n}]\n{}", o.write())).collect()
}

pub fn presets() -> Vec<(String, Opts)> {
    parse_presets(&read(PRESETS))
}

pub fn save_presets(v: &[(String, Opts)]) {
    write(PRESETS, &presets_text(v));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_as_it_was() {
        let k = Kept { folder: r"D:\a = b".into(), ffmpeg: String::new(), opts: Opts::default().with(&[("out", "mkv"), ("outargs", "-a b=c")]) };
        assert_eq!(parse(&text(&k)), k);
        assert_eq!(parse("start=5\nout=mkv").opts.write(), "out=mkv\n");
        let p = vec![("A [1]".to_string(), k.opts.clone()), ("B".to_string(), Opts::default())];
        assert_eq!(parse_presets(&presets_text(&p)), p);
    }
}

//! What is remembered from one time to the next: `%APPDATA%\WinRust\notes.txt`, a line for each thing.
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Where the notebooks are; empty: `Documents\WinRust Notes`.
    pub folder: String,
    /// The page that was open last, within the folder.
    pub last: String,
    /// Width of the pane on the left, in 96 dpi pixels.
    pub side: i32,
    pub zoom: f32,
    /// The pane on the left: the notebooks, and the headings of a file.
    pub book_pane: bool,
    pub file_pane: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { folder: String::new(), last: String::new(), side: 250, zoom: 1.0, book_pane: true, file_pane: false }
    }
}

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"WinRust\notes.txt"))
}

impl Options {
    pub fn load() -> Options {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| Options::read(&s)).unwrap_or_default()
    }

    fn read(s: &str) -> Options {
        let v: BTreeMap<&str, &str> = s.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
        let d = Options::default();
        let yes = |k: &str, or: bool| v.get(k).map_or(or, |v| *v == "1");
        let text = |k: &str| v.get(k).map(|s| s.to_string()).unwrap_or_default();
        Options {
            folder: text("folder"), last: text("last"),
            side: v.get("side").and_then(|n| n.parse().ok()).unwrap_or(d.side).clamp(120, 900),
            zoom: v.get("zoom").and_then(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).unwrap_or(d.zoom).clamp(0.5, 4.0),
            book_pane: yes("notebooks", d.book_pane), file_pane: yes("headings", d.file_pane),
        }
    }

    fn write(&self) -> String {
        format!("folder={}\nlast={}\nside={}\nzoom={}\nnotebooks={}\nheadings={}\n", self.folder, self.last, self.side, self.zoom, self.book_pane as u8, self.file_pane as u8)
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        _ = winrust_common::style::write_atomic_bytes(&f, self.write().as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read() {
        let o = Options { folder: r"D:\Мои=заметки".into(), last: r"A\b.md".into(), side: 300, zoom: 1.25, book_pane: false, file_pane: true };
        assert_eq!(Options::read(&o.write()), o);
        assert_eq!(Options::read("nonsense\nzoom=NaN\nside=5"), Options { side: 120, ..Options::default() });
    }
}

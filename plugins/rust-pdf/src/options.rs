//! What is remembered from one time to the next: `%APPDATA%\WinRust\pdf.txt`, a line for each thing.
use crate::state::Fit;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub fit: Fit,
    pub contents: bool,
    /// Pages with their colours turned round.
    pub night: bool,
    pub straight: bool,
    pub skip_empty: bool,
    /// The scanner used last and how: address or id, name, feed, colour, resolution, paper.
    pub scanner: String,
    pub scanner_name: String,
    pub scan: [usize; 4],
}

impl Default for Options {
    fn default() -> Options {
        Options { fit: Fit::Width, contents: false, night: false, straight: true, skip_empty: true, scanner: String::new(), scanner_name: String::new(), scan: [0, 0, 1, 0] }
    }
}

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"WinRust\pdf.txt"))
}

impl Options {
    pub fn load() -> Options {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| Options::read(&s)).unwrap_or_default()
    }

    fn read(s: &str) -> Options {
        let v: BTreeMap<&str, &str> = s.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
        let d = Options::default();
        let yes = |k: &str, or: bool| v.get(k).map_or(or, |v| *v == "1");
        let text = |k: &str| v.get(k).map(|s| s.chars().take(500).collect()).unwrap_or_default();
        let mut scan = d.scan;
        for (to, n) in scan.iter_mut().zip(v.get("scan").copied().unwrap_or("").split(',')) {
            *to = n.trim().parse().unwrap_or(*to);
        }
        Options {
            fit: if v.get("fit") == Some(&"page") { Fit::Page } else { Fit::Width },
            contents: yes("contents", d.contents), night: yes("night", d.night), straight: yes("straight", d.straight), skip_empty: yes("skip-empty", d.skip_empty),
            scanner: text("scanner"), scanner_name: text("scanner-name"), scan,
        }
    }

    fn write(&self) -> String {
        let b = |v: bool| v as u8;
        let scan = self.scan.map(|n| n.to_string()).join(",");
        format!("fit={}\ncontents={}\nnight={}\nstraight={}\nskip-empty={}\nscanner={}\nscanner-name={}\nscan={scan}\n",
            if self.fit == Fit::Page { "page" } else { "width" }, b(self.contents), b(self.night), b(self.straight), b(self.skip_empty), self.scanner, self.scanner_name)
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, self.write());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read() {
        let o = Options { fit: Fit::Page, contents: true, night: true, straight: false, skip_empty: false, scanner: "https://10.0.0.5".into(), scanner_name: "HP".into(), scan: [2, 1, 3, 4] };
        assert_eq!(Options::read(&o.write()), o);
        assert_eq!(Options::read("nonsense\nscan=x,9"), Options { scan: [0, 9, 1, 0], ..Options::default() });
    }
}

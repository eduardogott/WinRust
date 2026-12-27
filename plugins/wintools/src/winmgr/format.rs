//! The two files of the tool, as text: the saved layouts (tab-separated, one window a line) and the two choices.
//! Read from disk, so nothing here trusts it: every count and length is bounded and a bad line is only skipped.
use super::fit::{Monitor, Rect};

pub const MOST_LAYOUTS: usize = 50;
pub const MOST_WINDOWS: usize = 200;
pub const NAME_CHARS: usize = 60;
const FIELD_CHARS: usize = 1024;
const FAR: i32 = 100_000;
const HEADER: &str = "# WinRust window layouts 1\n";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shown {
    #[default]
    Normal,
    Maximised,
    Minimised,
    /// Minimised, and maximised again when it comes back.
    MinimisedMax,
}

const SHOWN: [(Shown, &str); 4] = [(Shown::Normal, "n"), (Shown::Maximised, "x"), (Shown::Minimised, "i"), (Shown::MinimisedMax, "ix")];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub exe: String,
    pub class: String,
    pub title: String,
    pub shown: Shown,
    /// On the screen; for a maximised or minimised window where it goes when restored.
    pub rect: Rect,
    pub monitor: Monitor,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub name: String,
    pub windows: Vec<Saved>,
}

#[derive(Debug, Default, PartialEq)]
pub struct File {
    pub layouts: Vec<Layout>,
    /// The layout saved or restored last: what the shortcut restores.
    pub last: String,
}

impl File {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.layouts.iter().position(|l| l.name.to_lowercase() == name.to_lowercase())
    }

    /// false: there are too many already.
    pub fn put(&mut self, layout: Layout) -> bool {
        self.last = layout.name.clone();
        match self.find(&layout.name) {
            Some(i) => self.layouts[i] = layout,
            None if self.layouts.len() < MOST_LAYOUTS => self.layouts.push(layout),
            None => return false,
        }
        true
    }

    pub fn remove(&mut self, name: &str) {
        if let Some(i) = self.find(name) {
            self.layouts.remove(i);
        }
        if self.last.to_lowercase() == name.to_lowercase() {
            self.last.clear();
        }
    }
}

/// One line of text: no tabs or line ends, not endless.
fn clean(s: &str, most: usize) -> String {
    s.chars().take(most).map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// A name as typed; None when nothing is left of it.
pub fn name(typed: &str) -> Option<String> {
    let n = clean(typed.trim(), NAME_CHARS).trim().to_string();
    (!n.is_empty()).then_some(n)
}

fn rect(f: &[&str]) -> Option<Rect> {
    let n = |s: &str| s.parse::<i32>().ok().filter(|v| (-FAR..=FAR).contains(v));
    Some(Rect::new(n(f[0])?, n(f[1])?, n(f[2])?, n(f[3])?))
}

fn window(f: &[&str]) -> Option<Saved> {
    if f.len() != 13 || f.iter().any(|v| v.chars().count() > FIELD_CHARS) || f[0].is_empty() {
        return None;
    }
    let shown = SHOWN.iter().find(|s| s.1 == f[3])?.0;
    let monitor = Monitor { name: f[8].into(), area: rect(&f[9..13])?, work: Rect::default() };
    Some(Saved { exe: f[0].into(), class: f[1].into(), title: f[2].into(), shown, rect: rect(&f[4..8])?, monitor })
}

/// What can be read, and whether something was left out.
pub fn parse(text: &str) -> (File, bool) {
    let mut file = File::default();
    let mut damaged = false;
    let mut open = false; // the last "L" line was taken
    for line in text.trim_start_matches('\u{feff}').lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').take(15).collect();
        match f[0] {
            "L" => {
                open = false;
                let new = f.get(1).and_then(|n| name(n)).filter(|n| file.find(n).is_none() && file.layouts.len() < MOST_LAYOUTS);
                if let Some(name) = new {
                    file.layouts.push(Layout { name, windows: vec![] });
                    open = true;
                } else {
                    damaged = true;
                }
            }
            "W" => match (window(&f[1..]), file.layouts.last_mut()) {
                (Some(w), Some(l)) if open && l.windows.len() < MOST_WINDOWS => l.windows.push(w),
                _ => damaged = true,
            },
            "last" => file.last = f.get(1).and_then(|n| name(n)).unwrap_or_default(),
            _ => damaged = true,
        }
    }
    (file, damaged)
}

pub fn write(file: &File) -> String {
    let mut out = String::from(HEADER);
    let four = |r: Rect| format!("{}\t{}\t{}\t{}", r.left, r.top, r.right, r.bottom);
    for l in &file.layouts {
        out.push_str(&format!("L\t{}\n", clean(&l.name, NAME_CHARS)));
        for w in l.windows.iter().take(MOST_WINDOWS) {
            let shown = SHOWN.iter().find(|s| s.0 == w.shown).map_or("n", |s| s.1);
            let text = |s: &str| clean(s, FIELD_CHARS);
            out.push_str(&format!("W\t{}\t{}\t{}\t{shown}\t{}\t{}\t{}\n", text(&w.exe), text(&w.class), text(&w.title), four(w.rect), text(&w.monitor.name), four(w.monitor.area)));
        }
    }
    if !file.last.is_empty() {
        out.push_str(&format!("last\t{}\n", clean(&file.last, NAME_CHARS)));
    }
    out
}

/// A saved program may be started only when it is an exe named by a whole path on a drive.
pub fn startable(exe: &str) -> bool {
    let b = exe.as_bytes();
    let drive = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    let lower = exe.to_ascii_lowercase();
    // the frame of Store apps starts nothing by itself
    drive && lower.ends_with(".exe") && !exe[3..].contains([':', '"']) && !lower.ends_with(r"\applicationframehost.exe")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// A frame around pinned windows.
    pub frames: bool,
    /// Restoring a layout also starts its programs that are not open.
    pub missing: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { frames: true, missing: false }
    }
}

impl Options {
    pub fn to_text(self) -> String {
        format!("frames={}\nmissing={}\n", self.frames as u8, self.missing as u8)
    }

    pub fn from_text(s: &str) -> Self {
        let mut o = Options::default();
        for (key, v) in s.lines().take(50).filter_map(|l| l.split_once('=')) {
            match (key.trim(), v.trim()) {
                ("frames", "0" | "1") => o.frames = v.trim() == "1",
                ("missing", "0" | "1") => o.missing = v.trim() == "1",
                _ => {}
            }
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Layout {
        let monitor = Monitor { name: r"\\.\DISPLAY1".into(), area: Rect::new(0, 0, 1920, 1080), work: Rect::default() };
        let w = Saved { exe: r"C:\Program Files\a\a.exe".into(), class: "A".into(), title: "Письмо — A".into(), shown: Shown::Maximised, rect: Rect::new(-5, 0, 800, 600), monitor };
        Layout { name: "Работа".into(), windows: vec![w] }
    }

    #[test]
    fn layouts_survive_the_file() {
        let mut f = File::default();
        assert!(f.put(one()));
        assert_eq!(parse(&write(&f)), (f, false));
    }

    #[test]
    fn a_tab_in_a_title_does_not_break_the_line() {
        let mut l = one();
        l.windows[0].title = "a\tb\nL\tx".into();
        let mut f = File::default();
        f.put(l);
        let (read, damaged) = parse(&write(&f));
        assert!(!damaged);
        assert_eq!((read.layouts.len(), read.layouts[0].windows[0].title.as_str()), (1, "a b L x"));
    }

    #[test]
    fn damage_loses_only_the_bad_lines() {
        let mut f = File::default();
        f.put(one());
        let good = write(&f);
        let bad = format!("{good}W\tx\ty\nrubbish\nL\t\nW\ta\tb\tc\tn\t1\t2\t3\t4\tm\t0\t0\t1\t1\n{}", good.replace("Работа", "Дом"));
        let (read, damaged) = parse(&bad);
        assert!(damaged);
        assert_eq!(read.layouts.iter().map(|l| (l.name.as_str(), l.windows.len())).collect::<Vec<_>>(), [("Работа", 1), ("Дом", 1)]);
        let huge = "W\ta\tb\tc\tn\t999999999\t2\t3\t4\tm\t0\t0\t1\t1\n";
        assert_eq!(parse(&format!("L\tx\n{huge}")).0.layouts[0].windows.len(), 0);
    }

    #[test]
    fn counts_and_names_are_bounded() {
        let mut f = File::default();
        for i in 0..MOST_LAYOUTS {
            assert!(f.put(Layout { name: i.to_string(), windows: vec![] }));
        }
        assert!(!f.put(Layout { name: "more".into(), windows: vec![] }));
        assert!(f.put(Layout { name: "1".into(), windows: vec![] }), "overwriting is still allowed");
        f.remove("1");
        assert_eq!((f.layouts.len(), f.last.as_str()), (MOST_LAYOUTS - 1, ""));
        assert_eq!(name("  \t "), None);
        assert_eq!(name(&"я".repeat(500)).unwrap().chars().count(), NAME_CHARS);
    }

    #[test]
    fn only_a_whole_exe_path_is_started() {
        assert!(startable(r"C:\Program Files\a\a.EXE"));
        for no in ["a.exe", r"\\server\share\a.exe", r"C:\a.bat", r"C:\a.exe:x.exe", "C:\\a\" b.exe", r"C:\Windows\System32\ApplicationFrameHost.exe", "", "é:\\a.exe"] {
            assert!(!startable(no), "{no}");
        }
    }

    #[test]
    fn choices_survive_bad_files() {
        let o = Options { frames: false, missing: true };
        assert_eq!(Options::from_text(&o.to_text()), o);
        assert_eq!(Options::from_text("frames=7\njunk"), Options::default());
    }
}

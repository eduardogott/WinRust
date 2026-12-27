//! Titles as file names.
use std::path::{Path, PathBuf};

const LONGEST: usize = 100;

/// A name every Windows program can open.
pub fn safe(title: &str) -> String {
    let mut s: String = title.chars().map(|c| match c {
        ':' => '꞉', '?' => '？', '*' => '＊', '"' => '\'', '<' => '‹', '>' => '›', '/' | '\\' | '|' => '-',
        c if c.is_control() || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}') => ' ',
        c => c,
    }).take(LONGEST).collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_matches(['.', ' ']).to_string();
    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || (stem.chars().count() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit() || "¹²³".contains(c)));
    if s.is_empty() { "-".into() } else if device { format!("{s}_") } else { s }
}

pub(super) fn with(name: &str, ext: &str) -> String {
    if ext.is_empty() { name.into() } else { format!("{name}.{ext}") }
}

/// `dir\name.ext`, with a number when there is one already.
pub fn free(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let first = dir.join(with(name, ext));
    if !taken(&first) { return first }
    (2..).map(|n| dir.join(with(&format!("{name} ({n})"), ext))).find(|p| !taken(p)).unwrap_or(first)
}

fn taken(p: &Path) -> bool {
    // a link that leads nowhere has its name, too
    p.symlink_metadata().is_ok()
}

/// What a page without a title is called: its first line with letters.
pub fn title_from(text: &str) -> Option<String> {
    crate::lines::scan(text.get(..4000).unwrap_or(text)).iter().filter(|l| !l.kind.plain() && !l.kind.table()).map(|l| {
        let s = &text[l.body..l.tail];
        String::from_utf16_lossy(&crate::shown::show(s, 0, &crate::inline::spans(s, &|_| None), None).text).trim().to_string()
    }).find(|s| s.chars().any(char::is_alphanumeric)).map(|s| {
        let short: String = s.chars().take(60).collect();
        if short.len() == s.len() { s } else { short.rsplit_once(' ').map_or(short.clone(), |(a, _)| a.to_string()) }
    })
}

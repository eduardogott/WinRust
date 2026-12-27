//! Reading and writing one file. It is written back the way it was stored, and never over a change somebody else made.
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::SystemTime;

pub const MOST: u64 = 20 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ends { Lf, CrLf }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Letters { Utf8, Bom, Le, Be }

/// How the file was written, and what tells whether it is still the same one.
#[derive(Clone, PartialEq, Debug)]
pub struct Stored { letters: Letters, pub ends: Ends, size: u64, time: Option<SystemTime>, sum: u64 }

#[derive(Debug)]
pub struct Loaded { pub text: String, pub stored: Stored }

#[derive(Debug)]
pub enum Trouble {
    System(io::Error),
    TooLarge,
    /// Not UTF-8 or UTF-16: the bytes, for whoever knows this PC's old code page.
    Letters(Vec<u8>),
    /// Holds zeros: a picture, a program...
    NotText,
    /// Another program has written it since.
    Changed,
}

impl From<io::Error> for Trouble {
    fn from(e: io::Error) -> Self {
        Trouble::System(e)
    }
}

fn sum(b: &[u8]) -> u64 {
    // FNV-1a: only to see whether it is the same
    b.iter().fold(0xcbf29ce484222325, |h, x| (h ^ *x as u64).wrapping_mul(0x100000001b3))
}

fn time(p: &Path) -> (u64, Option<SystemTime>) {
    std::fs::metadata(p).map_or((0, None), |m| (m.len(), m.modified().ok()))
}

impl Default for Stored {
    fn default() -> Self {
        Stored { letters: Letters::Utf8, ends: if cfg!(windows) { Ends::CrLf } else { Ends::Lf }, size: 0, time: None, sum: sum(b"") }
    }
}

impl Stored {
    fn of(path: &Path, b: &[u8], letters: Letters, text: &str) -> Stored {
        let ends = match text.find('\n') { Some(i) if text[..i].ends_with('\r') => Ends::CrLf, Some(_) => Ends::Lf, None => Stored::default().ends };
        let (size, time) = time(path);
        Stored { letters, ends, size, time, sum: sum(b) }
    }

    /// For a text that was read in another way; it is written as UTF-8 from now on.
    pub fn foreign(path: &Path, b: &[u8], text: &str) -> Stored {
        Stored::of(path, b, Letters::Utf8, text)
    }

    fn write(&self, text: &str) -> Vec<u8> {
        let s = if self.ends == Ends::CrLf { text.replace('\n', "\r\n") } else { text.to_string() };
        match self.letters {
            Letters::Utf8 => s.into_bytes(),
            Letters::Bom => [&[0xEF, 0xBB, 0xBF], s.as_bytes()].concat(),
            Letters::Le => [0xFF, 0xFE].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
            Letters::Be => [0xFE, 0xFF].into_iter().chain(s.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
        }
    }

    /// Whether somebody else has written the file since. A look at its date is enough in most cases.
    pub fn stale(&self, path: &Path) -> bool {
        let (size, now) = time(path);
        if now.is_some() && (size, now) == (self.size, self.time) { return false }
        now.is_some() && std::fs::read(path).is_ok_and(|b| sum(&b) != self.sum)
    }
}

pub fn load(path: &Path) -> Result<Loaded, Trouble> {
    let mut b = Vec::new();
    std::fs::File::open(path)?.take(MOST + 1).read_to_end(&mut b)?;
    if b.len() as u64 > MOST { return Err(Trouble::TooLarge) }
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| (b.len() & 1 == 0).then(|| String::from_utf16(&b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>()).ok()).flatten();
    let (text, letters) = match &b[..] {
        [0xEF, 0xBB, 0xBF, r @ ..] => (String::from_utf8(r.to_vec()).ok(), Letters::Bom),
        [0xFF, 0xFE, r @ ..] => (wide(r, u16::from_le_bytes), Letters::Le),
        [0xFE, 0xFF, r @ ..] => (wide(r, u16::from_be_bytes), Letters::Be),
        r => (String::from_utf8(r.to_vec()).ok(), Letters::Utf8),
    };
    let Some(text) = text else { return Err(if b.contains(&0) { Trouble::NotText } else { Trouble::Letters(b) }) };
    if text.contains('\0') { return Err(Trouble::NotText) }
    Ok(Loaded { stored: Stored::of(path, &b, letters, &text), text })
}

/// Writes next to the file first, so that a full disk or a lost connection cannot take the old one.
pub(super) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // through a link to the file it stands for, else the link would become a file
    let path = &std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let written = || -> io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    written().and_then(|_| std::fs::rename(&temp, path)).inspect_err(|_| _ = std::fs::remove_file(&temp))
}

/// `over`: the person said that the other change may go. What the file is like now.
pub fn save(path: &Path, text: &str, was: &Stored, over: bool) -> Result<Stored, Trouble> {
    if !over && was.stale(path) { return Err(Trouble::Changed) }
    let b = was.write(text);
    replace(path, &b)?;
    let (size, time) = time(path);
    Ok(Stored { size, time, sum: sum(&b), ..was.clone() })
}

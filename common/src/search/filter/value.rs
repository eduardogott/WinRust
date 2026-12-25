//! The keys, words and values of the filters.
use super::{Filter, Key};
use crate::search::{parse_excludes, when::{self, Clock}};
use std::ops::Range;

pub(super) const KEYS: [(&str, Key); 25] = [
    ("size", Key::Size), ("tamanho", Key::Size), ("tamaño", Key::Size), ("größe", Key::Size), ("taille", Key::Size), ("размер", Key::Size), ("розмір", Key::Size),
    ("modified", Key::Modified), ("date", Key::Modified), ("modificado", Key::Modified), ("geändert", Key::Modified), ("modifié", Key::Modified), ("изменён", Key::Modified),
    ("изменен", Key::Modified), ("змінено", Key::Modified),
    ("folder", Key::Folder), ("pasta", Key::Folder), ("carpeta", Key::Folder), ("ordner", Key::Folder), ("dossier", Key::Folder), ("папка", Key::Folder),
    ("ext", Key::Ext), ("type", Key::Type), ("tipo", Key::Type), ("тип", Key::Type),
];

const IMAGE: &[&str] = &["jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif", "jxl", "svg", "ico", "psd", "raw", "cr2", "cr3", "nef", "arw", "dng"];
const VIDEO: &[&str] = &["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "mpg", "mpeg", "flv", "ts", "m2ts", "3gp"];
const AUDIO: &[&str] = &["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "wma", "aiff", "mid"];
const DOCUMENT: &[&str] = &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt", "md", "csv", "epub"];
const ARCHIVE: &[&str] = &["zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "tgz", "cab", "iso"];
const PROGRAM: &[&str] = &["exe", "msi", "msix", "appx", "bat", "cmd", "ps1", "lnk"];

const TYPES: [(&[&str], &[&str]); 6] = [
    (&["image", "picture", "photo", "imagem", "imagen", "foto", "bild", "картинка", "изображение", "фото", "зображення"], IMAGE),
    (&["video", "vídeo", "vidéo", "видео", "відео"], VIDEO),
    (&["audio", "music", "áudio", "música", "musik", "musique", "аудио", "музыка", "аудіо", "музика"], AUDIO),
    (&["document", "doc", "documento", "dokument", "документ"], DOCUMENT),
    (&["archive", "zip", "compactado", "comprimido", "archiv", "архив", "архів"], ARCHIVE),
    (&["program", "app", "programa", "programm", "programme", "программа", "програма"], PROGRAM),
];
const FOLDERS: [&str; 8] = ["folder", "directory", "pasta", "carpeta", "ordner", "dossier", "папка", "dir"];
const FILES: [&str; 6] = ["file", "arquivo", "archivo", "datei", "fichier", "файл"];

pub(super) fn value(key: Key, v: &str, clock: &Clock) -> Option<Filter> {
    let lower = v.to_lowercase();
    let exts = |list: &mut dyn Iterator<Item = &str>| Filter::Ext(list.map(|e| format!(".{e}")).collect());
    Some(match key {
        Key::Size => Filter::Size(size(&lower)?),
        Key::Modified => Filter::Modified(modified(&lower, clock)?),
        Key::Folder => {
            // without the leading `\` a folder "#x" would be a comment of the exclusion file
            let drive = v.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && v[1..].starts_with(':');
            Filter::Folder(parse_excludes(&if drive { v.to_string() } else { format!("\\{v}") }).pop()?)
        }
        Key::Ext => {
            let list: Vec<&str> = lower.split([',', ';']).map(|e| e.trim().trim_start_matches('*').trim_start_matches('.')).filter(|e| !e.is_empty()).collect();
            if list.is_empty() || list.len() > 100 {
                return None;
            }
            exts(&mut list.into_iter())
        }
        Key::Type if FOLDERS.contains(&&*lower) => Filter::Dir(true),
        Key::Type if FILES.contains(&&*lower) => Filter::Dir(false),
        Key::Type => exts(&mut TYPES.iter().find(|t| t.0.contains(&&*lower))?.1.iter().copied()),
    })
}

/// (operator, the rest) of `>10mb`.
fn operator(v: &str) -> (&str, &str) {
    [">=", "<=", ">", "<", "="].iter().find_map(|&o| v.strip_prefix(o).map(|r| (o, r.trim_start()))).unwrap_or(("", v))
}

fn some(r: Range<u64>) -> Option<Range<u64>> {
    (r.start < r.end).then_some(r)
}

/// Bytes, from (including) to (excluding). `10mb` alone is what is shown as 10 MB: up to the next one.
fn size(v: &str) -> Option<Range<u64>> {
    if let Some((a, b)) = v.split_once("..") {
        let from = if a.is_empty() { 0 } else { bytes(a)?.0 };
        let to = if b.is_empty() { u64::MAX } else { bytes(b)?.0.saturating_add(1) };
        return if a.is_empty() && b.is_empty() { None } else { some(from..to) };
    }
    let (op, rest) = operator(v);
    let (n, step) = bytes(rest)?;
    some(match op {
        ">" => n.saturating_add(1)..u64::MAX,
        ">=" => n..u64::MAX,
        "<" => 0..n,
        "<=" => 0..n.saturating_add(1),
        _ => n..n.saturating_add(step),
    })
}

/// `1.5gb` as bytes, and one of its last digit.
fn bytes(v: &str) -> Option<(u64, u64)> {
    let end = v.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').unwrap_or(v.len());
    let shift = match v[end..].trim() {
        "" | "b" | "б" => 0,
        "k" | "kb" | "kib" | "кб" => 10,
        "m" | "mb" | "mib" | "мб" => 20,
        "g" | "gb" | "gib" | "гб" => 30,
        "t" | "tb" | "tib" | "тб" => 40,
        _ => return None,
    };
    let number = v[..end].replace(',', ".");
    let (whole, fraction) = number.split_once('.').unwrap_or((&number, ""));
    if whole.is_empty() || fraction.contains('.') || fraction.len() > 9 {
        return None;
    }
    let (unit, ten) = (1u128 << shift, 10u128.pow(fraction.len() as u32));
    let digits: u128 = format!("{whole}{fraction}").parse().ok()?;
    Some((u64::try_from(digits.checked_mul(unit)? / ten).ok()?, ((unit / ten) as u64).max(1)))
}

/// Seconds, from (including) to (excluding).
fn modified(v: &str, clock: &Clock) -> Option<Range<u64>> {
    if let Some((a, b)) = v.split_once("..") {
        let from = if a.is_empty() { 0 } else { when::span(a, clock)?.from };
        let to = if b.is_empty() { u64::MAX } else { when::span(b, clock).map(|s| if s.ago { s.from } else { s.to })? };
        return if a.is_empty() && b.is_empty() { None } else { some(from..to) };
    }
    let (op, rest) = operator(v);
    let s = when::span(rest, clock)?;
    some(match op {
        ">" | ">=" if s.ago => 0..s.from, // more than 7 days ago
        "<" | "<=" if s.ago => s.from..u64::MAX,
        ">" => s.to..u64::MAX,
        ">=" => s.from..u64::MAX,
        "<" => 0..s.from,
        "<=" => 0..s.to,
        _ => s.from..s.to,
    })
}

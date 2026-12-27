//! File types and Windows programs that WinRust registers as handlers and redirects: shared by the installer (wintools and
//! Photo Viewer) and by the Default apps page of rust-settings, so the lists cannot drift apart.

/// Windows' programs that wintools stands in for. mmc.exe: only eventvwr/devmgmt/diskmgmt.msc, the rest passes through.
pub const WT_REPLACES: [&str; 5] = ["notepad.exe", "calc.exe", "regedit.exe", "mmc.exe", "wmplayer.exe"];

/// (ProgID, name in "Open with" and RegisteredApplications, wintools command, what it is, extensions).
pub const WT_TYPES: [(&str, &str, &str, &str, &[&str]); 2] = [
    ("WinRustText", "WinRust Notepad", "notepad", "Text file", &["txt", "log", "ini", "cfg", "md", "env"]),
    ("WinRustMedia", "WinRust Player", "player", "Media file", &["mp3", "wav", "wma", "m4a", "aac", "flac", "ogg", "opus", "mp4", "m4v", "mkv", "avi", "wmv", "mov", "webm", "3gp"]),
];

/// What a small tool of its own can open: an entry in "Open with" and one in Default apps, never the default itself.
pub struct Opens {
    pub prog: &'static str,
    /// The name in RegisteredApplications.
    pub app: &'static str,
    /// The tool's key under SOFTWARE\WinRust.
    pub key: &'static str,
    /// What the files are, and what the tool is.
    pub what: &'static str,
    pub about: &'static str,
    pub exts: &'static [&'static str],
}

/// In step with photoview's EXTS.
pub const PHOTO: Opens = Opens {
    prog: "WinRustPhoto", app: "WinRust Photo Viewer", key: "PhotoView", what: "Picture", about: "Fast picture viewer",
    exts: &["jpg", "jpeg", "jfif", "png", "bmp", "gif", "tif", "tiff", "webp", "heic", "avif"],
};
pub const PDF: Opens = Opens { prog: "WinRustPdf", app: "WinRust PDF", key: "Pdf", what: "PDF document", about: "PDF reader, editor and scanner", exts: &["pdf"] };
pub const MARKDOWN: Opens = Opens { prog: "WinRustMarkdown", app: "WinRust Markdown", key: "Markdown", what: "Markdown text", about: "Light Markdown editor", exts: &["md", "markdown"] };

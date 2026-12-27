#![windows_subsystem = "windows"]
//! PDF files: reading, sorting and marking their pages, and scanning new ones. `rust-pdf [file]`, `--scan` opens the scanner.
//! All that is not the window is in `core`.
mod bar;
mod board;
mod busy;
mod commands;
mod contents;
mod files;
mod letters;
mod marks;
mod menus;
mod ocr;
mod options;
mod paint;
mod print;
mod reader;
mod scanner;
mod search;
mod sheet;
mod state;
mod texts;
mod wnd;

fn main() {
    winrust_common::crash::log_panics("rust-pdf");
    let mut scan = false;
    let mut file = None;
    for a in winrust_common::launch::args().skip(1) {
        if a.eq_ignore_ascii_case("--scan") { scan = true } else { file = Some(std::path::PathBuf::from(a)) }
    }
    wnd::run(file, scan);
}

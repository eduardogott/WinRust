#![windows_subsystem = "windows"]
//! Notes and Markdown. `rust-notes`: the window with the notebooks; `rust-notes <file>` and `rust-notes --markdown`: one
//! Markdown file in a window of its own. All that is not the window is in `core`.
mod bar;
mod book;
mod clip;
mod commands;
mod edit;
mod files;
mod finder;
mod later;
mod links;
mod menus;
mod names;
mod options;
mod outline;
mod pictures;
mod rescue;
mod state;
mod texts;
mod wnd;

fn main() {
    winrust_common::crash::log_panics("rust-notes");
    let (mut file, mut alone) = (None, false);
    for a in winrust_common::launch::args().skip(1) {
        if a.eq_ignore_ascii_case("--markdown") { alone = true } else { file = Some(std::path::PathBuf::from(a)) }
    }
    wnd::run(file, alone);
}

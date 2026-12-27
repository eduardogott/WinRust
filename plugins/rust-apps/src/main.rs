#![windows_subsystem = "windows"]
//! App uninstaller: `ui/` is the window, `uninst/` runs a program's own uninstaller, `left/` finds what stayed,
//! `remove/` takes it away, `winget/` brings programs up to date.
mod com;
mod left;
mod remove;
mod store;
mod ui;
mod uninst;
mod winget;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == remove::elevate::ARG) {
        std::process::exit(remove::elevate::child(&args[1..]));
    }
    ui::run();
}

#![windows_subsystem = "windows"]
//! Which programs connect where, and blocking one through Windows Firewall.
mod data;
mod firewall;
mod single;
mod speedtest;
mod ui;
mod watch;

/// Start argument: choose this program in the window.
pub const SHOW: &str = "--show";

fn main() {
    winrust_common::crash::log_panics("rust-network");
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    // the elevated copy and the uninstaller: one action, an exit code, never a window
    if let Some(action) = firewall::rules::parse(&args) {
        std::process::exit(action.map_or_else(|code| code, firewall::run));
    }
    if args.first().is_some_and(|a| a == watch::ARG) {
        return watch::run();
    }
    let show = args.iter().position(|a| a == SHOW).and_then(|i| args.get(i + 1)).map(String::as_str);
    if !single::taken(args.iter().any(|a| a == ui::REPLACE), show) {
        ui::run(show);
    }
}

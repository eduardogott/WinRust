#![windows_subsystem = "windows"]
//! Which programs connect where, and blocking one through Windows Firewall.
mod data;
mod firewall;
mod single;
mod ui;

fn main() {
    winrust_common::crash::log_panics("rust-network");
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    // the elevated copy and the uninstaller: one action, an exit code, never a window
    if let Some(action) = firewall::rules::parse(&args) {
        std::process::exit(action.map_or_else(|code| code, firewall::run));
    }
    if !single::taken(args.iter().any(|a| a == ui::REPLACE)) {
        ui::run();
    }
}

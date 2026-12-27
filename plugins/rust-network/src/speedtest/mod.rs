//! "Speed test": ping, download and upload against Cloudflare, only when the user presses Start.
mod engine;
mod graph;
mod history;
mod http;
mod maths;
mod net;
mod window;
mod words;

pub use window::open;

/// On the main window's button.
pub fn label() -> String {
    format!("{}…", words::title())
}

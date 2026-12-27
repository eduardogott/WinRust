//! The converter without its window: options, what FFmpeg says about a file, the command lines, progress. No Windows calls,
//! so that it is tested against a real FFmpeg on any system (`tests/real.rs`).
pub mod args;
mod audio;
pub mod caps;
mod extras;
mod filters;
mod image;
mod join;
pub mod names;
pub mod opts;
pub mod presets;
pub mod probe;
pub mod progress;
pub mod time;
mod video;
pub mod shown;

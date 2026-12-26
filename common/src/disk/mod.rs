//! What WinRust Disk and rs-du make of a scan together: identical files (`same.rs`, read through `reader.rs`), and what grew
//! since an earlier scan (`growth.rs`) by the folder sizes kept of it (`folders.rs`, on disk: `shots.rs`).
pub mod folders;
pub mod growth;
pub mod reader;
pub mod same;
pub mod shots;

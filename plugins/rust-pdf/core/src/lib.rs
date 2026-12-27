//! What rust-pdf knows about PDF files: drawing pages, their text and links, and putting files together. Nothing of Windows,
//! so all of it is tested on any system. A page is measured in points (1/72 inch) from its upper left corner, as it is seen.
pub mod desk;
pub mod draw;
pub mod file;
pub mod find;
pub mod geometry;
pub mod links;
pub mod mark;
pub mod scan;
pub mod text;
pub mod worker;
pub mod write;

pub use file::{Failure, File, guarded};
pub use hayro::kurbo::BezPath;
pub use geometry::{Rect, Turn};
pub use mark::Mark;

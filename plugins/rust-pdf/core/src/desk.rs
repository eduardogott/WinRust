//! What a window needs to show and change a document, without the window: the pages and their changes, where they stand, which
//! pictures of them are worth keeping, and what is selected and searched in them.
mod doc;
mod place;
mod pictures;
mod reading;

pub use doc::Doc;
pub use place::{Board, Column};
pub use pictures::{Pictures, Tile, tiles};
pub use reading::{Find, Known, Span, Spot};

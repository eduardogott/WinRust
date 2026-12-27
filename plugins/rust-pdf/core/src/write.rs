//! Writing files: any pages of any files in any order, with what was put on them. What stays is copied as it is, so nothing loses
//! quality; what was taken out is really gone.
mod annot;
mod compress;
mod photo;
mod save;
mod sheets;
mod words;

pub use compress::Level;
pub use photo::{Paper, Photo, jpeg_dpi};
pub use save::{free_name, replace};
pub use words::Word;

use crate::{Failure, File, Turn, mark::Mark};
use std::sync::Arc;

/// A page of the document as it is on the screen.
#[derive(Clone)]
pub struct Sheet {
    pub file: Arc<File>,
    pub page: usize,
    pub turn: Turn,
    /// Measured like the page before `turn`.
    pub marks: Arc<Vec<Mark>>,
    /// What was read from its picture.
    pub words: Option<Arc<Vec<Word>>>,
}

impl Sheet {
    pub fn new(file: Arc<File>, page: usize) -> Sheet {
        Sheet { file, page, turn: Turn::default(), marks: Arc::default(), words: None }
    }

    pub fn all(file: &Arc<File>) -> Vec<Sheet> {
        (0..file.len()).map(|p| Sheet::new(file.clone(), p)).collect()
    }

    /// As it is seen.
    pub fn size(&self) -> (f32, f32) {
        self.turn.size(self.file.sizes[self.page])
    }

    pub fn same(&self, o: &Sheet) -> bool {
        self.file.id == o.file.id && self.page == o.page && self.turn == o.turn && self.marks == o.marks && self.words == o.words
    }
}

#[derive(Clone, Default)]
pub struct Options {
    /// Makes pictures smaller.
    pub level: Option<Level>,
    pub grey: bool,
    /// Empty: none.
    pub password: String,
}

/// The bytes of a PDF with these pages. `main` is the file whose title, contents and forms are kept.
pub fn pdf(main: &Arc<File>, pages: &[Sheet], o: &Options) -> Result<Vec<u8>, Failure> {
    let bytes = crate::file::guarded(|| {
        let mut doc = sheets::build(main, pages)?;
        if let Some(level) = o.level {
            compress::shrink(&mut doc, level, o.grey);
        }
        save::bytes(&mut doc, &o.password)
    })
    .ok_or(Failure::Broken)??;
    // what is written must be readable before it may replace anything
    let again = File::new(Arc::new(bytes), &o.password)?;
    if again.len() != pages.len() {
        return Err(Failure::Broken);
    }
    Ok(Arc::try_unwrap(again.bytes).unwrap_or_else(|b| (*b).clone()))
}

/// A picture, or a scanned page, as a file of one page.
pub fn from_photo(p: &Photo) -> Result<File, Failure> {
    let bytes = crate::file::guarded(|| photo::document(p).and_then(|mut d| save::bytes(&mut d, ""))).ok_or(Failure::Broken)??;
    File::new(Arc::new(bytes), "")
}

fn broken(_: lopdf::Error) -> Failure {
    Failure::Broken
}

#[cfg(test)]
mod tests;

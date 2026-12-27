//! An opened PDF. Whatever is wrong with a file ends in a `Failure`, never in the end of the program: the library that reads
//! it may panic on damaged data, and that is caught here.
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It needs a password, or another one than the one given.
    Password,
    /// Protected in a way that is not known here.
    Protection,
    /// No PDF, or too damaged.
    Broken,
    /// Larger than what is read into memory.
    Large,
    System(String),
}

/// The whole file is in memory while it is open: nobody waits for its disk, and it can be replaced meanwhile.
pub const MOST: u64 = 2 << 30;

static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct File {
    /// Another number for every file opened, also for the same one opened again.
    pub id: u64,
    pub pdf: Pdf,
    pub bytes: Arc<Vec<u8>>,
    pub password: String,
    /// What each page measures, as it is seen.
    pub sizes: Vec<(f32, f32)>,
}

/// Runs what may panic on damaged data.
pub fn guarded<T>(f: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// A PDF may have other bytes before its first ones.
pub fn is_pdf(b: &[u8]) -> bool {
    b[..b.len().min(1024)].windows(5).any(|w| w == b"%PDF-")
}

pub fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    let system = |e: std::io::Error| Failure::System(e.to_string());
    let f = std::fs::File::open(path).map_err(system)?;
    if f.metadata().map_err(system)?.len() > MOST {
        return Err(Failure::Large);
    }
    let mut v = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(f, MOST + 1), &mut v).map_err(system)?;
    Ok(v)
}

impl File {
    pub fn new(bytes: Arc<Vec<u8>>, password: &str) -> Result<File, Failure> {
        let data = bytes.clone();
        let pdf = guarded(|| Pdf::new_with_password(data, password)).ok_or(Failure::Broken)?.map_err(|e| match e {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Failure::Password,
            LoadPdfError::Decryption(_) => Failure::Protection,
            LoadPdfError::Invalid => Failure::Broken,
        })?;
        let sizes = guarded(|| pdf.pages().iter().map(|p| sane(p.render_dimensions())).collect::<Vec<_>>()).filter(|v| !v.is_empty()).ok_or(Failure::Broken)?;
        Ok(File { id: NEXT.fetch_add(1, Ordering::Relaxed), pdf, bytes, password: password.into(), sizes })
    }

    pub fn len(&self) -> usize {
        self.sizes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sizes.is_empty()
    }
}

fn sane((w, h): (f32, f32)) -> (f32, f32) {
    let one = |v: f32| if v.is_finite() { v.clamp(1.0, 20_000.0) } else { 612.0 };
    (one(w), one(h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::sample;

    #[test]
    fn what_is_no_pdf_says_so() {
        for b in [&b""[..], b"%PDF-1.7", b"hello", b"%PDF-1.4\n1 0 obj<</Type/Catalog>>endobj\ntrailer<</Root 1 0 R>>"] {
            assert_eq!(File::new(Arc::new(b.to_vec()), "").err(), Some(Failure::Broken));
        }
        assert_eq!(File::new(Arc::new(sample(&["a", "b"])), "").unwrap().len(), 2);
        assert!(is_pdf(b"\n\n%PDF-1.7") && !is_pdf(b"%PD"));
    }
}

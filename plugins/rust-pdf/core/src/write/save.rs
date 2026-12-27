//! From the document to the disk.
use super::broken;
use crate::Failure;
use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{Document, EncryptionState, EncryptionVersion, Object, Permissions, SaveOptions, StringFormat};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn random<const N: usize>() -> Result<[u8; N], Failure> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Failure::System(e.to_string()))?;
    Ok(b)
}

pub fn bytes(doc: &mut Document, password: &str) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    if password.is_empty() {
        doc.save_modern(&mut out).map_err(|e| Failure::System(e.to_string()))?;
        return Ok(out);
    }
    // AES with 256 bits, the way of PDF 2.0
    let aes: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let key = random::<32>()?;
    let id = Object::String(random::<16>()?.to_vec(), StringFormat::Hexadecimal);
    doc.trailer.set("ID", vec![id.clone(), id]);
    doc.version = "2.0".into();
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), aes)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(broken)?;
    doc.encrypt(&state).map_err(broken)?;
    // object streams would have to be made before the protection: the plain form is read by everyone
    doc.save_with_options(&mut out, SaveOptions::builder().use_object_streams(false).use_xref_streams(false).build()).map_err(|e| Failure::System(e.to_string()))?;
    Ok(out)
}

/// Writes next to the file first, so that a full disk or a lost connection cannot take the old one.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let system = |e: std::io::Error| Failure::System(e.to_string());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!("{name}.{}.tmp", std::process::id()));
    let written = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        std::io::Write::write_all(&mut f, bytes)?;
        f.sync_all()
    };
    written().and_then(|_| std::fs::rename(&temp, path)).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        system(e)
    })
}

/// `dir\name.ext`, with a number when there is one already.
pub fn free_name(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{name}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{name} ({n}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

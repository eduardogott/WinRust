//! The list of copied things on the disk, sealed. Versions before wrote it down as it was, pictures too.
use crate::app::file;
use smooth_core::stash::{Stash, StashKind};
use smooth_platform::sealed;
use std::path::{Path, PathBuf};

fn list() -> PathBuf {
    file("stash.sealed")
}

pub fn save(s: &Stash) -> std::io::Result<()> {
    sealed::write(&list(), &serde_json::to_vec(s)?)
}
/// Also takes back what was lent to other programs the last time.
pub fn load() -> Stash {
    sealed::take_back();
    let old = file("stash.json");
    let mut s: Stash = match sealed::text(&list()) {
        Some(t) => serde_json::from_str(&t).unwrap_or_else(|_| {
            let _ = std::fs::rename(list(), list().with_extension("bad"));
            Stash::default()
        }),
        None if old.exists() => smooth_core::store::load(&old),
        None => return Stash::default(),
    };
    // Also a picture that could not be sealed the last time.
    let new = convert(&mut s, &file("stash"));
    if !new && !old.exists() {
        return s;
    }
    // The readable one goes only once the other is there.
    if save(&s).is_ok() {
        let _ = std::fs::remove_file(old);
    }
    s
}
/// Seal the pictures in our own folder; those somewhere else belong to somebody.
fn convert(s: &mut Stash, ours: &Path) -> bool {
    let mut new = false;
    for i in &mut s.items {
        if let StashKind::Image(p) = &mut i.kind {
            if Path::new(p).starts_with(ours) && !sealed::is_sealed(p) {
                if let Some(to) = sealed::convert(Path::new(p)) {
                    *p = to.to_string_lossy().into_owned();
                    new = true;
                }
            }
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_from_before_are_sealed_and_others_left_alone() {
        let ours = std::env::temp_dir().join(format!("smooth-vault-{}", std::process::id()));
        let own = ours.join("ab");
        std::fs::create_dir_all(&own).unwrap();
        let png = own.join("Picture.png");
        std::fs::write(&png, "a picture").unwrap();
        let mut s = Stash::default();
        s.push(StashKind::Image(r"C:\Windows\other.png".into()), 1, None);
        s.push(StashKind::Image(png.to_string_lossy().into_owned()), 2, None);
        assert!(convert(&mut s, &ours));
        assert!(!convert(&mut s, &ours));
        let faces: Vec<_> = s.items.iter().filter_map(|i| i.face()).collect();
        assert!(sealed::is_sealed(faces[0]) && !png.exists());
        assert_eq!(sealed::read(Path::new(faces[0])).unwrap(), b"a picture");
        assert_eq!(faces[1], r"C:\Windows\other.png");
        std::fs::remove_dir_all(ours).unwrap();
    }
}

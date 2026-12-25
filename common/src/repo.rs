//! The GitHub repository this WinRust belongs to: its releases, mods, app list and issue reports all come from here.
//! A fork changes `repo!` and builds its releases with its own signing key (docs/releasing.md).

macro_rules! repo {
    () => {
        "eduardogott/WinRust"
    };
}

pub const REPO: &str = repo!();
pub const RELEASES: &str = concat!("https://github.com/", repo!(), "/releases");
/// The repository's files on main, as text.
pub const RAW: &str = concat!("https://raw.githubusercontent.com/", repo!(), "/main/");
pub const MODS_HOWTO: &str = concat!("https://github.com/", repo!(), "/blob/main/mods/README.md");

/// The ed25519 public key (hex) whose signature an update must carry. The release build passes it in; a build without it, such
/// as one made at home, takes no updates at all: nobody else's release may replace it.
pub const UPDATE_KEY: Option<&str> = match option_env!("WINRUST_UPDATE_KEY") {
    Some(k) if is_key(k) => Some(k),
    Some(k) if !k.is_empty() => panic!("WINRUST_UPDATE_KEY must be 64 hex digits: `winrust-sign pubkey` prints it"),
    _ => None,
};

const fn is_key(k: &str) -> bool {
    let b = k.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_hexdigit() {
            return false;
        }
        i += 1;
    }
    b.len() == 64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_64_hex_digits() {
        assert!(is_key(&"0aF9".repeat(16)));
        assert!(!is_key("") && !is_key(&"0a".repeat(31)) && !is_key(&"0g".repeat(32)));
    }

    #[test]
    fn every_address_is_in_the_repository() {
        for url in [RELEASES, RAW, MODS_HOWTO] {
            assert!(url.starts_with("https://") && url.contains(&format!("/{REPO}/")), "{url}");
        }
    }
}

//! Signs WinRust release manifests for the auto-updater (src/update).
//!   winrust-sign keygen                        new key; it goes to %USERPROFILE%\.winrust\update-signing.key
//!   winrust-sign pubkey                        prints the public key, WINRUST_UPDATE_KEY of a release build (common/src/repo.rs)
//!   winrust-sign sign <file> <signature out>
//! The private key is that file, another one named by WINRUST_SIGNING_KEY, or the 64 hex digits in WINRUST_SIGNING_SEED (a
//! secret of the release workflow).
//! The private key never goes into the repository. Lose it and installed copies can no longer be updated automatically
//! (they would need a new installer with a new public key): keep a backup somewhere offline.
use ed25519_dalek::{Signer, SigningKey};
use std::{env, fs, path::PathBuf, process::exit};

fn key_path() -> PathBuf {
    env::var_os("WINRUST_SIGNING_KEY").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(r".winrust\update-signing.key"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn fail(m: &str) -> ! {
    eprintln!("winrust-sign: {m}");
    exit(1)
}

fn load() -> SigningKey {
    let s = match env::var("WINRUST_SIGNING_SEED") {
        Ok(s) if !s.trim().is_empty() => s,
        _ => {
            let p = key_path();
            fs::read_to_string(&p).unwrap_or_else(|e| fail(&format!("{}: {e}", p.display())))
        }
    };
    SigningKey::from_bytes(&seed(&s).unwrap_or_else(|| fail("the key is not 64 hex digits")))
}

fn seed(s: &str) -> Option<[u8; 32]> {
    let s = s.trim();
    if s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b: Vec<u8> = (0..64).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect();
    b.try_into().ok()
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["keygen"] => {
            let p = key_path();
            if p.exists() {
                fail(&format!("{} already exists: refusing to replace a key that installed copies trust", p.display()));
            }
            let mut seed = [0u8; 32];
            getrandom::getrandom(&mut seed).unwrap_or_else(|e| fail(&e.to_string()));
            fs::create_dir_all(p.parent().unwrap()).unwrap_or_else(|e| fail(&e.to_string()));
            fs::write(&p, hex(&seed)).unwrap_or_else(|e| fail(&e.to_string()));
            println!("private key: {} (back it up offline)", p.display());
        }
        ["pubkey"] => println!("{}", hex(load().verifying_key().as_bytes())),
        ["sign", file, out] => {
            let data = fs::read(file).unwrap_or_else(|e| fail(&format!("{file}: {e}")));
            fs::write(out, hex(&load().sign(&data).to_bytes()) + "\n").unwrap_or_else(|e| fail(&e.to_string()));
        }
        _ => fail("usage: winrust-sign keygen | pubkey | sign <file> <signature out>"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_64_hex_digits_and_nothing_else() {
        assert_eq!(seed(&format!(" {}\r\n", "0aFF".repeat(16))).unwrap()[..2], [10, 255]);
        for bad in ["", "0a", &"0g".repeat(32), &"0a".repeat(33), &"é".repeat(32)] {
            assert!(seed(bad).is_none(), "{bad}");
        }
    }
}

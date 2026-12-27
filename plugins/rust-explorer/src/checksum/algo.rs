//! The five checksums, all made from the same pieces as a file is read once. CNG (bcrypt.dll) does SHA and MD5.
use std::{io, ptr};
use windows_sys::Win32::Security::Cryptography::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Algo { Sha256, Sha1, Md5, Sha512, Crc32 }

pub(crate) const ALL: [Algo; 5] = [Algo::Sha256, Algo::Sha1, Algo::Md5, Algo::Sha512, Algo::Crc32];

impl Algo {
    pub(crate) fn name(self) -> &'static str { ["SHA-256", "SHA-1", "MD5", "SHA-512", "CRC32"][self as usize] }
    pub(crate) fn extension(self) -> &'static str { ["sha256", "sha1", "md5", "sha512", "sfv"][self as usize] }
    /// Hex digits of one value.
    pub(crate) fn digits(self) -> usize { [64, 40, 32, 128, 8][self as usize] }
    pub(crate) fn of_digits(n: usize) -> Option<Algo> { ALL.into_iter().find(|a| a.digits() == n) }
    pub(crate) fn of_extension(ext: &str) -> Option<Algo> { ALL.into_iter().find(|a| ext.eq_ignore_ascii_case(a.extension())) }
}

/// A pasted or typed checksum without its spaces, in lower case, and which kind its length says it is. None for anything else.
pub(crate) fn expected(text: &str) -> Option<(Algo, String)> {
    if text.len() > 1024 { return None; }
    let hex: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    Some((Algo::of_digits(hex.len())?, hex.to_ascii_lowercase()))
}

struct Cng(BCRYPT_HASH_HANDLE);
impl Drop for Cng { fn drop(&mut self) { unsafe { BCryptDestroyHash(self.0); } } }

fn check(status: i32) -> io::Result<()> {
    if status >= 0 { Ok(()) } else { Err(io::Error::other(format!("CNG 0x{status:08X}"))) }
}

/// Values of `ALL`, by index; only those that were asked for.
pub(crate) type Sums = [Option<String>; 5];

pub(crate) struct Hasher { cng: [Option<Cng>; 4], crc: Option<flate2::Crc> }

impl Hasher {
    pub(crate) fn new(wanted: &[Algo]) -> io::Result<Hasher> {
        let mut h = Hasher { cng: [None, None, None, None], crc: None };
        for &a in wanted {
            let provider = match a {
                Algo::Sha256 => BCRYPT_SHA256_ALG_HANDLE, Algo::Sha1 => BCRYPT_SHA1_ALG_HANDLE,
                Algo::Md5 => BCRYPT_MD5_ALG_HANDLE, Algo::Sha512 => BCRYPT_SHA512_ALG_HANDLE,
                Algo::Crc32 => { h.crc = Some(flate2::Crc::new()); continue; }
            };
            let mut hash = ptr::null_mut();
            check(unsafe { BCryptCreateHash(provider, &mut hash, ptr::null_mut(), 0, ptr::null(), 0, 0) })?;
            h.cng[a as usize] = Some(Cng(hash));
        }
        Ok(h)
    }

    pub(crate) fn update(&mut self, data: &[u8]) -> io::Result<()> {
        for part in data.chunks(1 << 30) { // the length is a u32
            for c in self.cng.iter().flatten() { check(unsafe { BCryptHashData(c.0, part.as_ptr(), part.len() as u32, 0) })?; }
        }
        if let Some(crc) = &mut self.crc { crc.update(data); }
        Ok(())
    }

    pub(crate) fn finish(self) -> io::Result<Sums> {
        let mut sums: Sums = Default::default();
        for a in ALL {
            if a == Algo::Crc32 { sums[a as usize] = self.crc.as_ref().map(|c| format!("{:08x}", c.sum())); continue; }
            let Some(c) = &self.cng[a as usize] else { continue };
            let mut out = vec![0u8; a.digits() / 2];
            check(unsafe { BCryptFinishHash(c.0, out.as_mut_ptr(), out.len() as u32, 0) })?;
            sums[a as usize] = Some(out.iter().map(|b| format!("{b:02x}")).collect());
        }
        Ok(sums)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_known_values_of_abc_in_one_pass_and_in_pieces() {
        let mut h = Hasher::new(&ALL).unwrap();
        for part in [&b"a"[..], b"", b"bc"] { h.update(part).unwrap(); }
        let sums = h.finish().unwrap().map(Option::unwrap);
        assert_eq!(sums[0], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sums[1], "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(sums[2], "900150983cd24fb0d6963f7d28e17f72");
        assert!(sums[3].starts_with("ddaf35a193617aba") && sums[3].len() == 128);
        assert_eq!(sums[4], "352441c2");
        let only = Hasher::new(&[Algo::Md5]).unwrap().finish().unwrap();
        assert_eq!(only.iter().filter(|s| s.is_some()).count(), 1);
    }

    #[test]
    fn a_pasted_value_is_known_by_its_length() {
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(expected(&format!(" {}\r\n", sum.to_uppercase())), Some((Algo::Sha256, sum.into())));
        assert_eq!(expected("3524 41C2"), Some((Algo::Crc32, "352441c2".into())));
        assert_eq!(expected("900150983cd24fb0 d6963f7d28e17f72").unwrap().0, Algo::Md5);
        for no in ["", "abc", &sum[1..], &format!("{sum} file.zip"), &sum.replace('b', "g"), &"é".repeat(32), &"a".repeat(5000)] {
            assert_eq!(expected(no), None, "{no}");
        }
    }
}

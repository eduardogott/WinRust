//! Encrypted entries: WinZip's AES (AE-1 and AE-2; 128, 192, 256 bits) both ways and the old ZipCrypto for reading.
//! The ciphers and hashes are the RustCrypto crates; here is only how a ZIP uses them. ZipCrypto is broken by design: it
//! is read because old archives have it, and never written.
use super::{CRC, inflate::bad};
use aes::{Aes128, Aes192, Aes256};
use ctr::{Ctr128LE, cipher::{KeyIvInit, StreamCipher}};
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use std::io::{self, Read};
use zeroize::{Zeroize, Zeroizing};

const TAG: usize = 10; // bytes of the HMAC kept behind the data
const ROUNDS: u32 = 1000; // of PBKDF2, fixed by the format

/// The bytes of a password; wiped when dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    pub fn new(bytes: Vec<u8>) -> Secret { Secret(Zeroizing::new(bytes)) }
    pub fn bytes(&self) -> &[u8] { &self.0 }
    #[cfg(test)]
    pub fn text(s: &str) -> Secret { Secret::new(s.as_bytes().to_vec()) }
}

/// The AES extra field (0x9901) of an entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Aes { pub(super) strength: u8, pub(super) checksum: bool } // checksum: AE-1, whose CRC field is the data's

impl Aes {
    /// (the settings, how the data was packed before it was encrypted); None for one this program does not know.
    pub(super) fn extra(x: &[u8]) -> (Option<Aes>, u16) {
        match *x {
            [v @ (1 | 2), 0, b'A', b'E', strength @ 1..=3, m0, m1, ..] => (Some(Aes { strength, checksum: v == 1 }), u16::from_le_bytes([m0, m1])),
            _ => (None, 99),
        }
    }
    fn key(self) -> usize { 8 + 8 * self.strength as usize }
    fn salt(self) -> usize { self.key() / 2 }
}

enum Cipher { A128(Box<Ctr128LE<Aes128>>), A192(Box<Ctr128LE<Aes192>>), A256(Box<Ctr128LE<Aes256>>) }

/// The two keys of one entry at work.
struct Sealed { cipher: Cipher, mac: Hmac<Sha1> }

impl Sealed {
    /// The keys for `salt`, and the two bytes that tell a wrong password.
    fn new(secret: &Secret, salt: &[u8], key: usize) -> (Sealed, [u8; 2]) {
        let mut k = Zeroizing::new([0u8; 66]);
        let k = &mut k[..2 * key + 2];
        pbkdf2::pbkdf2_hmac::<Sha1>(&secret.0, salt, ROUNDS, k);
        let mut iv = [0u8; 16];
        iv[0] = 1; // the counter starts at 1, little endian
        let cipher = match key {
            16 => Cipher::A128(Box::new(Ctr128LE::new_from_slices(&k[..16], &iv).expect("sizes match"))),
            24 => Cipher::A192(Box::new(Ctr128LE::new_from_slices(&k[..24], &iv).expect("sizes match"))),
            _ => Cipher::A256(Box::new(Ctr128LE::new_from_slices(&k[..32], &iv).expect("sizes match"))),
        };
        let mac = Hmac::new_from_slice(&k[key..2 * key]).expect("any size fits");
        (Sealed { cipher, mac }, [k[2 * key], k[2 * key + 1]])
    }

    fn turn(&mut self, b: &mut [u8]) {
        match &mut self.cipher { Cipher::A128(c) => c.apply_keystream(b), Cipher::A192(c) => c.apply_keystream(b), Cipher::A256(c) => c.apply_keystream(b) }
    }
}

/// Encrypts one entry with AES-256: `head` goes before the data and `tag()` behind it.
pub(super) struct Seal { sealed: Sealed, pub(super) head: Vec<u8> }

impl Seal {
    pub(super) const OVERHEAD: u64 = (16 + 2 + TAG) as u64;

    pub(super) fn new(secret: &Secret) -> io::Result<Seal> {
        use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
        let mut salt = vec![0u8; 16];
        if unsafe { BCryptGenRandom(std::ptr::null_mut(), salt.as_mut_ptr(), 16, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } < 0 { return Err(bad("no random numbers")); }
        let (sealed, check) = Sealed::new(secret, &salt, 32);
        salt.extend_from_slice(&check);
        Ok(Seal { sealed, head: salt })
    }

    pub(super) fn data(&mut self, b: &mut [u8]) {
        self.sealed.turn(b);
        self.sealed.mac.update(b);
    }

    pub(super) fn tag(self) -> [u8; TAG] {
        let all = self.sealed.mac.finalize().into_bytes();
        std::array::from_fn(|i| all[i])
    }
}

/// PKWARE's old cipher.
struct Old([u32; 3]);

impl Old {
    fn new(secret: &Secret) -> Old {
        let mut k = Old([0x1234_5678, 0x2345_6789, 0x3456_7890]);
        for &b in secret.0.iter() { k.update(b); }
        k
    }
    fn update(&mut self, b: u8) {
        let step = |c: u32, b: u8| CRC[0][((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        self.0[0] = step(self.0[0], b);
        self.0[1] = self.0[1].wrapping_add(self.0[0] & 0xFF).wrapping_mul(134_775_813).wrapping_add(1);
        self.0[2] = step(self.0[2], (self.0[1] >> 24) as u8);
    }
    fn open(&mut self, b: &mut [u8]) {
        for x in b {
            let t = (self.0[2] | 2) as u16;
            *x ^= (t.wrapping_mul(t ^ 1) >> 8) as u8;
            self.update(*x);
        }
    }
}

impl Drop for Old { fn drop(&mut self) { self.0.zeroize(); } }

/// What stands before the data of an encrypted entry; a password is tried on it.
pub(super) enum Lock { Aes(Aes, Vec<u8>), Old([u8; 12], u8) }

/// The keys that opened a lock.
pub(super) struct Key(Kind);
enum Kind { Aes(Box<Sealed>), Old(Old) }

impl Lock {
    /// Reads the lock from the start of an entry's data; also how many bytes it takes before and behind the data.
    pub(super) fn read(r: &mut impl Read, aes: Option<Aes>, check: u8) -> io::Result<(Lock, u64)> {
        let Some(a) = aes else {
            let mut h = [0u8; 12];
            r.read_exact(&mut h)?;
            return Ok((Lock::Old(h, check), 12));
        };
        let mut h = vec![0u8; a.salt() + 2];
        r.read_exact(&mut h)?;
        let len = (h.len() + TAG) as u64;
        Ok((Lock::Aes(a, h), len))
    }

    /// None: certainly the wrong password. A wrong one passes once in 65536 tries for AES, once in 256 for the old cipher:
    /// only the checks at the end of the data are proof.
    pub(super) fn open(&self, secret: &Secret) -> Option<Key> {
        match self {
            Lock::Aes(a, h) => {
                let (sealed, check) = Sealed::new(secret, &h[..a.salt()], a.key());
                (h[a.salt()..] == check).then(|| Key(Kind::Aes(Box::new(sealed))))
            }
            Lock::Old(h, check) => {
                let (mut k, mut h) = (Old::new(secret), *h);
                k.open(&mut h);
                (h[11] == *check).then_some(Key(Kind::Old(k)))
            }
        }
    }
}

/// The data of an entry, decrypted when it has a key. `finish` must agree before what was read is worth anything.
pub(super) struct Body<R: Read> { r: io::Take<R>, key: Option<Key> }

impl<R: Read> Body<R> {
    pub(super) fn new(r: R, len: u64, key: Option<Key>) -> Body<R> { Body { r: r.take(len), key } }

    /// Reads what the unpacker left over and checks the authentication code behind the data.
    pub(super) fn finish(mut self) -> io::Result<bool> {
        if !matches!(self.key, Some(Key(Kind::Aes(_)))) { return Ok(true); }
        let mut rest = [0u8; 4096];
        while self.read(&mut rest)? > 0 {}
        let Some(Key(Kind::Aes(sealed))) = self.key else { return Ok(true) };
        let (mut tag, mut r) = ([0u8; TAG], self.r.into_inner());
        r.read_exact(&mut tag)?;
        Ok(sealed.mac.verify_truncated_left(&tag).is_ok()) // in constant time
    }
}

impl<R: Read> Read for Body<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.r.read(buf)?;
        match &mut self.key {
            Some(Key(Kind::Aes(s))) => { s.mac.update(&buf[..n]); s.turn(&mut buf[..n]); }
            Some(Key(Kind::Old(k))) => k.open(&mut buf[..n]),
            None => {}
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aes_field_is_read_strictly() {
        assert_eq!(Aes::extra(&[2, 0, b'A', b'E', 3, 8, 0]), (Some(Aes { strength: 3, checksum: false }), 8));
        assert_eq!(Aes::extra(&[1, 0, b'A', b'E', 1, 0, 0]), (Some(Aes { strength: 1, checksum: true }), 0));
        for broken in [&[2u8, 0, b'A', b'E', 4, 8, 0][..], &[3, 0, b'A', b'E', 3, 8, 0], &[2, 0, b'A', b'E', 0, 8, 0], &[2, 0, b'A', b'E', 3], &[]] {
            assert_eq!(Aes::extra(broken), (None, 99)); // stays method 99: refused
        }
        let sizes = [1, 2, 3].map(|strength| { let a = Aes { strength, checksum: false }; (a.key(), a.salt()) });
        assert_eq!(sizes, [(16, 8), (24, 12), (32, 16)]);
    }

    #[test]
    fn sealed_data_opens_only_unchanged_and_with_the_password() {
        let secret = Secret::text("pässword");
        let plain: Vec<u8> = (0..5000u32).map(|i| (i * 7) as u8).collect();
        let mut seal = Seal::new(&secret).unwrap();
        let mut file = seal.head.clone();
        let mut data = plain.clone();
        for part in data.chunks_mut(777) { seal.data(part); }
        assert_ne!(data, plain);
        file.extend_from_slice(&data);
        file.extend_from_slice(&seal.tag());
        assert_eq!(file.len() as u64, plain.len() as u64 + Seal::OVERHEAD);
        let open = |file: &[u8], s: &Secret| -> Option<(Vec<u8>, bool)> {
            let mut r = file;
            let (lock, extra) = Lock::read(&mut r, Some(Aes { strength: 3, checksum: false }), 0).unwrap();
            let mut body = Body::new(r, file.len() as u64 - extra, Some(lock.open(s)?));
            let mut got = vec![0; 100]; // the unpacker stops before the end
            body.read_exact(&mut got).unwrap();
            Some((got, body.finish().unwrap()))
        };
        let (got, good) = open(&file, &secret).unwrap();
        assert!(good && got == plain[..100]);
        assert!((0..20).filter(|i| open(&file, &Secret::text(&format!("wrong {i}"))).is_some()).count() < 3);
        for i in [18, 2000, file.len() - 1] { // one bit of the data or of its tag
            let mut f = file.clone();
            f[i] ^= 1;
            assert!(!open(&f, &secret).unwrap().1, "byte {i}");
        }
        let again = Seal::new(&secret).unwrap();
        assert_ne!(again.head[..16], file[..16]); // a new salt every time
    }
}

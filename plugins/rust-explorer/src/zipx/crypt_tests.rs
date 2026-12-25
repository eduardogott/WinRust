//! Encrypted archives, ours and those of other programs.
use super::{Secret, Writer, extract::{extract, extract_some}, prepare, prepare_sealed};
use crate::zippass::know;
use std::{fs, io::{Read, Write}, path::PathBuf};

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rx-crypt-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn text(n: usize) -> Vec<u8> { (0..n).map(|i| b"some words that repeat, "[i % 24]).collect() }

#[test]
fn ours_open_here_and_in_another_implementation() {
    let d = tmp("ours");
    let (small, big) = (text(5000), text(300_000));
    fs::write(d.join("small.txt"), &small).unwrap();
    fs::write(d.join("big.txt"), &big).unwrap();
    fs::write(d.join("empty.txt"), "").unwrap();
    let z = d.join("o.zip");
    let secret = Secret::text("correct horse");
    let mut w = Writer::new(fs::File::create(&z).unwrap());
    w.add_dir("dir", (0, 0x5821)).unwrap();
    w.add_prepared(prepare_sealed("dir/small.txt".into(), &d.join("small.txt"), &secret).unwrap()).unwrap();
    w.add_prepared(prepare_sealed("dir/empty.txt".into(), &d.join("empty.txt"), &secret).unwrap()).unwrap();
    w.add_stream("dir/big.txt".into(), &d.join("big.txt"), Some(&secret), |_| true).unwrap();
    w.finish().unwrap();
    let raw = fs::read(&z).unwrap();
    assert!(!raw.windows(10).any(|p| p == b"some words"));
    let mut a = zip::ZipArchive::new(fs::File::open(&z).unwrap()).unwrap();
    for (name, want) in [("dir/small.txt", &small), ("dir/big.txt", &big), ("dir/empty.txt", &vec![])] {
        let mut got = vec![];
        a.by_name_decrypt(name, b"correct horse").unwrap().read_to_end(&mut got).unwrap();
        assert!(&got == want, "{name}");
        assert!(a.by_name(name).is_err(), "{name} must need the password");
    }
    assert!(extract(&z, &d.join("none"), |_| {}, |_| true).is_err(), "no password known, nobody to ask");
    assert!(!d.join("none/dir/small.txt").exists());
    know(&z, "correct horse");
    extract(&z, &d.join("back"), |_| {}, |_| true).unwrap();
    assert!(fs::read(d.join("back/dir/small.txt")).unwrap() == small && fs::read(d.join("back/dir/big.txt")).unwrap() == big);
    assert_eq!(fs::read(d.join("back/dir/empty.txt")).unwrap(), b"");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_changed_byte_is_noticed_and_leaves_no_file() {
    let d = tmp("changed");
    let mut seed = 7u32;
    let noise: Vec<u8> = (0..4000).map(|_| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345); (seed >> 16) as u8 }).collect();
    fs::write(d.join("a.bin"), noise).unwrap(); // stored: no unpacker would notice
    let z = d.join("o.zip");
    let secret = Secret::text("pw");
    let mut w = Writer::new(vec![]);
    w.add_prepared(prepare("open.bin".into(), &d.join("a.bin")).unwrap()).unwrap();
    w.add_prepared(prepare_sealed("a.bin".into(), &d.join("a.bin"), &secret).unwrap()).unwrap();
    let mut raw = w.finish().unwrap();
    let at = raw.windows(5).rposition(|p| p == b"a.bin").unwrap() - 46 - 2000; // well inside the sealed data
    assert!(at > raw.windows(5).position(|p| p == b"a.bin").unwrap() + 100);
    raw[at] ^= 0x10;
    fs::write(&z, raw).unwrap();
    know(&z, "pw");
    let e = extract(&z, &d.join("out"), |_| {}, |_| true).unwrap_err();
    assert!(e.contains("повреждены"), "{e}");
    assert!(!d.join("out/a.bin").exists());
    assert!(d.join("out/open.bin").is_file(), "what passed its own check stays");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn theirs_open_in_every_strength() {
    use zip::{AesMode, CompressionMethod, write::SimpleFileOptions};
    let d = tmp("theirs");
    let z = d.join("t.zip");
    let data = text(70_000);
    let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
    for (name, mode, method) in [("128.txt", AesMode::Aes128, CompressionMethod::Deflated), ("192.txt", AesMode::Aes192, CompressionMethod::Stored), ("256.txt", AesMode::Aes256, CompressionMethod::Deflated)] {
        w.start_file(name, SimpleFileOptions::default().compression_method(method).with_aes_encryption(mode, "geheim")).unwrap();
        w.write_all(&data).unwrap();
    }
    w.start_file("tiny.txt", SimpleFileOptions::default().with_aes_encryption(AesMode::Aes256, "other")).unwrap(); // small ones are AE-2 without a checksum
    w.write_all(b"hi").unwrap();
    w.finish().unwrap();
    know(&z, "geheim");
    know(&z, "other"); // one archive, two passwords
    extract(&z, &d.join("out"), |_| {}, |_| true).unwrap();
    for name in ["128.txt", "192.txt", "256.txt"] { assert!(fs::read(d.join("out").join(name)).unwrap() == data, "{name}"); }
    assert_eq!(fs::read(d.join("out/tiny.txt")).unwrap(), b"hi");
    let _ = fs::remove_dir_all(&d);
}

/// Made with Info-ZIP (`zip -P hunter2`), and one without a data descriptor, whose password is checked against the checksum.
#[test]
fn the_old_cipher_is_read_and_a_wrong_password_leaves_nothing() {
    let d = tmp("old");
    let (one, two) = (d.join("one.zip"), d.join("two.zip"));
    fs::write(&one, include_bytes!("testdata/zipcrypto.zip")).unwrap();
    fs::write(&two, include_bytes!("testdata/zipcrypto-crc.zip")).unwrap();
    for i in 0..600 { know(&one, &format!("wrong{i}")); } // some pass the one-byte test; each is dropped when the data comes out broken
    know(&one, "hunter2");
    know(&two, "hunter2");
    extract(&one, &d.join("a"), |_| {}, |_| true).unwrap();
    assert_eq!(fs::read(d.join("a/a.txt")).unwrap(), b"top secret ".repeat(32));
    assert_eq!(fs::read(d.join("a/s.bin")).unwrap(), b"x1");
    extract_some(&two, &["c.txt".into()], &d.join("b")).unwrap();
    assert_eq!(fs::read(d.join("b/c.txt")).unwrap(), b"plain checksum check");
    let three = d.join("three.zip");
    fs::copy(&one, &three).unwrap();
    for i in 0..600 { know(&three, &format!("wrong{i}")); }
    assert!(extract(&three, &d.join("c"), |_| {}, |_| true).is_err());
    assert_eq!(fs::read_dir(d.join("c")).unwrap().count(), 0);
    let _ = fs::remove_dir_all(&d);
}

/// The sizes an archive announces are the most it can write.
#[test]
fn an_entry_cannot_unpack_to_more_than_it_says() {
    let d = tmp("bomb");
    fs::write(d.join("zeros"), vec![0u8; 5_000_000]).unwrap();
    let mut w = Writer::new(vec![]);
    w.add_prepared(prepare("zeros".into(), &d.join("zeros")).unwrap()).unwrap();
    let mut raw = w.finish().unwrap();
    let cd = raw.windows(4).rposition(|p| p == [0x50, 0x4b, 1, 2]).unwrap();
    raw[cd + 24..cd + 28].copy_from_slice(&1000u32.to_le_bytes()); // the size in the directory
    let z = d.join("b.zip");
    fs::write(&z, raw).unwrap();
    let mut written = 0;
    let r = extract(&z, &d.join("out"), |_| {}, |n| { written += n; true });
    assert!(r.is_err() && written <= 1000 && !d.join("out/zeros").exists());
    let _ = fs::remove_dir_all(&d);
}

use super::*;
use std::io::Write;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rx-arc-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// One entry of a .tar as GNU tar writes it.
fn entry(name: &str, kind: u8, link: &str, data: &[u8]) -> Vec<u8> {
    let mut h = [0u8; 512];
    h[..name.len().min(100)].copy_from_slice(&name.as_bytes()[..name.len().min(100)]);
    h[100..108].copy_from_slice(b"0000644\0");
    h[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    h[136..148].copy_from_slice(format!("{:011o}\0", 1_600_000_000).as_bytes());
    h[156] = kind;
    h[157..157 + link.len()].copy_from_slice(link.as_bytes());
    h[257..265].copy_from_slice(b"ustar\x0000");
    seal(&mut h);
    let mut v = h.to_vec();
    v.extend_from_slice(data);
    v.resize(v.len().div_ceil(512) * 512, 0);
    v
}

fn seal(h: &mut [u8; 512]) {
    h[148..156].fill(b' ');
    let sum: u32 = h.iter().map(|&b| b as u32).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}

fn tar(entries: &[Vec<u8>]) -> Vec<u8> { let mut v = entries.concat(); v.resize(v.len() + 1024, 0); v }

fn sample() -> Vec<u8> {
    let long = format!("deep/{}/end.txt", "x".repeat(150));
    let pax = |s: &str| { let n = s.len() + 2; let n = n + (n + 2).to_string().len(); format!("{n} {s}\n") };
    let record = pax("path=ünï/tàr.txt");
    tar(&[
        entry("./dir/", b'5', "", b""),
        entry("./dir/a.txt", b'0', "", b"first"),
        entry("dir/big.bin", b'0', "", &vec![7; 70_000]),
        entry("dir/hard.txt", b'1', "dir/a.txt", b""),
        entry("dir/soft.txt", b'2', "/etc/passwd", b""),
        entry("././@LongLink", b'L', "", format!("{long}\0").as_bytes()),
        entry("cut", b'0', "", b"long"),
        entry("PaxHeaders/x", b'x', "", record.as_bytes()),
        entry("other", b'0', "", b"pax"),
        entry("empty", 0, "", b""),
        entry("dir/a.txt", b'0', "", b"second, longer"),
    ])
}

fn packed(raw: &[u8], pack: Pack) -> Vec<u8> {
    let half = raw.len() / 2;
    let parts = [&raw[..half], &raw[half..]]; // as parallel packers do: more than one part
    match pack {
        Pack::None => raw.to_vec(),
        Pack::Gz => parts.iter().flat_map(|p| { let mut w = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast()); w.write_all(p).unwrap(); w.finish().unwrap() }).collect(),
        Pack::Bz2 => parts.iter().flat_map(|p| { let mut w = bzip2::write::BzEncoder::new(vec![], bzip2::Compression::fast()); w.write_all(p).unwrap(); w.finish().unwrap() }).collect(),
        Pack::Xz => parts.iter().flat_map(|p| { let mut w = lzma_rust2::XzWriter::new(vec![], lzma_rust2::XzOptions::with_preset(1)).unwrap(); w.write_all(p).unwrap(); w.finish().unwrap() }).collect(),
        Pack::Zst => {
            let part = |p: &[u8]| ruzstd::encoding::compress_to_vec(p, ruzstd::encoding::CompressionLevel::Fastest);
            let note = [&[0x5A, 0x2A, 0x4D, 0x18, 3, 0, 0, 0][..], b"abc"].concat(); // a skippable frame
            [note.clone(), part(parts[0]), note.clone(), part(parts[1]), note].concat()
        }
    }
}

fn names(a: &Path, inner: &str) -> Vec<String> {
    list_dir(a, inner).unwrap().into_iter().map(|i| format!("{}{} {}", i.name, if i.dir { "/" } else { "" }, i.size)).collect()
}

#[test]
fn the_name_tells_the_kind() {
    let k = |n: &str| kind(Path::new(n));
    assert_eq!(k("a.ZIP"), Some(Kind::Zip));
    assert_eq!(k("photos.tar.gz"), Some(Kind::Tar(Pack::Gz)));
    assert_eq!(k("x.TBZ2"), Some(Kind::Tar(Pack::Bz2)));
    for n in ["a.gz", ".zip", "tar", "zip", "é.xz", "a.rar", ""] { assert_eq!(k(n), None, "{n}"); }
    assert_eq!(stem(Path::new(r"C:\x\photos.2024.tar.gz")), "photos.2024");
    assert_eq!(stem(Path::new("a.7z")), "a");
    assert_eq!(stem(Path::new("plain.txt")), "plain.txt");
}

#[test]
fn a_tar_is_browsed_and_unpacked_in_every_compression() {
    let raw = sample();
    for (pack, end) in [(Pack::None, "tar"), (Pack::Gz, "tar.gz"), (Pack::Bz2, "tbz2"), (Pack::Xz, "tar.xz"), (Pack::Zst, "tar.zst")] {
        let d = tmp(end);
        let a = d.join(format!("t.{end}"));
        fs::write(&a, packed(&raw, pack)).unwrap();
        assert_eq!(split(&a.join("dir").join("x")), Some((a.clone(), "dir/x".into())));
        assert_eq!(names(&a, ""), ["deep/ 4", "dir/ 70028", "empty 0", "ünï/ 3"], "{end}");
        assert_eq!(names(&a, "dir"), ["a.txt 14", "big.bin 70000", "hard.txt 14"], "{end}");
        assert!(list_dir(&a, "dir").unwrap()[0].time > 0 && slow(&a).is_none());
        let (mut total, out) = (0, d.join("out"));
        assert_eq!(extract(&a, &out, None, |t| total = t, |_| true), Ok(1), "{end}: one symbolic link stays behind");
        assert_eq!(total, 70_028 + 7);
        assert_eq!(fs::read(out.join("dir/a.txt")).unwrap(), b"second, longer"); // the later one counts
        assert_eq!(fs::read(out.join("dir/hard.txt")).unwrap(), b"second, longer");
        assert_eq!(fs::read(out.join("dir/big.bin")).unwrap(), vec![7; 70_000]);
        assert_eq!(fs::read(out.join("ünï/tàr.txt")).unwrap(), b"pax");
        assert_eq!(fs::metadata(out.join("dir/a.txt")).unwrap().modified().unwrap(), SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000));
        assert!(out.join("empty").is_file() && !out.join("dir/soft.txt").exists());
        let some = d.join("some");
        assert_eq!(extract(&a, &some, Some(&["dir/hard.txt".into(), "deep".into()]), |_| {}, |_| true), Ok(0));
        assert_eq!(fs::read(some.join("hard.txt")).unwrap(), b"second, longer");
        assert_eq!(fs::read_dir(&some).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&d);
    }
}

#[test]
fn a_name_that_leaves_the_folder_stops_the_unpacking_before_it_starts() {
    let d = tmp("slip");
    for (i, bad) in ["../evil.txt", "a/../../evil.txt", "C:/evil.txt", "a/C:/evil.txt", "good.txt:hidden", r"..\evil.txt"].into_iter().enumerate() {
        let a = d.join(format!("{i}.tar"));
        fs::write(&a, tar(&[entry("good.txt", b'0', "", b"ok"), entry(bad, b'0', "", b"evil")])).unwrap();
        assert_eq!(names(&a, ""), ["good.txt 2"], "{bad}");
        let out = d.join(format!("out{i}"));
        assert!(extract(&a, &out, None, |_| {}, |_| true).is_err(), "{bad}");
        assert!(!out.exists() && !d.join("evil.txt").exists());
    }
    // a link and a file "behind" it: the link is not made, so the file cannot go through it
    let a = d.join("link.tar");
    fs::write(&a, tar(&[entry("way", b'2', "../..", b""), entry("way/evil.txt", b'0', "", b"evil"), entry("x", b'1', "../secret", b"")])).unwrap();
    assert!(extract(&a, &d.join("out"), None, |_| {}, |_| true).is_err());
    let a = d.join("link2.tar");
    fs::write(&a, tar(&[entry("way", b'2', "../..", b""), entry("way/evil.txt", b'0', "", b"evil"), entry("/abs.txt", b'0', "", b"in")])).unwrap();
    assert_eq!(extract(&a, &d.join("out"), None, |_| {}, |_| true), Ok(1));
    assert!(d.join("out/way/evil.txt").is_file() && d.join("out/abs.txt").is_file() && !d.join("evil.txt").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn names_that_meet_in_windows_do_not_overwrite_each_other() {
    let d = tmp("meet");
    let a = d.join("t.tar");
    fs::write(&a, tar(&[entry("a.txt", b'0', "", b"1"), entry("A.TXT", b'0', "", b"2"), entry("q?", b'0', "", b"3"), entry("q*", b'0', "", b"4")])).unwrap();
    extract(&a, &d.join("out"), None, |_| {}, |_| true).unwrap();
    let mut found: Vec<_> = fs::read_dir(d.join("out")).unwrap().map(|e| fs::read(e.unwrap().path()).unwrap()).collect();
    found.sort();
    assert_eq!(found, [b"1", b"2", b"3", b"4"]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn damage_is_an_error_and_leaves_no_file() {
    let d = tmp("damage");
    let raw = sample();
    for (i, pack) in [Pack::None, Pack::Gz, Pack::Bz2, Pack::Xz, Pack::Zst].into_iter().enumerate() {
        let end = ["tar", "tgz", "tbz", "txz", "tzst"][i];
        let whole = packed(&raw, pack);
        let a = d.join(format!("cut.{end}"));
        fs::write(&a, &whole[..whole.len() * 2 / 5]).unwrap();
        assert!(list_dir(&a, "").is_err() && extract(&a, &d.join("o"), None, |_| {}, |_| true).is_err(), "{end}");
        let a = d.join(format!("noise.{end}"));
        fs::write(&a, vec![0x41; 5000]).unwrap();
        assert!(list_dir(&a, "").is_err(), "{end}");
        fs::write(&a, b"").unwrap();
        assert!(list_dir(&a, "").is_err(), "{end}");
    }
    // the file grew shorter after its list was read: the cached list must not be used
    let a = d.join("t.tar");
    fs::write(&a, &raw).unwrap();
    assert_eq!(names(&a, "").len(), 4);
    fs::write(&a, tar(&[entry("one", b'0', "", b"1")])).unwrap();
    assert_eq!(names(&a, ""), ["one 1"]);
    // a header that promises more than there is
    let mut lie = entry("huge", b'0', "", b"x");
    let mut h: [u8; 512] = lie[..512].try_into().unwrap();
    h[124..136].copy_from_slice(b"\x80\0\0\0\x7f\xff\xff\xff\xff\xff\xff\xff");
    seal(&mut h);
    lie[..512].copy_from_slice(&h);
    fs::write(&a, tar(&[lie, entry("two", b'0', "", b"2")])).unwrap(); // another size: the clock may not have moved since the write above
    assert!(list_dir(&a, "").is_err());
    assert!(!d.join("o").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_stop_ends_reading_and_unpacking() {
    let d = tmp("stop");
    let a = d.join("t.tar.gz");
    fs::write(&a, packed(&sample(), Pack::Gz)).unwrap();
    assert!(extract(&a, &d.join("o"), None, |_| {}, |_| false).is_err() && !d.join("o").exists());
    list_dir(&a, "").unwrap();
    let written = Cell::new(0);
    assert!(extract(&a, &d.join("o"), None, |_| {}, |n| { written.set(written.get() + n); written.get() < 65_536 }).is_err());
    assert!(!d.join("o/dir/big.bin").exists());
    static ERA: wm::Epoch = wm::Epoch::new();
    fs::write(&a, packed(&tar(&[entry("one", b'0', "", b"1")]), Pack::Gz)).unwrap();
    assert!(while_live(&ERA, ERA.bump().wrapping_add(1), || list_dir(&a, "").is_err()));
    assert_eq!(names(&a, ""), ["one 1"]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_7z_is_browsed_and_gives_single_files() {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
    let d = tmp("7z");
    for (solid, name) in [(false, "one.7z"), (true, "solid.7z")] {
        let a = d.join(name);
        let mut w = ArchiveWriter::create(&a).unwrap();
        w.push_archive_entry::<&[u8]>(ArchiveEntry::new_directory("dir"), None).unwrap();
        w.push_archive_entry::<&[u8]>(ArchiveEntry::new_file("dir/empty.txt"), None).unwrap();
        let data = [vec![1u8; 1000], vec![2; 2000], vec![3; 3000]];
        let files: Vec<_> = data.iter().enumerate().map(|(i, _)| ArchiveEntry::new_file(&format!("dir/{i}.bin"))).collect();
        if solid {
            w.push_archive_entries(files, data.iter().map(|b| sevenz_rust2::SourceReader::new(&b[..])).collect()).unwrap();
        } else {
            for (f, b) in files.into_iter().zip(&data) { w.push_archive_entry(f, Some(&b[..])).unwrap(); }
        }
        w.finish().unwrap();
        assert_eq!(names(&a, ""), ["dir/ 6000"]);
        assert_eq!(names(&a, "dir"), ["0.bin 1000", "1.bin 2000", "2.bin 3000", "empty.txt 0"]);
        let out = d.join(format!("{name}.out"));
        extract(&a, &out, Some(&["dir/1.bin".into(), "dir/empty.txt".into()]), |_| {}, |_| true).unwrap();
        assert_eq!(fs::read(out.join("1.bin")).unwrap(), data[1]);
        assert!(out.join("empty.txt").is_file() && fs::read_dir(&out).unwrap().count() == 2);
        extract(&a, &d.join(format!("{name}.all")), None, |_| {}, |_| true).unwrap();
        assert_eq!(fs::read(d.join(format!("{name}.all/dir/2.bin"))).unwrap(), data[2]);
        // damaged data must not be left as a file
        let mut raw = fs::read(&a).unwrap();
        for b in &mut raw[40..60] { *b ^= 0x55; }
        let bad = d.join(format!("bad-{name}"));
        fs::write(&bad, raw).unwrap();
        let out = d.join(format!("{name}.bad"));
        assert!(extract(&bad, &out, Some(&["dir/0.bin".into()]), |_| {}, |_| true).is_err());
        assert!(!out.join("0.bin").exists());
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn more_than_the_disk_has_is_refused_at_once() {
    let d = tmp("room");
    assert_eq!(room(&d, 1), Ok(()));
    assert!(room(&d, u64::MAX).is_err_and(|e| e.contains("Недостаточно места")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_folder_lists_what_is_only_a_path() {
    let mut b = index::Builder::default();
    for (i, n) in ["b/c/1", "b-", "b/2", "a"].iter().enumerate() { b.add(n, false, (10, 0), i as u64, true).unwrap(); }
    let ix = b.finish();
    let list = |d: &str| ix.list(d).into_iter().map(|i| (i.name, i.dir, i.size)).collect::<Vec<_>>();
    assert_eq!(list(""), [("a".into(), false, 10), ("b".into(), true, 20), ("b-".into(), false, 10)]);
    assert_eq!(list("b"), [("2".into(), false, 10), ("c".into(), true, 10)]);
    assert!(list("nothing").is_empty());
}

/// A .7z of locked blocks, one file each: (name, data, password, stored without compression).
fn locked(a: &Path, files: &[(&str, &[u8], &str, bool)]) {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod, encoder_options::AesEncoderOptions};
    let mut w = ArchiveWriter::create(a).unwrap();
    w.set_encrypt_header(false);
    for (name, data, password, stored) in files {
        let how = if *stored { EncoderMethod::COPY } else { EncoderMethod::LZMA2 };
        w.set_content_methods(vec![AesEncoderOptions::new((*password).into()).into(), EncoderConfiguration::new(how)]);
        w.push_archive_entry(ArchiveEntry::new_file(name), Some(*data)).unwrap();
    }
    w.finish().unwrap();
}

#[test]
fn a_locked_7z_takes_the_password_that_fits_and_leaves_no_broken_file() {
    use crate::zippass::know;
    let d = tmp("7zpass");
    let a = d.join("two.7z");
    let big = vec![9u8; 3_000_000]; // stored: only its checksum, past the first look, tells a wrong password
    locked(&a, &[("one", b"first", "pw1", false), ("stored", &big, "pw1", true), ("other", b"third", "pw2", false)]);
    assert_eq!(names(&a, ""), ["one 5", "other 5", "stored 3000000"]);
    know(&a, "nonsense");
    let e = extract(&a, &d.join("no"), None, |_| {}, |_| true).unwrap_err();
    assert!(e.contains("Нужен пароль"), "{e}");
    assert_eq!(fs::read_dir(d.join("no")).unwrap().count(), 0);
    assert!(extract(&a, &d.join("no"), Some(&["stored".into()]), |_| {}, |_| true).is_err());
    assert_eq!(fs::read_dir(d.join("no")).unwrap().count(), 0);
    for p in ["nonsense", "pw1", "pw2"] { know(&a, p); }
    extract(&a, &d.join("o"), None, |_| {}, |_| true).unwrap();
    assert!(fs::read(d.join("o/one")).unwrap() == b"first" && fs::read(d.join("o/stored")).unwrap() == big && fs::read(d.join("o/other")).unwrap() == b"third");
    assert!(fs::read_dir(d.join("o")).unwrap().count() == 3);
    // damaged after a file that came out right: said so, not asked for another password
    let mut raw = fs::read(&a).unwrap();
    raw[2_000_000] ^= 1;
    let b = d.join("bad.7z");
    fs::write(&b, raw).unwrap();
    know(&b, "pw1");
    assert!(extract(&b, &d.join("b"), None, |_| {}, |_| true).is_err());
    assert!(d.join("b/one").is_file() && !d.join("b/stored").exists());
    // a stop while a password is tried
    let c = d.join("c.7z");
    fs::copy(&a, &c).unwrap();
    know(&c, "pw1");
    list_dir(&c, "").unwrap();
    let left = Cell::new(3);
    let e = extract(&c, &d.join("c"), None, |_| {}, |_| { left.set(left.get() - 1); left.get() > 0 }).unwrap_err();
    assert!(e == "cancelled" || e.contains("cancelled"), "{e}");
    let _ = fs::remove_dir_all(&d);
}

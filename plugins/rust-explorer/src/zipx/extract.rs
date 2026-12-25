//! Taking files out of a ZIP.
use super::{crc32, crypt::{Body, Lock, Secret}, inflate::{bad, inflate}, plain_name, read::{Entry, central_directory, read_at, u16_at, u32_at}, times::{from_dos, set_mtime}, unused};
use crate::zippass;
use std::{fs, io::{self, BufWriter, Read, Seek, SeekFrom, Write}, path::{Component, Path, PathBuf}};

/// The path of an entry under `out`, or None for one that would land outside it (zip-slip) or has no name.
pub fn safe_path(out: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let mut p = out.to_path_buf();
    let mut any = false;
    for c in name.replace('\\', "/").split('/') {
        match c {
            "" | "." => continue,
            ".." => return Err(format!("{name}: {}", winrust_common::t!("Имя ведёт за пределы папки", "the name leads out of the folder", zh: "路径超出目标文件夹", tw: "路徑超出目的資料夾", ja: "パスが展開先の外を指しています", pt: "Caminho fora da pasta de destino", cs: "Cesta vede mimo cílovou složku", es: "La ruta sale de la carpeta de destino", de: "Pfad außerhalb des Zielordners", fr: "Chemin hors du dossier cible", tr: "Yol hedef klasörün dışında", ko: "대상 폴더를 벗어난 경로", uk: "Шлях виходить за межі теки"))),
            _ if Path::new(c).components().any(|k| !matches!(k, Component::Normal(_))) || c.contains(':') => return Err(format!("{name}: {}", winrust_common::t!("Неверное имя", "bad name", zh: "文件名无效", tw: "檔名無效", ja: "ファイル名が無効です", pt: "Nome inválido", cs: "Neplatný název", es: "Nombre no válido", de: "Ungültiger Name", fr: "Nom invalide", tr: "Geçersiz ad", ko: "잘못된 이름", uk: "Хибне ім’я"))),
            _ => {
                p.push(plain_name(c));
                any = true;
            }
        }
    }
    Ok(any.then_some(p))
}

/// Unpacks the archive into `out` (created) and gives files and folders their stored times. Stops at the first bad entry.
/// `total` is told the unpacked size of everything up front; `step` the bytes written in each step (false = stop, "cancelled").
pub fn extract(archive: &Path, out: &Path, total: impl FnOnce(u64), step: impl FnMut(u64) -> bool) -> Result<(), String> {
    extract_where(archive, out, |n| Some(n.to_string()), total, step)
}

/// Only the entries under the given archive paths (files or folders, '/' separated): each lands in `out` under its own name,
/// with the path above it cut off. Used to take a few things out of an archive that is browsed like a folder.
#[cfg(test)]
pub(super) fn extract_some(archive: &Path, names: &[String], out: &Path) -> Result<(), String> {
    extract_some_with(archive, names, out, |_| {}, |_| true)
}

/// `extract_some` with progress: `total` gets the unpacked size once, `step` every chunk (false cancels).
pub fn extract_some_with(archive: &Path, names: &[String], out: &Path, total: impl FnOnce(u64), step: impl FnMut(u64) -> bool) -> Result<(), String> {
    extract_where(archive, out, picker(names), total, step)
}

/// Where a chosen entry goes: its name without the path above the chosen thing; None = it was not chosen.
pub fn picker(names: &[String]) -> impl Fn(&str) -> Option<String> + '_ {
    let chosen: std::collections::HashSet<&str> = names.iter().map(|s| s.trim_matches('/')).collect();
    move |n: &str| {
        let n = n.replace('\\', "/");
        let n = n.trim_start_matches('/');
        let entry = n.trim_end_matches('/');
        // the entry itself or a folder above it was chosen: look up each of its prefixes
        let end = entry.match_indices('/').map(|(i, _)| i).chain([entry.len()]).find(|&end| chosen.contains(&entry[..end]))?;
        Some(n[entry[..end].rfind('/').map_or(0, |i| i + 1)..].to_string())
    }
}

fn extract_where(archive: &Path, out: &Path, pick: impl Fn(&str) -> Option<String>, total: impl FnOnce(u64), mut step: impl FnMut(u64) -> bool) -> Result<(), String> {
    let mut f = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut entries = vec![];
    central_directory(&mut f, |name, e| entries.push((name.into_owned(), e))).map_err(|e| e.to_string())?;
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let size = entries.iter().filter(|(name, _)| pick(name).is_some()).fold(0u64, |a, (_, e)| a.saturating_add(e.usize));
    crate::arc::room(out, size)?;
    total(size);
    let mut dirs = vec![];
    for (name, e) in entries {
        let Some(rel) = pick(&name) else { continue };
        let Some(path) = safe_path(out, &rel)? else { continue };
        if name.ends_with('/') || name.ends_with('\\') {
            fs::create_dir_all(&path).map_err(|x| format!("{name}: {x}"))?;
            dirs.push((path, from_dos(e.time)));
            continue;
        }
        if let Some(d) = path.parent() {
            fs::create_dir_all(d).map_err(|x| format!("{name}: {x}"))?;
        }
        let path = unused(path);
        let mut wrong = false; // the password passed the quick test and yet the data came out broken
        loop {
            match write_entry(&mut f, archive, (&name, &e), &path, wrong, &mut step) {
                Ok(()) => break,
                Err(x) => {
                    let _ = fs::remove_file(&path); // half a file, or one that failed its check, must not pass for the real one
                    match x {
                        Fail::Password => wrong = true, // ask again
                        Fail::Other(x) => return Err(x),
                    }
                }
            }
        }
    }
    for (p, t) in dirs.into_iter().rev().filter_map(|(p, t)| Some((p, t?))) {
        set_mtime(&p, t); // last and deepest first: writing into a folder changes its time
    }
    Ok(())
}

enum Fail { Password, Other(String) }
impl From<String> for Fail { fn from(e: String) -> Fail { Fail::Other(e) } }

/// Lets through what the archive says the file holds, not more: a bomb must not fill the disk past the announced size.
struct Capped<W> { w: W, left: u64 }

impl<W: Write> Write for Capped<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if b.len() as u64 > self.left { return Err(bad(damaged())); }
        let n = self.w.write(b)?;
        self.left -= n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> { self.w.flush() }
}

fn damaged() -> &'static str { winrust_common::t!("Данные повреждены (не совпадает контрольная сумма или размер)", "the data is damaged (checksum or size differs)", zh: "数据已损坏（校验和或大小不符）", tw: "資料已損毀（總和檢查碼或大小不符）", ja: "データが破損しています（チェックサムまたはサイズが不一致）", pt: "Dados danificados (soma de verificação ou tamanho incorreto)", cs: "Poškozená data (nesouhlasí kontrolní součet nebo velikost)", es: "Datos dañados (suma de comprobación o tamaño distinto)", de: "Daten beschädigt (Prüfsumme oder Größe weicht ab)", fr: "Données endommagées (somme de contrôle ou taille incorrecte)", tr: "Veri bozuk (sağlama toplamı veya boyut farklı)", ko: "데이터 손상(체크섬 또는 크기 불일치)", uk: "Дані пошкоджено (контрольна сума або розмір не збігається)") }

/// Unpacks one entry into the new file `path` and checks it.
fn write_entry(f: &mut fs::File, archive: &Path, (name, e): (&str, &Entry), path: &Path, wrong: bool, step: &mut dyn FnMut(u64) -> bool) -> Result<(), Fail> {
    let ctx = |x: io::Error| if x.kind() == io::ErrorKind::Interrupted { "cancelled".to_string() } else { format!("{name}: {x}") };
    let m = e.method;
    if !matches!(m, 0 | 8) || e.flags & 0x40 != 0 { // also 99, an AES kind of the future, and PKWARE's strong encryption
        return Err(format!("{name}: {}", winrust_common::tf!("Метод сжатия {m} не поддерживается", "compression method {m} is not supported", zh: "不支持压缩方法 {m}", tw: "不支援壓縮方法 {m}", ja: "圧縮方式 {m} はサポートされていません", pt: "Método de compressão {m} não aceito", cs: "Metoda komprese {m} není podporována", es: "Método de compresión {m} no admitido", de: "Kompressionsmethode {m} wird nicht unterstützt", fr: "Méthode de compression {m} non prise en charge", tr: "{m} sıkıştırma yöntemi desteklenmiyor", ko: "압축 방식 {m}은 지원되지 않습니다", uk: "Метод стиснення {m} не підтримується")).into());
    }
    let lh = read_at(f, e.offset, 30).map_err(ctx)?;
    if u32_at(&lh, 0) != 0x0403_4b50 {
        return Err(format!("{name}: {}", winrust_common::t!("Повреждён локальный заголовок", "broken local header", zh: "本地文件头已损坏", tw: "本機檔頭已損毀", ja: "ローカルヘッダーが破損しています", pt: "Cabeçalho local danificado", cs: "Poškozená místní hlavička", es: "Encabezado local dañado", de: "Lokaler Dateikopf beschädigt", fr: "En-tête local endommagé", tr: "Yerel başlık bozuk", ko: "로컬 헤더 손상", uk: "Пошкоджено локальний заголовок")).into());
    }
    let data = e.offset + 30 + u16_at(&lh, 26) as u64 + u16_at(&lh, 28) as u64;
    f.seek(SeekFrom::Start(data)).map_err(ctx)?;
    let (mut len, mut key, mut old) = (e.csize, None, None);
    if e.flags & 1 != 0 || e.aes.is_some() {
        // the old cipher checks a password against the last byte before the data: of the checksum, or of the time when that was not known yet
        let check = if e.flags & 8 != 0 { (e.time.0 >> 8) as u8 } else { (e.crc >> 24) as u8 };
        let (lock, around) = Lock::read(f, e.aes, check).map_err(ctx)?;
        len = len.checked_sub(around).ok_or_else(|| format!("{name}: {}", damaged()))?;
        let mut opened = None;
        let secret = zippass::find(archive, name, wrong, |s: &Secret| { opened = lock.open(s); opened.is_some() })?;
        key = opened;
        if e.aes.is_none() { old = Some(secret); }
    }
    let mut w = Capped { w: BufWriter::with_capacity(1 << 20, fs::File::create(path).map_err(ctx)?), left: e.usize };
    let mut src = Body::new(io::BufReader::with_capacity(1 << 16, &mut *f), len, key);
    let result = match e.method {
        0 => copy(&mut src, &mut w, step),
        _ => inflate(&mut src, &mut w, step),
    };
    // with the old cipher this is the first sure sign of a wrong password; a stop by the user or a full disk is neither
    let mut broken = |x: String| match old.take() { Some(s) => { zippass::forget(archive, &s); Fail::Password } None => Fail::Other(x) };
    let (crc, size) = match result {
        Ok(r) => r,
        Err(x) if matches!(x.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) => return Err(broken(ctx(x))),
        Err(x) => return Err(ctx(x).into()),
    };
    let authentic = src.finish().map_err(ctx)?;
    let checked = e.aes.is_some_and(|a| !a.checksum) || crc == e.crc; // AE-2 stores no checksum: the authentication code is better
    if !authentic || !checked || size != e.usize { return Err(broken(format!("{name}: {}", damaged()))); }
    let file = w.w.into_inner().map_err(|x| ctx(x.into_error()))?;
    if let Some(t) = from_dos(e.time) {
        let _ = file.set_modified(t);
    }
    Ok(())
}

/// A stored file: its checksum and size, as `inflate` gives them.
fn copy(src: &mut dyn Read, w: &mut dyn Write, step: &mut dyn FnMut(u64) -> bool) -> io::Result<(u32, u64)> {
    let (mut crc, mut n, mut buf) = (0u32, 0u64, vec![0u8; 1 << 16]);
    loop {
        let k = src.read(&mut buf)?;
        if k == 0 { return Ok((crc, n)); }
        crc = crc32(crc, &buf[..k]);
        n += k as u64;
        w.write_all(&buf[..k])?;
        if !step(k as u64) { return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled")); }
    }
}

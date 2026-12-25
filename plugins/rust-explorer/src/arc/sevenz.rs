//! 7z through sevenz-rust2.
use super::{index::{Builder, Index, Plan}, streams::MEM_KB, unpack::{Step, Watched, save}};
use sevenz_rust2::{Archive, BlockDecoder, Error, Password};
use std::{fs::File, path::Path};

fn encrypted() -> String { winrust_common::t!("7z с паролем не поддерживается", "7z archives with a password are not supported", ja: "パスワード付きの 7z はサポートされていません", pt: "arquivos 7z com senha não são aceitos", zh: "不支持加密的 7z 文件", es: "los archivos 7z con contraseña no se admiten", de: "7z-Archive mit Passwort werden nicht unterstützt", fr: "les archives 7z protégées par mot de passe ne sont pas prises en charge", tr: "parolalı 7z arşivleri desteklenmiyor", tw: "不支援加密的 7z 檔案", uk: "7z з паролем не підтримується").into() }

fn text(e: Error) -> String {
    match e {
        Error::PasswordRequired => encrypted(),
        Error::UnsupportedCompressionMethod(m) if m.contains("AES") => encrypted(),
        e => e.to_string(),
    }
}

fn open<'a>(archive: &Path, step: Step<'a>) -> Result<(Archive, Watched<'a, File>), String> {
    let mut f = Watched { r: File::open(archive).map_err(|e| e.to_string())?, step };
    let a = Archive::read_with_memory_limit(&mut f, &Password::empty(), MEM_KB as usize).map_err(text)?;
    if (0..a.files.len()).any(|i| a.is_file_encrypted(i)) { return Err(encrypted()); }
    Ok((a, f))
}

/// A symbolic link or a junction, as Windows and as Unix programs mark them: its data is a path, not a file.
fn is_link(attributes: u32) -> bool { attributes & 0x400 != 0 || (attributes & 0x8000 != 0 && attributes >> 28 == 0xA) }

pub(super) fn index(archive: &Path, step: Step) -> Result<Index, String> {
    let (a, _) = open(archive, step)?;
    let mut b = Builder::default();
    for (i, f) in a.files.iter().enumerate().filter(|(_, f)| !f.is_anti_item()) {
        if is_link(f.windows_attributes()) { b.leave_out(f.name())?; continue; }
        b.add(f.name(), f.is_directory(), (f.size(), u64::from(f.last_modified_date())), i as u64, true)?;
    }
    Ok(b.finish())
}

pub(super) fn extract(archive: &Path, plan: &mut Plan, step: Step) -> Result<(), String> {
    let (a, mut f) = open(archive, step)?;
    let (password, threads) = (Password::empty(), std::thread::available_parallelism().map_or(1, |n| n.get() as u32));
    for block in 0..a.blocks.len() {
        let first = a.stream_map.block_first_file_index[block];
        let decoder = BlockDecoder::new_with_memory_limit(threads, MEM_KB as usize, block, &a, &password, &mut f);
        // a block is one stream: nothing after its last wanted file has to be unpacked, and no block without one
        let Some(last) = (first..first + decoder.entry_count()).rev().find(|&i| plan.files.contains_key(&(i as u64)) && a.files[i].has_stream()) else { continue };
        let (mut at, mut failed) = (first, None);
        let r = decoder.for_each_entries(&mut |_, data| {
            let i = at;
            at += 1;
            if i > last { return Ok(false); }
            if !a.files[i].has_stream() { return Ok(true); }
            if let Some(dests) = plan.files.remove(&(i as u64)) {
                if let Err(e) = save(data, &dests, step) { failed = Some(e); return Err(Error::Other("stopped".into())); }
            }
            Ok(true)
        });
        if let Some(e) = failed { return Err(e); }
        r.map_err(text)?;
    }
    // files without data are in no block
    let empty: Vec<u64> = plan.files.keys().copied().filter(|&i| a.files.get(i as usize).is_some_and(|f| !f.has_stream())).collect();
    for i in empty { if let Some(dests) = plan.files.remove(&i) { save(&mut std::io::empty(), &dests, step)?; } }
    Ok(())
}

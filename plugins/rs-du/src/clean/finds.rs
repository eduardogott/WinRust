//! What has to be looked for on the drive: build folders of idle projects, old downloads and big forgotten files.
use super::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, FOLDERID_Profile};
use winrust_common::folders::known;

/// Project build dirs: target next to Cargo.toml, node_modules next to package.json (outermost only, never inside apps).
pub(super) fn projects(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char) -> Vec<(PathBuf, u64)> {
    let is_cand = |r: &Rec| r.dir && (r.name.eq_ignore_ascii_case("target") || r.name.eq_ignore_ascii_case("node_modules"));
    let parents: HashSet<u32> = recs.values().filter(|r| is_cand(r)).map(|r| r.parent).collect();
    let marks: HashSet<(u32, String)> = recs.values().filter(|r| !r.dir && parents.contains(&r.parent) && (r.name.eq_ignore_ascii_case("Cargo.toml") || r.name.eq_ignore_ascii_case("package.json"))).map(|r| (r.parent, r.name.to_ascii_lowercase())).collect();
    let ok = |r: &Rec| marks.contains(&(r.parent, if r.name.eq_ignore_ascii_case("target") { "cargo.toml" } else { "package.json" }.into()));
    let cands: HashSet<u32> = recs.iter().filter(|(_, r)| is_cand(r) && ok(r)).map(|(&i, _)| i).collect();
    let mut out = vec![];
    for &id in &cands {
        let (mut p, mut nested) = (recs[&id].parent, false);
        for _ in 0..128 { if cands.contains(&p) { nested = true; break; }
            if p == ROOT { break; } p = match recs.get(&p) { Some(x) => x.parent, None => break }; }
        if nested { continue; }
        let path = path_of(recs, id, drive).0;
        // installed apps ship their own node_modules (VS Code, Discord, Node, Unity...): deleting those breaks them
        let low = path.to_lowercase();
        if low.contains("\\appdata\\") || low[3..].starts_with("program files") || low[3..].starts_with("windows") { continue; }
        let p = PathBuf::from(path);
        if !idle(&p, 30) { continue; } // still being built or installed into: somebody is working here
        out.push((p, tot.get(&id).copied().unwrap_or(0)));
    }
    out
}

/// Old installers and archives lying in Downloads (top level only).
pub(super) fn old_downloads() -> Option<Item> {
    const EXT: [&str; 7] = ["exe", "msi", "msix", "iso", "zip", "rar", "7z"];
    let dl = known(&FOLDERID_Downloads)?;
    let paths: Vec<PathBuf> = fs::read_dir(&dl).ok()?.flatten().filter(|e| {
        let p = e.path();
        e.metadata().is_ok_and(|m| m.is_file() && quiet_for(&m, 90)) && p.extension().is_some_and(|x| EXT.contains(&x.to_string_lossy().to_lowercase().as_str()))
    }).map(|e| e.path()).collect();
    Some(Item { undo: true, ..Item::new(Risk::Ask, How::Remove, tf!("Старые установщики и архивы в «Загрузках» ({} шт., старше 90 дней)", "Old installers and archives in Downloads ({} items, older than 90 days)", ja: "ダウンロード フォルダー内の古いインストーラーとアーカイブ ({} 個、90 日以上前)", pt: "Instaladores e arquivos antigos em Downloads ({} itens, com mais de 90 dias)", zh: "下载文件夹中的旧安装程序和压缩包（{} 项，超过 90 天）", es: "Instaladores y archivos comprimidos viejos en Descargas ({} elementos, de más de 90 días)", de: "Alte Installationsprogramme und Archive in Downloads ({} Elemente, älter als 90 Tage)", fr: "Anciens installeurs et archives dans Téléchargements ({} éléments datant de plus de 90 jours)", tr: "İndirilenler'deki eski kurucular ve arşivler ({} öğe, 90 günden eski)", tw: "「下載」資料夾中的舊安裝程式與壓縮檔（{} 個項目，超過 90 天）", uk: "Старі інсталятори й архіви в теці «Завантаження» ({} шт., старші за 90 днів)", paths.len()),
        t!("Скорее всего, программы уже установлены.", "Most likely the programs are already installed.", ja: "おそらくそのプログラムはすでにインストール済みです。", pt: "Provavelmente os programas já estão instalados.", zh: "程序很可能已经安装。", es: "Lo más probable es que esos programas ya estén instalados.", de: "Die Programme sind höchstwahrscheinlich bereits installiert.", fr: "Les programmes sont probablement déjà installés.", tr: "Programlar büyük olasılıkla zaten yüklü.", tw: "這些程式多半已經安裝完成。", uk: "Найімовірніше, програми вже встановлено."), paths) })
}

/// Is this file inside the user's profile? Both in lower case, `profile` with its closing backslash; the drive letter does not count.
pub(super) fn in_profile(path: &str, profile: &str) -> bool {
    path.get(3..).zip(profile.get(3..)).is_some_and(|(p, me)| p.starts_with(me))
}

/// Biggest forgotten videos/archives/installers in the user's own folders (not cloud folders, not AppData).
pub(super) fn big_old(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char, skip: &[PathBuf]) -> Vec<Item> {
    const EXT: [&str; 10] = ["mp4", "mkv", "avi", "mov", "iso", "zip", "rar", "7z", "exe", "msi"];
    let Some(me) = known(&FOLDERID_Profile).map(|h| h.to_string_lossy().to_lowercase() + "\\") else { return vec![] };
    const NO: [&str; 6] = ["\\appdata\\", "\\programdata\\", "onedrive", "google drive", "dropbox", "yandex"];
    let mut c: Vec<(u64, u32)> = recs.iter()
        .filter(|(id, r)| !r.dir && tot.get(*id).is_some_and(|&s| s >= 1 << 30) && r.name.rsplit_once('.').is_some_and(|(_, e)| EXT.contains(&e.to_lowercase().as_str())))
        .map(|(&id, _)| (tot[&id], id)).collect();
    c.sort_by_key(|&(s, _)| Reverse(s));
    let note = if records_access(winrust_common::reg::get_dword(r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem", "NtfsDisableLastAccessUpdate")) {
        t!("Большой файл, который давно не открывали.", "A large file that has not been opened for a long time.", ja: "長期間開かれていない大きなファイルです。", pt: "Um arquivo grande que não é aberto há muito tempo.", zh: "很久没有打开过的大文件。", es: "Un archivo grande que no se abre desde hace mucho.", de: "Eine große Datei, die lange nicht geöffnet wurde.", fr: "Fichier volumineux qui n’a pas été ouvert depuis longtemps.", tr: "Uzun süredir açılmamış büyük bir dosya.", tw: "很久沒有開啟過的大型檔案。", uk: "Великий файл, який давно не відкривали.")
    } else {
        t!("Большой файл, который давно не менялся. Открывали ли его, неизвестно: Windows не записывает время доступа.", "A large file that has not changed for a long time. Whether it was opened is unknown: Windows does not record access times here.", ja: "長期間変更されていない大きなファイルです。Windows がアクセス日時を記録していないため、開かれたかどうかは不明です。", pt: "Um arquivo grande que não muda há muito tempo. Não dá para saber se foi aberto: o Windows não registra a hora de acesso aqui.", zh: "很久没有更改过的大文件。是否打开过未知：Windows 未记录访问时间。", es: "Un archivo grande que no cambia desde hace mucho. No se sabe si se abrió: Windows no registra aquí la hora de acceso.", de: "Eine große Datei, die lange nicht geändert wurde. Ob sie geöffnet wurde, ist unbekannt: Windows zeichnet hier keine Zugriffszeiten auf.", fr: "Fichier volumineux qui n’a pas changé depuis longtemps. Impossible de savoir s’il a été ouvert : Windows n’enregistre pas les dates d’accès ici.", tr: "Uzun süredir değişmemiş büyük bir dosya. Açılıp açılmadığı bilinmiyor: Windows burada erişim zamanını kaydetmiyor.", tw: "很久沒有變更過的大型檔案。是否開啟過不得而知：Windows 未記錄存取時間。", uk: "Великий файл, який давно не змінювався. Чи відкривали його, невідомо: Windows не записує час доступу.")
    };
    let mut out = vec![];
    for (s, id) in c {
        let p = PathBuf::from(path_of(recs, id, drive).0);
        let low = p.to_string_lossy().to_lowercase();
        if !in_profile(&low, &me) || NO.iter().any(|k| low.contains(k)) || skip.contains(&p) || !p.metadata().is_ok_and(|m| quiet_for(&m, 180)) { continue; }
        out.push(Item { undo: true, bytes: s, ..Item::new(Risk::Ask, How::Remove, p.to_string_lossy().into(), note, vec![p]) });
        if out.len() == 15 { break; }
    }
    out
}

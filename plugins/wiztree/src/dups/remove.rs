//! Deletes the ticked copies to the Recycle Bin, on a thread of its own. The list may be old by now, so nothing in it is
//! believed: a copy that stays is opened first so that nobody can change or delete it, every other one is compared with it
//! byte by byte right before it goes, and the same rules as for any other deletion apply (`guard.rs` in winrust-common, `trash.rs`).
use super::keep::Plan;
use crate::{edit::Fate, trash::{self, Job, other_account, say, still_there, to_bin, too_long}};
use std::fs;
use winrust_common::{guard::{self, Places}, disk::{reader::{self, Key}, same::{Copy, Progress}}, mft::{human, is_ntfs}, t, tf};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL};

/// Paths a message names; more would not fit on the screen.
const NAMED: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Why { NoKept, Changed, Refused, Failed }

#[derive(Default)]
pub(crate) struct Report { pub(crate) gone: Vec<(u32, Fate)>, pub(crate) bytes: u64, pub(crate) left: Vec<(String, Why)>, pub(crate) stopped: bool }

impl Why {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Why::NoKept => t!("копия, которая должна остаться, изменилась, исчезла или занята программой", "the copy that was to stay changed, is gone or is in use", pt: "a cópia que deveria ficar mudou, sumiu ou está em uso", es: "la copia que debía quedarse cambió, ya no está o está en uso", de: "die Kopie, die bleiben sollte, wurde geändert, ist weg oder wird benutzt", fr: "la copie à conserver a changé, a disparu ou est utilisée", tw: "要保留的複本已變更、已不存在或正在使用中", uk: "копія, що мала залишитися, змінилася, зникла або зайнята програмою"),
            Why::Changed => t!("файл изменился, исчез или уже не одинаков", "the file changed, is gone or is no longer identical", pt: "o arquivo mudou, sumiu ou não é mais idêntico", es: "el archivo cambió, ya no está o ya no es idéntico", de: "die Datei wurde geändert, ist weg oder nicht mehr gleich", fr: "le fichier a changé, a disparu ou n’est plus identique", tw: "檔案已變更、已不存在或不再相同", uk: "файл змінився, зник або вже не однаковий"),
            Why::Refused => t!("этот файл здесь удалять нельзя", "this file cannot be deleted here", pt: "este arquivo não pode ser excluído aqui", es: "este archivo no se puede eliminar aquí", de: "diese Datei kann hier nicht gelöscht werden", fr: "ce fichier ne peut pas être supprimé ici", tw: "無法在此刪除這個檔案", uk: "цей файл тут видаляти не можна"),
            Why::Failed => t!("Windows не удалила файл", "Windows did not delete the file", pt: "o Windows não excluiu o arquivo", es: "Windows no eliminó el archivo", de: "Windows hat die Datei nicht gelöscht", fr: "Windows n’a pas supprimé le fichier", tw: "Windows 未刪除該檔案", uk: "Windows не видалила файл"),
        }
    }
}

/// Opens the copy that stays; None when it is not the file that was compared, or not in its real folder any more. While it is
/// open nobody can write to it, move it or delete it.
fn hold(c: &Copy, size: u64, ntfs: bool) -> Option<(fs::File, Key)> {
    let (f, s) = reader::open(&c.path, true).ok()?;
    ((s.key, s.size) == (c.seen.key, size) && still_there(&c.path, c.id, ntfs).is_some()).then_some((f, s.key))
}

/// The file reference of a copy that is still byte for byte the one that stays. Err(None): stopped.
fn verify(c: &Copy, size: u64, ntfs: bool, kept: &mut (fs::File, Key), p: &Progress) -> Result<u64, Option<Why>> {
    use std::{io::{Seek, SeekFrom}, sync::atomic::Ordering::Relaxed};
    let (mut f, s) = reader::open(&c.path, false).map_err(|_| Some(Why::Changed))?;
    // the same key: another name of the very file that stays
    if s.size != size || s.key != c.seen.key || s.key == kept.1 { return Err(Some(Why::Changed)); }
    kept.0.seek(SeekFrom::Start(0)).map_err(|_| Some(Why::NoKept))?;
    match reader::identical(&mut f, &mut kept.0, size, &p.stop, |n| { p.done.fetch_add(n, Relaxed); }) {
        Ok(Some(true)) => {}
        Ok(None) => return Err(None),
        _ => return Err(Some(Why::Changed)),
    }
    let now = reader::seen(&f).filter(|n| (n.size, n.modified) == (s.size, s.modified));
    match (now, still_there(&c.path, c.id, ntfs)) { (Some(_), Some((index, _))) => Ok(index), _ => Err(Some(Why::Changed)) }
}

/// `bin` deletes one file: (where it is now, whether to go on). Tests bring their own.
pub(crate) fn run(plans: &[Plan], ntfs: bool, places: &Places, p: &Progress, mut bin: impl FnMut(&Copy, u64, u64) -> (Option<Fate>, bool)) -> Report {
    let mut r = Report::default();
    p.begin(true, plans.iter().map(|g| g.size.saturating_mul(g.drop.len() as u64)).fold(0, u64::saturating_add));
    for g in plans {
        if p.stopped() { r.stopped = true; break; }
        // held until the whole group is done
        let Some(mut kept) = g.keep.iter().find_map(|c| hold(c, g.size, ntfs)) else {
            r.left.extend(g.drop.iter().map(|c| (c.path.clone(), Why::NoKept)));
            continue;
        };
        for c in &g.drop {
            if guard::refusal(&c.path, places).is_some() || too_long(&c.path) { r.left.push((c.path.clone(), Why::Refused)); continue; }
            match verify(c, g.size, ntfs, &mut kept, p) {
                Ok(index) => {
                    let (fate, on) = bin(c, g.size, index);
                    match fate {
                        Some(f) => { r.gone.push((c.id, f)); r.bytes = r.bytes.saturating_add(g.size); }
                        None if on => r.left.push((c.path.clone(), Why::Failed)),
                        None => {}
                    }
                    if !on { r.stopped = true; return r; }
                }
                Err(Some(why)) => r.left.push((c.path.clone(), why)),
                Err(None) => { r.stopped = true; return r; }
            }
        }
    }
    r
}

fn question(files: usize, bytes: u64, other: bool) -> String {
    let mut s = tf!("Отмечено файлов: {0}, {1}.\n\nИх переместят в корзину. В каждой группе одна копия остаётся: перед удалением её сверят с каждым файлом байт за байтом. Место освободится, когда вы очистите корзину.", "Files ticked: {0}, {1}.\n\nThey go to the Recycle Bin. One copy of every group stays: it is compared with each file byte by byte right before that file is deleted. The space is freed when you empty the bin.", pt: "Arquivos marcados: {0}, {1}.\n\nEles vão para a Lixeira. Uma cópia de cada grupo fica: ela é comparada byte a byte com cada arquivo logo antes de excluí-lo. O espaço é liberado quando você esvaziar a Lixeira.", es: "Archivos marcados: {0}, {1}.\n\nIrán a la Papelera. Una copia de cada grupo se queda: se compara byte a byte con cada archivo justo antes de eliminarlo. El espacio se libera al vaciar la Papelera.", de: "Markierte Dateien: {0}, {1}.\n\nSie kommen in den Papierkorb. Eine Kopie jeder Gruppe bleibt: Sie wird direkt vor dem Löschen Byte für Byte mit jeder Datei verglichen. Der Platz wird frei, wenn Sie den Papierkorb leeren.", fr: "Fichiers cochés : {0}, {1}.\n\nIls iront dans la Corbeille. Une copie de chaque groupe reste : elle est comparée octet par octet à chaque fichier juste avant sa suppression. L’espace est libéré quand vous videz la Corbeille.", tw: "已勾選檔案：{0}，{1}。\n\n它們會移至資源回收筒。每個群組都會保留一份複本：刪除每個檔案之前，會先逐位元組與該複本比對。清空資源回收筒後才會釋放空間。", uk: "Позначено файлів: {0}, {1}.\n\nЇх буде переміщено до кошика. У кожній групі одна копія залишається: перед видаленням її звірять із кожним файлом байт за байтом. Місце звільниться, коли ви очистите кошик.", files, human(bytes));
    if other {
        s += "\n\n";
        s += trash::other_text();
    }
    s
}

/// What stayed though it was ticked, and why.
fn failures(left: &[(String, Why)]) -> String {
    let mut s = tf!("Не удалено файлов: {}", "Files not deleted: {}", pt: "Arquivos não excluídos: {}", es: "Archivos no eliminados: {}", de: "Nicht gelöschte Dateien: {}", fr: "Fichiers non supprimés : {}", tw: "未刪除的檔案：{}", uk: "Не видалено файлів: {}", left.len());
    for (path, why) in left.iter().take(NAMED) { s += &format!("\n\n{path}\n{}", why.text()); }
    if left.len() > NAMED { s += &format!("\n\n… +{}", left.len() - NAMED); }
    s
}

/// Asks, deletes and says what went wrong. None: the user said no.
pub(crate) fn delete(hwnd: isize, drive: char, plans: &[Plan], p: &Progress) -> Option<Report> {
    let (files, bytes) = plans.iter().fold((0, 0u64), |(n, b), g| (n + g.drop.len(), b.saturating_add(g.size.saturating_mul(g.drop.len() as u64))));
    if say(hwnd, &question(files, bytes, other_account()), MB_OKCANCEL | MB_DEFBUTTON2) != IDOK { return None; }
    let ntfs = is_ntfs(drive) == Some(true);
    let r = run(plans, ntfs, &guard::places(), p, |c, size, index| {
        let (fate, ok, aborted) = to_bin(&Job { hwnd, drive, id: c.id, path: c.path.clone(), size, files: 1, dir: false }, ntfs, index);
        // "no" to Windows' question about a file that is too big for the bin: not one question for each of a thousand
        (fate, !(ok && aborted))
    });
    if !r.left.is_empty() { say(hwnd, &failures(&r.left), 0); }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;
    use winrust_common::disk::same::{Candidate, find, same_size};

    /// Three identical files a, b, c; b and c are to go.
    fn files(name: &str) -> (std::path::PathBuf, Vec<Plan>) {
        let d = std::env::temp_dir().canonicalize().unwrap();
        let d = std::path::PathBuf::from(d.to_string_lossy().trim_start_matches(r"\\?\")).join(format!("wiztree-dups-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let v = ["a", "b", "c"].iter().zip(1..).map(|(n, id)| { fs::write(d.join(n), "same").unwrap(); (4, Candidate { id, path: d.join(n).to_str().unwrap().into() }) });
        let mut g = find(same_size(v, 1), &Progress::default()).groups;
        let mut keep = g.remove(0).copies;
        let drop = keep.split_off(1);
        (d, vec![Plan { size: 4, keep, drop }])
    }

    fn go(plans: &[Plan], p: &Progress) -> (Vec<u32>, Vec<Why>, bool) {
        let r = run(plans, false, &Places::default(), p, |c, size, index| {
            assert!(size == 4 && index != 0);
            assert!(fs::remove_file(&plans[0].keep[0].path).is_err() || plans[0].keep.len() > 1, "the kept one is held");
            fs::remove_file(&c.path).unwrap();
            (Some(Fate::Gone), true)
        });
        (r.gone.iter().map(|g| g.0).collect(), r.left.iter().map(|l| l.1).collect(), r.stopped)
    }

    #[test]
    fn identical_copies_go_and_one_stays() {
        let (d, plans) = files("all");
        assert_eq!(go(&plans, &Progress::default()), (vec![2, 3], vec![], false));
        assert_eq!(fs::read_to_string(d.join("a")).unwrap(), "same");
        assert_eq!(go(&plans, &Progress::default()), (vec![], vec![Why::Changed; 2], false), "they are gone already");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn nothing_goes_when_the_kept_copy_is_not_what_it_was() {
        let (d, plans) = files("kept");
        fs::write(d.join("a"), "SAME").unwrap(); // the same size and file, other bytes
        assert_eq!(go(&plans, &Progress::default()), (vec![], vec![Why::Changed; 2], false));
        fs::remove_file(d.join("a")).unwrap();
        assert_eq!(go(&plans, &Progress::default()), (vec![], vec![Why::NoKept; 2], false));
        assert!(d.join("b").exists() && d.join("c").exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_changed_or_replaced_copy_stays() {
        let (d, plans) = files("changed");
        fs::write(d.join("b"), "sane").unwrap();
        assert_eq!(go(&plans, &Progress::default()), (vec![3], vec![Why::Changed], false));
        fs::remove_dir_all(&d).unwrap();
        let (d, plans) = files("linked");
        fs::remove_file(d.join("b")).unwrap();
        if fs::hard_link(d.join("a"), d.join("b")).is_ok() { // now another name of the one that stays
            assert_eq!(go(&plans, &Progress::default()).1, [Why::Changed]);
            assert!(d.join("b").exists());
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn protected_folders_and_a_stop_are_respected() {
        let (d, plans) = files("protect");
        let r = run(&plans, false, &Places { windows: vec![d.to_str().unwrap().into()], ..Default::default() }, &Progress::default(), |_, _, _| unreachable!());
        assert_eq!(r.left.iter().map(|l| l.1).collect::<Vec<_>>(), [Why::Refused; 2]);
        let p = Progress::default();
        p.stop.store(true, Relaxed);
        assert_eq!(go(&plans, &p), (vec![], vec![], true));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_failure_is_named() {
        let many: Vec<_> = (0..20).map(|n| (format!(r"C:\{n}"), Why::Failed)).collect();
        let s = failures(&many);
        assert!(s.contains("20") && s.contains(r"C:\7") && !s.contains(r"C:\8") && s.ends_with("+12"), "{s}");
        assert!(question(3, 5 << 30, true).len() > question(3, 5 << 30, false).len());
    }
}

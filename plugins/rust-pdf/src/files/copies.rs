//! Other files made of the open one: smaller, with a password, some of its pages, or many files.
use super::{ask_path, complain, saved, saving, stem, write_to};
use crate::busy::{self, Tell};
use crate::{menus, state::*};
use pdf_core::Failure;
use pdf_core::write::{self, Level, Options, Sheet, free_name, replace};
use std::path::Path;
use winrust_common::{t, tf};
use winrust_gui::gui::*;

fn size(n: usize) -> String {
    if n < 1 << 20 { format!("{} KB", n.div_ceil(1024)) } else { format!("{:.1} MB", n as f64 / 1048576.0) }
}

pub fn smaller() {
    let names = [
        t!("Немного меньше, для печати", "A little smaller, for printing", ja: "少し小さく (印刷用)", pt: "Um pouco menor, para impressão", zh: "稍小，适合打印", es: "Un poco más pequeño, para imprimir", de: "Etwas kleiner, zum Drucken", fr: "Un peu plus léger, pour l’impression", tr: "Biraz daha küçük, baskı için", tw: "稍小，適合列印", uk: "Трохи менше, для друку", ko: "조금 작게(인쇄용)"),
        t!("Меньше, для экрана и почты", "Smaller, for the screen and mail", ja: "小さく (画面・メール用)", pt: "Menor, para tela e e-mail", zh: "较小，适合屏幕和邮件", es: "Más pequeño, para pantalla y correo", de: "Kleiner, für Bildschirm und E-Mail", fr: "Plus léger, pour l’écran et le courriel", tr: "Daha küçük, ekran ve e-posta için", tw: "較小，適合螢幕和郵件", uk: "Менше, для екрана й пошти", ko: "작게(화면 및 메일용)"),
        t!("Как можно меньше", "As small as possible", ja: "できるだけ小さく", pt: "O menor possível", zh: "尽可能小", es: "Lo más pequeño posible", de: "So klein wie möglich", fr: "Le plus léger possible", tr: "Olabildiğince küçük", tw: "儘可能小", uk: "Якомога менше", ko: "최대한 작게"),
        t!("Как можно меньше и без цвета", "As small as possible, without colour", ja: "できるだけ小さく、白黒で", pt: "O menor possível e sem cor", zh: "尽可能小且无彩色", es: "Lo más pequeño posible y sin color", de: "So klein wie möglich, ohne Farbe", fr: "Le plus léger possible, sans couleur", tr: "Olabildiğince küçük, renksiz", tw: "儘可能小且無色彩", uk: "Якомога менше й без кольору", ko: "최대한 작게, 흑백으로"),
    ];
    let Some(i) = menus::choose(&names) else { return };
    let level = [Level::Light, Level::Medium, Level::Strong, Level::Strong][i];
    let name = format!("{} ({})", stem().1, t!("меньше", "smaller", ja: "軽量", pt: "menor", zh: "较小", es: "pequeño", de: "kleiner", fr: "léger", tr: "küçük", tw: "較小", uk: "менше", ko: "작게"));
    let Some(path) = ask_path(&name) else { return };
    let Some((pages, Some(main), password)) = with(|a| (a.doc.now(), a.doc.base(), a.password.clone())) else { return };
    let to = path.clone();
    busy::run(saving(), move |_: &Tell<()>| {
        let plain = Options { password: password.clone(), ..Options::default() };
        let before = write::pdf(&main, &pages, &plain)?;
        let small = write::pdf(&main, &pages, &Options { level: Some(level), grey: i == 3, password })?;
        // a file that was small already may grow
        let best = if small.len() < before.len() || i == 3 { &small } else { &before };
        replace(&to, best).map(|_| (before.len(), best.len()))
    }, |_| {}, move |r| match r {
        Ok((a, b)) => say(format!("{}: {} → {}", saved(), size(a), size(b))),
        Err(e) => complain(&path, &e),
    });
}

pub fn lock() {
    let first = t!("Пароль для открытия файла (пусто — без пароля)", "Password for opening the file (empty: none)", ja: "ファイルを開くパスワード (空白: なし)", pt: "Senha para abrir o arquivo (vazio: nenhuma)", zh: "打开文件的密码（留空则无密码）", es: "Contraseña para abrir el archivo (vacío: ninguna)", de: "Kennwort zum Öffnen (leer: keines)", fr: "Mot de passe d’ouverture (vide : aucun)", tr: "Dosyayı açma parolası (boş: yok)", tw: "開啟檔案的密碼（留空則無密碼）", uk: "Пароль для відкриття файлу (порожньо — без пароля)", ko: "파일을 여는 암호(비우면 없음)");
    let Some(p) = prompt_secret(main_h(), first) else { return };
    if !p.is_empty() {
        let again = t!("Тот же пароль ещё раз. Забытый пароль не восстановить", "The same password again. A forgotten one cannot be recovered", ja: "同じパスワードをもう一度。忘れると復元できません", pt: "A mesma senha de novo. Se esquecida, não há como recuperar", zh: "再次输入相同密码。忘记后无法恢复", es: "La misma contraseña otra vez. Si se olvida, no se recupera", de: "Dasselbe Kennwort noch einmal. Vergessen heißt verloren", fr: "Le même mot de passe encore une fois. Oublié, il est perdu", tr: "Aynı parola bir kez daha. Unutulursa kurtarılamaz", tw: "再次輸入相同密碼。忘記後無法復原", uk: "Той самий пароль ще раз. Забутий пароль не відновити", ko: "같은 암호를 다시 입력하세요. 잊으면 복구할 수 없습니다");
        match prompt_secret(main_h(), again) {
            Some(q) if q == p => {}
            Some(_) => return info(main_h(), t!("Пароли не совпадают", "The passwords are not the same", ja: "パスワードが一致しません", pt: "As senhas não coincidem", zh: "两次输入的密码不一致", es: "Las contraseñas no coinciden", de: "Die Kennwörter stimmen nicht überein", fr: "Les mots de passe ne correspondent pas", tr: "Parolalar aynı değil", tw: "兩次輸入的密碼不一致", uk: "Паролі не збігаються", ko: "암호가 일치하지 않습니다")),
            None => return,
        }
    }
    if let Some(path) = ask_path(&stem().1) {
        write_to(path, p, || {});
    }
}

pub fn extract() {
    let Some((which, all, Some(main), password)) = with(|a| (a.meant(), a.doc.now(), a.doc.base(), a.password.clone())) else { return };
    let Some((first, last)) = which.first().zip(which.last()) else { return };
    let part = if first == last { format!("{}", first + 1) } else { format!("{}-{}", first + 1, last + 1) };
    let Some(path) = ask_path(&format!("{} ({part})", stem().1)) else { return };
    let pages: Vec<Sheet> = which.iter().map(|i| all[*i].clone()).collect();
    let to = path.clone();
    busy::run(saving(), move |_: &Tell<()>| write::pdf(&main, &pages, &Options { password, ..Options::default() }).and_then(|b| replace(&to, &b)), |_| {}, move |r| match r {
        Ok(()) => say(saved()),
        Err(e) => complain(&path, &e),
    });
}

/// How many pages go into each file.
fn parts(n: usize, each: usize) -> Vec<std::ops::Range<usize>> {
    (0..n).step_by(each.max(1)).map(|i| i..(i + each.max(1)).min(n)).collect()
}

pub fn split() {
    let Some((all, Some(main), password)) = with(|a| (a.doc.now(), a.doc.base(), a.password.clone())) else { return };
    let title = t!("Сколько страниц в каждом файле?", "How many pages in each file?", ja: "1 ファイルあたりのページ数", pt: "Quantas páginas em cada arquivo?", zh: "每个文件多少页？", es: "¿Cuántas páginas por archivo?", de: "Wie viele Seiten je Datei?", fr: "Combien de pages par fichier ?", tr: "Her dosyada kaç sayfa?", tw: "每個檔案多少頁？", uk: "Скільки сторінок у кожному файлі?", ko: "파일마다 몇 페이지씩?");
    let Some(each) = prompt(main_h(), title, "1").and_then(|s| s.trim().parse::<usize>().ok()).filter(|n| *n > 0) else { return };
    let Some(path) = ask_path(&stem().1) else { return };
    let to = path.clone();
    busy::run(saving(), move |tell: &Tell<String>| {
        let (dir, name) = (to.parent().unwrap_or(Path::new("")), to.file_stem().unwrap_or_default().to_string_lossy());
        let parts = parts(all.len(), each);
        let digits = parts.len().to_string().len();
        let mut done = 0;
        for (i, r) in parts.iter().enumerate() {
            if tell.stopped() {
                break;
            }
            tell.more(format!("{} / {}", i + 1, parts.len()));
            let b = write::pdf(&main, &all[r.clone()], &Options { password: password.clone(), ..Options::default() })?;
            replace(&free_name(dir, &format!("{name} {:0digits$}", i + 1), "pdf"), &b)?;
            done += 1;
        }
        Ok(done)
    }, say, move |r: Result<usize, Failure>| match r {
        Ok(n) => say(tf!("Сохранено файлов: {n}", "Files saved: {n}", ja: "保存したファイル: {n}", pt: "Arquivos salvos: {n}", zh: "已保存文件：{n}", es: "Archivos guardados: {n}", de: "Gespeicherte Dateien: {n}", fr: "Fichiers enregistrés : {n}", tr: "Kaydedilen dosya: {n}", tw: "已儲存檔案：{n}", uk: "Збережено файлів: {n}", ko: "저장한 파일: {n}")),
        Err(e) => complain(&path, &e),
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn files_of_so_many_pages() {
        assert_eq!(super::parts(5, 2), [0..2, 2..4, 4..5]);
        assert_eq!(super::parts(2, 9), vec![0..2]);
        assert_eq!(super::parts(2, 0).len(), 2);
    }
}

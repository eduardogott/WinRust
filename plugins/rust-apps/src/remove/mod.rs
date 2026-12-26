//! Removes what the user ticked. Every item passes the rules of `left/policy.rs` again right before it goes, here and in the
//! administrator copy. Folders and shortcuts go to the Recycle Bin (`recycle.rs`), keys are saved first (`backup.rs`),
//! what needs an administrator is done by a second copy of this program (`elevate.rs`).
pub mod backup;
pub mod elevate;
mod recycle;
pub mod wire;

use crate::left::{Item, Kind, keys, links, policy::{No, World, low, within}, scan, tasks};
use std::path::PathBuf;
use winrust_common::{apps::is_gone, regtree, svc, t, tf};

pub type Done = Result<(), String>;

pub fn os(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

pub fn why(no: &No) -> String {
    match no {
        No::Guard(r) => r.text().into(),
        No::Shared => t!("Это общее место Windows или нескольких программ", "Windows or several programs share this", ja: "Windows または複数のプログラムが共有しています", pt: "O Windows ou vários programas compartilham isto", zh: "Windows 或多个程序共用此项", es: "Windows o varios programas comparten esto", de: "Wird von Windows oder mehreren Programmen gemeinsam genutzt", fr: "Partagé par Windows ou par plusieurs programmes", tr: "Bunu Windows veya birkaç program paylaşıyor", tw: "由 Windows 或多個程式共用", ko: "Windows 또는 여러 프로그램이 함께 사용합니다", uk: "Це спільне місце Windows або кількох програм").into(),
        No::Personal => t!("Здесь ваши собственные файлы", "Your own files are here", ja: "あなた自身のファイルがあります", pt: "Seus próprios arquivos estão aqui", zh: "这里有你自己的文件", es: "Aquí están sus propios archivos", de: "Hier liegen Ihre eigenen Dateien", fr: "Vos propres fichiers se trouvent ici", tr: "Burada kendi dosyalarınız var", tw: "這裡有您自己的檔案", ko: "사용자의 파일이 여기에 있습니다", uk: "Тут ваші власні файли").into(),
        No::Outside => t!("Копия с правами администратора этого не трогает", "The administrator copy does not touch this", ja: "管理者権限のコピーはこれを変更しません", pt: "A cópia com direitos de administrador não mexe nisto", zh: "管理员副本不会处理此项", es: "La copia con derechos de administrador no toca esto", de: "Die Kopie mit Administratorrechten rührt dies nicht an", fr: "La copie administrateur n’y touche pas", tr: "Yönetici kopyası buna dokunmaz", tw: "系統管理員權限的複本不會變更此項目", ko: "관리자 복사본은 이 항목을 건드리지 않습니다", uk: "Копія з правами адміністратора цього не чіпає").into(),
        No::Used(who) => tf!("Используется программой «{who}»", "Used by \"{who}\"", ja: "「{who}」が使用しています", pt: "Usado por \"{who}\"", zh: "“{who}”正在使用此项", es: "Lo usa «{who}»", de: "Wird von „{who}“ verwendet", fr: "Utilisé par « {who} »", tr: "“{who}” tarafından kullanılıyor", tw: "「{who}」正在使用", ko: "“{who}”에서 사용 중", uk: "Використовується програмою «{who}»"),
    }
}

fn changed() -> String {
    t!("С момента поиска здесь что-то изменилось, пропущено", "Something changed here since the scan, skipped", ja: "スキャン後に変更があったためスキップしました", pt: "Algo mudou aqui desde a verificação; ignorado", zh: "扫描后此处有改动，已跳过", es: "Algo cambió aquí desde el análisis; se omitió", de: "Hier hat sich seit der Suche etwas geändert, übersprungen", fr: "Quelque chose a changé ici depuis l’analyse, ignoré", tr: "Taramadan sonra burada bir şey değişti, atlandı", tw: "掃描後此處已有變更，已略過", ko: "검사 후 변경된 내용이 있어 건너뛰었습니다", uk: "Від часу пошуку тут щось змінилося, пропущено").into()
}

fn alive() -> String {
    t!("Программа, которую это запускает, ещё на месте", "The program it starts is still there", ja: "起動するプログラムがまだ残っています", pt: "O programa que isto inicia ainda existe", zh: "它启动的程序仍然存在", es: "El programa que inicia sigue ahí", de: "Das Programm, das dies startet, ist noch vorhanden", fr: "Le programme lancé est toujours présent", tr: "Başlattığı program hâlâ duruyor", tw: "它所啟動的程式仍然存在", ko: "이 항목이 시작하는 프로그램이 아직 있습니다", uk: "Програма, яку це запускає, ще на місці").into()
}

/// May the item go now? `list`: everything that is to go together. `admin`: asked by the administrator copy.
fn check(item: &Item, w: &World, list: &[Item], admin: bool) -> Done {
    let no = |n: No| why(&n);
    // what starts a file goes only when that file is nobody else's and is gone already (a service: or goes with this list)
    let dead = |target: Option<String>, with_list: bool| {
        let t = target.ok_or_else(changed)?;
        w.points(&t).map_err(no)?;
        let going = with_list && list.iter().any(|f| f.kind == Kind::Folder && within(&low(&t), &low(&f.path)) && w.folder(&f.path, false).is_ok());
        if going || is_gone(&t) { Ok(()) } else { Err(alive()) }
    };
    match item.kind {
        Kind::Folder => {
            w.folder(&item.path, admin).map_err(no)?;
            if scan::real_dir(&item.path).is_some_and(|p| p == item.path) { Ok(()) } else { Err(changed()) }
        }
        Kind::Menu => {
            w.link(&item.path, true, admin).map_err(no)?;
            let real = scan::real_dir(&item.path).is_some_and(|p| low(&p) == low(&item.path));
            if real && links::dead_menu(&item.path, |_| false) { Ok(()) } else { Err(changed()) }
        }
        Kind::Link => {
            w.link(&item.path, false, admin).map_err(no)?;
            dead(links::target(&item.path), false)
        }
        Kind::Key => {
            w.key(&item.path, admin).map_err(no)?;
            if item.path.to_lowercase().contains(r"\currentversion\app paths\") { dead(keys::target(item), false) } else { Ok(()) }
        }
        Kind::Value => {
            w.value(&item.path, &item.value, admin).map_err(no)?;
            dead(keys::target(item), false)
        }
        Kind::Service => {
            w.key(&item.path, admin).map_err(no)?;
            if !keys::plain_service(&item.path) {
                return Err(why(&No::Shared));
            }
            dead(keys::target(item), true)
        }
        Kind::Task => {
            if !tasks::allowed(&item.path) {
                return Err(why(&No::Shared));
            }
            let files = tasks::read(&item.path).map_err(|e| e.message())?.0.filter(|f| !f.is_empty()).ok_or_else(changed)?;
            files.into_iter().try_for_each(|f| dead(Some(f), false))
        }
    }
}

fn remove(item: &Item) -> Done {
    match item.kind {
        Kind::Folder | Kind::Menu | Kind::Link => recycle::recycle(&item.path),
        Kind::Key => regtree::delete(&item.path).map_err(os),
        Kind::Value => regtree::delete_value(&item.path, &item.value).map_err(os),
        Kind::Service => svc::remove(item.path.rsplit('\\').next().unwrap_or("")).map_err(os),
        Kind::Task => tasks::delete(&item.path).map_err(|e| e.message()),
    }
}

/// Services first (they hold their files open), then folders, then what started a file in them.
fn turn(k: Kind) -> u8 {
    match k {
        Kind::Service => 0,
        Kind::Folder => 1,
        _ => 2,
    }
}

/// Removes the items of `list` that `pick` names; the answers are in the order of `list`.
pub fn apply(list: &[Item], w: &World, admin: bool, pick: impl Fn(usize) -> bool) -> Vec<Option<Done>> {
    let _com = crate::com::Com::start();
    let mut out = vec![None; list.len()];
    let mut order: Vec<usize> = (0..list.len()).filter(|&i| pick(i)).collect();
    order.sort_by_key(|&i| turn(list[i].kind));
    for i in order {
        out[i] = Some(check(&list[i], w, list, admin).and_then(|()| remove(&list[i])));
    }
    out
}

/// The Uninstall keys on the list: their programs do not count as installed any more. The administrator copy, which is only
/// told a list, believes that of an entry whose uninstaller is gone and no other: else naming the entry of an installed
/// program would free its folders.
pub fn world(list: &[Item], admin: bool) -> World {
    let dead = |key: &str| {
        let cmd = winrust_common::reg::get_text(key, "UninstallString");
        cmd.and_then(|c| winrust_common::programs::resolve(&winrust_common::programs::expand(&c))).is_some_and(|(f, _)| is_gone(&f))
    };
    let gone: Vec<&str> = list.iter().filter(|i| i.kind == Kind::Key && i.path.to_lowercase().contains(r"\currentversion\uninstall\")).map(|i| i.path.as_str()).filter(|k| !admin || dead(k)).collect();
    World::read(&gone)
}

pub struct Report {
    pub results: Vec<Done>,
    pub backup: Option<PathBuf>,
}

/// Saves what needs saving, then removes. `asked`: the user has agreed to `list` in this window already; what needs an
/// administrator is asked for by the administrator copy. Err: nothing was removed, with the reason; an empty one when the
/// user said no.
pub fn run(owner: isize, label: &str, list: &[Item], asked: bool) -> Result<Report, String> {
    let admin = winrust_common::proc::elevated();
    let w = world(list, false);
    let theirs: Vec<bool> = list.iter().map(|i| !admin && i.is_machine(&w)).collect();
    let _com = crate::com::Com::start();
    let helper = if theirs.contains(&true) { Some(elevate::Helper::ask(owner, label, list)?) } else if asked { None } else { return Err(String::new()) };
    let (backup, mut saved) = backup::save(label, list);
    // the other copy may run as another user, who does not know what this one has installed
    for (i, s) in saved.iter_mut().enumerate().filter(|(i, s)| theirs[*i] && s.is_ok() && list[*i].kind == Kind::Folder) {
        *s = check(&list[i], &w, list, false);
    }
    let mut out: Vec<Option<Done>> = saved.iter().map(|s| s.as_ref().err().map(|e| Err(e.clone()))).collect();
    let mut put = |v: Vec<Option<Done>>| v.into_iter().enumerate().for_each(|(i, r)| if r.is_some() { out[i] = r });
    // folders of the user's own first: something of the administrator's may start a file in one
    put(apply(list, &w, false, |i| !theirs[i] && saved[i].is_ok() && turn(list[i].kind) < 2));
    if let Some(h) = helper {
        let mask: Vec<bool> = (0..list.len()).map(|i| theirs[i] && saved[i].is_ok()).collect();
        put(h.finish(&mask).into_iter().zip(&mask).map(|(r, &m)| m.then_some(r)).collect());
    }
    put(apply(list, &w, false, |i| !theirs[i] && saved[i].is_ok() && turn(list[i].kind) == 2));
    Ok(Report { results: out.into_iter().map(|r| r.unwrap_or_else(|| Err(changed()))).collect(), backup })
}

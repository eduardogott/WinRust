//! Saving what was staged, reading it again, and giving an earlier state back.
use super::apply::{self, Failure};
use super::job::Job;
use super::vars::{self, Change, Var};
use super::{backup, store, view, with};
use crate::gui::*;
use std::sync::Mutex;
use winrust_common::{t, tf};

pub const DONE: u32 = WM_APP + 5;
/// What the elevated step, waited for on a thread, came to.
static RESULT: Mutex<Option<Result<(), Failure>>> = Mutex::new(None);

pub fn failed(h: HWND, f: Failure) {
    let words = match f {
        Failure::Cancelled => t!("Права администратора не даны: системные переменные и hosts не сохранены. Изменения остались в окне.", "Administrator rights were not given: system variables and hosts are not saved. The changes are still in the window.", tw: "未授予系統管理員權限：系統變數與 hosts 未儲存。變更仍保留在視窗中。", uk: "Права адміністратора не надано: системні змінні та hosts не збережено. Зміни лишилися у вікні.", es: "No se dieron permisos de administrador: las variables del sistema y hosts no se guardaron. Los cambios siguen en la ventana.", pt: "Sem permissão de administrador: variáveis do sistema e hosts não foram salvos. As alterações continuam na janela.", de: "Keine Administratorrechte: Systemvariablen und hosts sind nicht gespeichert. Die Änderungen sind noch im Fenster.", fr: "Droits administrateur refusés : variables système et hosts non enregistrés. Les changements restent dans la fenêtre."),
        Failure::Changed => t!("Пока окно было открыто, это изменила другая программа. Ничего не перезаписано. «Перечитать» (F5) покажет, что там сейчас.", "Another program changed this while the window was open. Nothing was overwritten. Reload (F5) shows what is there now.", tw: "視窗開啟期間，其他程式已變更內容。未覆寫任何資料。按「重新載入」(F5) 查看目前內容。", uk: "Поки вікно було відкрите, це змінила інша програма. Нічого не перезаписано. «Перечитати» (F5) покаже, що там зараз.", es: "Otro programa lo cambió con la ventana abierta. No se sobrescribió nada. Recargar (F5) muestra lo que hay ahora.", pt: "Outro programa alterou isto com a janela aberta. Nada foi sobrescrito. Recarregar (F5) mostra o que há agora.", de: "Ein anderes Programm hat das inzwischen geändert. Nichts wurde überschrieben. Neu laden (F5) zeigt den jetzigen Stand.", fr: "Un autre programme l’a modifié entre-temps. Rien n’a été écrasé. Recharger (F5) montre l’état actuel."),
        Failure::Refused => t!("Изменения отклонены проверкой и не записаны.", "The changes did not pass the check and were not written.", tw: "變更未通過檢查，未寫入。", uk: "Зміни не пройшли перевірку і не записані.", es: "Los cambios no pasaron la comprobación y no se escribieron.", pt: "As alterações não passaram na verificação e não foram gravadas.", de: "Die Änderungen haben die Prüfung nicht bestanden und wurden nicht geschrieben.", fr: "Les changements n’ont pas passé la vérification et n’ont pas été écrits."),
        Failure::Code(c) => return os_error(h, t!("Не сохранено (hosts может защищать антивирус или атрибут «только чтение»)", "Not saved (an antivirus or the read-only attribute may protect hosts)", tw: "未儲存（防毒軟體或唯讀屬性可能保護 hosts）", uk: "Не збережено (hosts може захищати антивірус або атрибут «лише читання»)", es: "No guardado (un antivirus o el atributo de solo lectura puede proteger hosts)", pt: "Não salvo (um antivírus ou o atributo somente leitura pode proteger o hosts)", de: "Nicht gespeichert (Virenschutz oder Schreibschutz schützt hosts vielleicht)", fr: "Non enregistré (un antivirus ou l’attribut lecture seule protège peut-être hosts)"), c),
    };
    info(h, words);
}

/// What the person should know before this is written.
fn warnings(user: &[Var], system: &[Var], changes: &[&Change]) -> Vec<String> {
    let mut out = vec![];
    for c in changes {
        let Some(value) = c.new.as_ref().and_then(|(ty, data)| Var { name: c.name.clone(), ty: *ty, data: data.clone() }.text()) else { continue };
        let n = value.encode_utf16().count();
        if n > vars::OLD_LIMIT {
            out.push(tf!("{}: {} знаков; старые программы обрезают после 2047.", "{}: {} characters; older programs cut off after 2047.", tw: "{}：{} 字元；舊程式超過 2047 會截斷。", uk: "{}: {} знаків; старі програми обрізають після 2047.", es: "{}: {} caracteres; los programas antiguos cortan tras 2047.", pt: "{}: {} caracteres; programas antigos cortam após 2047.", de: "{}: {} Zeichen; ältere Programme schneiden nach 2047 ab.", fr: "{} : {} caractères ; les anciens programmes coupent après 2047.", c.name, n));
        }
    }
    if changes.iter().any(|c| vars::same_name(&c.name, "Path")) {
        let len = |set: &[Var]| set.iter().find(|v| vars::same_name(&v.name, "Path")).and_then(Var::text).map_or(0, |v| v.encode_utf16().count());
        let both = len(user) + len(system) + 1;
        if both > vars::CMD_LIMIT {
            out.push(tf!("PATH вместе: {} знаков; cmd.exe берёт не больше 8191.", "PATH together: {} characters; cmd.exe takes no more than 8191.", tw: "PATH 合計 {} 字元；cmd.exe 最多 8191。", uk: "PATH разом: {} знаків; cmd.exe бере не більше 8191.", es: "PATH en total: {} caracteres; cmd.exe no admite más de 8191.", pt: "PATH somado: {} caracteres; o cmd.exe aceita no máximo 8191.", de: "PATH zusammen: {} Zeichen; cmd.exe nimmt höchstens 8191.", fr: "PATH au total : {} caractères ; cmd.exe n’en prend que 8191.", both));
        }
    }
    out
}

struct Plan {
    sources: store::Sources,
    user: Vec<Change>,
    job: Job,
    backup: Option<(Vec<Var>, Vec<Var>, Vec<u8>)>,
    warnings: Vec<String>,
}

fn plan() -> Option<Plan> {
    with(|a| {
        let user = vars::diff(&a.user.was, &a.user.now);
        let system = vars::diff(&a.system.was, &a.system.now);
        let hosts = a.hosts_dirty.then(|| (apply::hash(&a.hosts_was), a.hosts.bytes()));
        let warnings = warnings(&a.user.now, &a.system.now, &user.iter().chain(&system).collect::<Vec<_>>());
        let backup = (!a.backed_up).then(|| (store::read_vars(&a.sources.user), store::read_vars(&a.sources.system), store::read_hosts(&a.sources.hosts).unwrap_or_else(|_| a.hosts_was.clone())));
        Plan { sources: a.sources.clone(), user, job: Job { changes: system, hosts }, backup, warnings }
    })
}

pub fn save(h: HWND) {
    let Some(p) = plan() else { return };
    let needs_admin = !p.job.changes.is_empty() || p.job.hosts.is_some();
    if p.user.is_empty() && !needs_admin {
        return;
    }
    if !p.warnings.is_empty() {
        let ask = tf!("{}\n\nВсё равно сохранить?", "{}\n\nSave anyway?", tw: "{}\n\n仍要儲存？", uk: "{}\n\nВсе одно зберегти?", es: "{}\n\n¿Guardar de todos modos?", pt: "{}\n\nSalvar mesmo assim?", de: "{}\n\nTrotzdem speichern?", fr: "{}\n\nEnregistrer quand même ?", p.warnings.join("\n"));
        if !confirm(h, &ask) {
            return;
        }
    }
    if let Some((user, system, hosts)) = &p.backup {
        let done = with(|a| a.backup_root.clone()).flatten().is_some_and(|root| backup::save(&root, user, system, hosts).is_ok());
        if done {
            with(|a| a.backed_up = true);
        } else if !confirm(h, t!("Копия для «Восстановить» не записалась. Сохранить без неё?", "The copy for Restore could not be written. Save without it?", tw: "無法寫入供「還原」使用的備份。仍要儲存？", uk: "Копію для «Відновити» не записано. Зберегти без неї?", es: "No se pudo escribir la copia para Restaurar. ¿Guardar sin ella?", pt: "Não foi possível gravar a cópia para Restaurar. Salvar sem ela?", de: "Die Kopie zum Wiederherstellen ließ sich nicht schreiben. Ohne sie speichern?", fr: "La copie pour Restaurer n’a pas pu être écrite. Enregistrer sans elle ?")) {
            return;
        }
    }
    if !p.user.is_empty() {
        let user = Job { changes: p.user, hosts: None };
        if let Err(f) = apply::execute(&user, &p.sources.user, &p.sources) {
            return failed(h, f);
        }
        store::announce();
        reload(h, true, false);
    }
    if !needs_admin {
        return;
    }
    let job = p.job;
    // only the real places need another copy of us: tests point elsewhere
    if winrust_common::proc::elevated() || p.sources.system != store::Sources::real().system {
        let result = apply::execute(&job, &p.sources.system, &p.sources);
        return finished(h, &job, result);
    }
    with(|a| a.sent = Some(job.clone()));
    unsafe { EnableWindow(h, 0) };
    let owner = h as isize;
    std::thread::spawn(move || {
        // the shell wants COM on the thread that asks for rights
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let result = apply::ask(owner, &job);
        *RESULT.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
        unsafe { PostMessageW(owner as HWND, DONE, 0, 0) };
    });
}

pub fn done(h: HWND) {
    let result = RESULT.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some((job, result)) = with(|a| a.sent.take()).flatten().zip(result) else { return };
    unsafe {
        EnableWindow(h, 1);
        SetForegroundWindow(h);
    }
    finished(h, &job, result);
}

fn finished(h: HWND, job: &Job, result: Result<(), Failure>) {
    if let Err(f) = result {
        return failed(h, f);
    }
    if !job.changes.is_empty() {
        store::announce();
    }
    reload(h, false, true);
}

/// Reads the user's part, the system's part (its variables and hosts), or both from where they are.
pub fn reload(h: HWND, user: bool, system: bool) {
    let problem = with(|a| {
        if user {
            a.user = super::Set::of(store::read_vars(&a.sources.user));
        }
        if system {
            a.system = super::Set::of(store::read_vars(&a.sources.system));
            match store::read_hosts(&a.sources.hosts) {
                Ok(bytes) => {
                    a.set_hosts(bytes);
                    a.hosts_error = None;
                }
                Err(e) => {
                    a.set_hosts(vec![]);
                    a.hosts_error = Some(format!("{}: {e}", a.sources.hosts.display()));
                }
            }
        }
    });
    if problem.is_some() {
        view::refresh(h);
    }
}

pub fn ask_reload(h: HWND) {
    let lose = t!("Перечитать и отбросить несохранённые изменения?", "Reload and drop the changes that are not saved?", tw: "要重新載入並捨棄未儲存的變更嗎？", uk: "Перечитати й відкинути незбережені зміни?", es: "¿Recargar y descartar los cambios sin guardar?", pt: "Recarregar e descartar as alterações não salvas?", de: "Neu laden und nicht gespeicherte Änderungen verwerfen?", fr: "Recharger et abandonner les changements non enregistrés ?");
    if with(|a| a.dirty()) != Some(true) || confirm(h, lose) {
        reload(h, true, true);
    }
}

/// A menu of the saved states; the chosen one is put into the window, for Save to write.
pub fn restore(h: HWND) {
    let Some(root) = with(|a| a.backup_root.clone()).flatten() else { return };
    let all = backup::list(&root);
    if all.is_empty() {
        return info(h, t!("Копий пока нет: она делается перед первым сохранением.", "There is no copy yet: one is made before the first save.", tw: "尚無備份：第一次儲存前會建立。", uk: "Копій поки немає: вона робиться перед першим збереженням.", es: "Aún no hay copias: se hace una antes del primer guardado.", pt: "Ainda não há cópias: uma é feita antes do primeiro salvamento.", de: "Noch keine Kopie: Sie entsteht vor dem ersten Speichern.", fr: "Pas encore de copie : elle est faite avant le premier enregistrement."));
    }
    let picked = unsafe {
        let m = CreatePopupMenu();
        for (i, name) in all.iter().enumerate() {
            // "2026-12-27 10-11-12-0001" -> "2026-12-27 10:11:12"
            let shown: String = name.chars().take(19).enumerate().map(|(i, c)| if i > 10 && c == '-' { ':' } else { c }).collect();
            AppendMenuW(m, MF_STRING, i + 1, w(&shown).as_ptr());
        }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(view::item(h, view::RESTORE), &mut r);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_BOTTOMALIGN, r.left, r.top, 0, h, std::ptr::null()) as usize;
        DestroyMenu(m);
        picked
    };
    let Some(name) = picked.checked_sub(1).and_then(|i| all.get(i)) else { return };
    put_back(h, &root, name, true);
}

pub fn put_back(h: HWND, root: &std::path::Path, name: &str, ask: bool) {
    let Some(([user, system], hosts)) = backup::load(root, name) else {
        return info(h, t!("Эта копия не читается.", "This copy cannot be read.", tw: "無法讀取此備份。", uk: "Ця копія не читається.", es: "No se puede leer esta copia.", pt: "Não é possível ler esta cópia.", de: "Diese Kopie ist nicht lesbar.", fr: "Cette copie est illisible."));
    };
    let Some((user, system)) = with(|a| (vars::restorable(&a.user.now, user), vars::restorable(&a.system.now, system))) else { return };
    let Some((changes, hosts_differ)) = with(|a| (vars::diff(&a.user.now, &user).len() + vars::diff(&a.system.now, &system).len(), a.hosts.bytes() != hosts)) else { return };
    let file = if hosts_differ { "hosts" } else { "—" };
    let words = tf!("Подставить эту копию в окно? Переменных изменится: {}; файл: {}. Записано будет только по «Сохранить».", "Put this copy into the window? Variables that change: {}; file: {}. Nothing is written until you press Save.", tw: "要將此備份放入視窗嗎？變更的變數：{}；檔案：{}。按「儲存」前不會寫入。", uk: "Підставити цю копію у вікно? Змінних зміниться: {}; файл: {}. Записано буде лише після «Зберегти».", es: "¿Cargar esta copia en la ventana? Variables que cambian: {}; archivo: {}. No se escribe nada hasta Guardar.", pt: "Colocar esta cópia na janela? Variáveis que mudam: {}; arquivo: {}. Nada é gravado até Salvar.", de: "Diese Kopie ins Fenster laden? Geänderte Variablen: {}; Datei: {}. Geschrieben wird erst mit Speichern.", fr: "Placer cette copie dans la fenêtre ? Variables modifiées : {} ; fichier : {}. Rien n’est écrit avant Enregistrer.", changes, file);
    if ask && !confirm(h, &words) {
        return;
    }
    with(|a| {
        (a.user.now, a.system.now) = (user, system);
        a.hosts = super::hosts::Hosts::parse(&hosts);
        a.hosts_dirty = hosts != a.hosts_was;
    });
    view::refresh(h);
}

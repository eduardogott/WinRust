//! Uninstalling and looking for leftovers. The waiting is done on workers; `handle` takes their news on the window.
use super::{Msg, found, main_window as main, post, programs, rows::{Row, Source}};
use crate::{left::{names::Names, policy::World, scan, subject::Subject}, store, uninst};
use std::{cell::Cell, sync::atomic::{AtomicBool, Ordering}};
use winrust_common::{programs::Entry, reg, t, tf};
use winrust_gui::gui::*;

thread_local! {
    static BUSY: Cell<bool> = const { Cell::new(false) };
}
/// The user's word that the uninstaller has finished.
static TOLD: AtomicBool = AtomicBool::new(false);

/// One removal or search at a time.
pub fn busy() -> bool {
    BUSY.get()
}

fn begin(h: HWND, status: &str) {
    BUSY.set(true);
    main::working(h, status, false);
}

fn end(h: HWND) {
    BUSY.set(false);
    main::working(h, "", false);
    programs::reload(h);
}

pub fn finished() {
    TOLD.store(true, Ordering::Relaxed);
}

pub fn uninstall(h: HWND, row: Row) {
    if busy() {
        return;
    }
    let name = row.name.clone();
    match row.source {
        Source::Classic(e) => classic(h, &name, e),
        Source::Store(a) => {
            let ask = tf!("Удалить приложение «{name}» для этого пользователя? Его данные тоже удаляются, вернуть их нельзя.", "Remove the app \"{name}\" for this user? Its data is removed with it and cannot be brought back.", ja: "このユーザーのアプリ「{name}」を削除しますか? データも一緒に削除され、元に戻せません。", pt: "Remover o app \"{name}\" deste usuário? Os dados dele são removidos junto e não podem ser recuperados.", zh: "要为此用户删除应用“{name}”吗？其数据将一并删除，且无法恢复。", es: "¿Quitar la aplicación «{name}» para este usuario? Sus datos se eliminan y no se pueden recuperar.", de: "App „{name}“ für diesen Benutzer entfernen? Ihre Daten werden mit entfernt und lassen sich nicht zurückholen.", fr: "Supprimer l’application « {name} » pour cet utilisateur ? Ses données sont supprimées et ne pourront pas être récupérées.", tr: "Bu kullanıcı için “{name}” uygulaması kaldırılsın mı? Verileri de silinir ve geri getirilemez.", tw: "要為此使用者移除應用程式「{name}」嗎？其資料會一併移除且無法復原。", ko: "이 사용자의 “{name}” 앱을 제거하시겠습니까? 데이터도 함께 삭제되며 되돌릴 수 없습니다.", uk: "Видалити програму «{name}» для цього користувача? Її дані теж видаляються, повернути їх не можна.");
            if !confirm(h, &ask) {
                return;
            }
            begin(h, &tf!("Удаляется «{name}»…", "Removing \"{name}\"…", ja: "「{name}」を削除しています…", pt: "Removendo \"{name}\"…", zh: "正在删除“{name}”…", es: "Quitando «{name}»…", de: "„{name}“ wird entfernt…", fr: "Suppression de « {name} »…", tr: "“{name}” kaldırılıyor…", tw: "正在移除「{name}」…", ko: "“{name}” 제거 중…", uk: "Видаляється «{name}»…"));
            let window = h as isize;
            std::thread::spawn(move || {
                let who = Subject::store(&a.name, &a.publisher, &a.family);
                post(window, Msg::StoreRemoved(Box::new(who), store::remove(&a.full)));
            });
        }
    }
}

fn classic(h: HWND, name: &str, e: Entry) {
    if e.no_remove || e.uninstall.is_empty() {
        return info(h, t!("Эта программа не предлагает удаление.", "This program offers no way to uninstall it.", ja: "このプログラムにはアンインストールする方法がありません。", pt: "Este programa não oferece desinstalação.", zh: "此程序未提供卸载方式。", es: "Este programa no ofrece desinstalación.", de: "Dieses Programm bietet keine Deinstallation an.", fr: "Ce programme ne propose pas de désinstallation.", tr: "Bu program bir kaldırma yolu sunmuyor.", tw: "此程式未提供解除安裝方式。", ko: "이 프로그램은 제거하는 방법을 제공하지 않습니다.", uk: "Ця програма не пропонує видалення."));
    }
    let ask = tf!("Удалить «{name}»? Запустится её собственная программа удаления.", "Uninstall \"{name}\"? Its own uninstaller will start.", ja: "「{name}」をアンインストールしますか? このプログラムのアンインストーラーが起動します。", pt: "Desinstalar \"{name}\"? O desinstalador do próprio programa será iniciado.", zh: "要卸载“{name}”吗？将启动它自带的卸载程序。", es: "¿Desinstalar «{name}»? Se iniciará su propio desinstalador.", de: "„{name}“ deinstallieren? Sein eigenes Deinstallationsprogramm wird gestartet.", fr: "Désinstaller « {name} » ? Son propre programme de désinstallation va démarrer.", tr: "“{name}” kaldırılsın mı? Programın kendi kaldırıcısı başlatılacak.", tw: "要解除安裝「{name}」嗎？將啟動其解除安裝程式。", ko: "“{name}”을(를) 제거하시겠습니까? 프로그램의 자체 제거 프로그램이 시작됩니다.", uk: "Видалити «{name}»? Запуститься її власна програма видалення.");
    if !confirm(h, &ask) {
        return;
    }
    TOLD.store(false, Ordering::Relaxed);
    begin(h, &tf!("Запускается удаление «{name}»…", "Starting the uninstaller of \"{name}\"…", ja: "「{name}」のアンインストーラーを起動しています…", pt: "Iniciando o desinstalador de \"{name}\"…", zh: "正在启动“{name}”的卸载程序…", es: "Iniciando el desinstalador de «{name}»…", de: "Deinstallation von „{name}“ wird gestartet…", fr: "Démarrage de la désinstallation de « {name} »…", tr: "“{name}” kaldırıcısı başlatılıyor…", tw: "正在啟動「{name}」的解除安裝程式…", ko: "“{name}” 제거 프로그램을 시작하는 중…", uk: "Запускається видалення «{name}»…"));
    let window = h as isize;
    std::thread::spawn(move || {
        // what identifies the program is noted while it is still there
        let who = Subject::of(&e);
        let end = uninst::start(window, &e).map(|running| {
            post(window, Msg::Waiting);
            uninst::wait(&running, &who, || TOLD.load(Ordering::Relaxed))
        });
        post(window, Msg::Ended(Box::new(who), end));
    });
}

/// Looks for what a program that was removed before left behind.
pub fn typed(h: HWND) {
    if busy() {
        return;
    }
    let title = t!("Название удалённой программы", "Name of the removed program", ja: "削除したプログラムの名前", pt: "Nome do programa removido", zh: "已删除程序的名称", es: "Nombre del programa quitado", de: "Name des entfernten Programms", fr: "Nom du programme supprimé", tr: "Kaldırılan programın adı", tw: "已移除程式的名稱", ko: "제거한 프로그램의 이름", uk: "Назва видаленої програми");
    let Some(name) = prompt(h, title, "") else { return };
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    if Names::new(name, "").name.is_empty() {
        return info(h, t!("Название слишком короткое или обычное, по нему искать нельзя.", "That name is too short or too common to search by.", ja: "この名前は短すぎるか一般的すぎるため、検索に使えません。", pt: "Esse nome é curto ou comum demais para a busca.", zh: "该名称太短或太常见，无法用于搜索。", es: "Ese nombre es demasiado corto o común para buscar.", de: "Dieser Name ist zu kurz oder zu allgemein für die Suche.", fr: "Ce nom est trop court ou trop courant pour la recherche.", tr: "Bu ad aramak için çok kısa veya çok yaygın.", tw: "此名稱太短或太常見，無法用來搜尋。", ko: "이름이 너무 짧거나 흔해서 검색에 사용할 수 없습니다.", uk: "Назва надто коротка або звичайна, за нею шукати не можна."));
    }
    look(h, Subject::typed(name), false);
}

/// `still_listed`: the user says it is removed although its entry is there; then nothing is ticked for them.
fn look(h: HWND, mut who: Subject, still_listed: bool) {
    begin(h, &tf!("Ищем остатки «{}»…", "Looking for leftovers of \"{}\"…", ja: "「{}」の残った項目を検索しています…", pt: "Procurando restos de \"{}\"…", zh: "正在查找“{}”的残留项…", es: "Buscando restos de «{}»…", de: "Suche nach Resten von „{}“…", fr: "Recherche des restes de « {} »…", tr: "“{}” kalıntıları aranıyor…", tw: "正在尋找「{}」的殘留項目…", ko: "“{}”의 남은 항목을 찾는 중…", uk: "Шукаємо залишки «{}»…", who.label));
    let window = h as isize;
    std::thread::spawn(move || {
        let gone: Vec<&str> = if still_listed { vec![who.entry.as_str()] } else { vec![] };
        let world = World::read(&gone);
        who.typed |= still_listed;
        let found = scan::run(&who, &world, || false).into_iter().map(|f| {
            let machine = f.item.is_machine(&world);
            (f, machine)
        }).collect();
        post(window, Msg::Found(Box::new(who), found));
    });
}

pub fn handle(h: HWND, m: Msg) {
    match m {
        Msg::Waiting => main::working(h, t!("Ждём, пока закончит программа удаления. Если она уже закрылась, нажмите «Удаление закончено».", "Waiting for the uninstaller to finish. If all its windows are closed already, press \"It has finished\".", ja: "アンインストーラーの終了を待っています。ウィンドウがすべて閉じている場合は「終了しました」を押してください。", pt: "Aguardando o desinstalador terminar. Se todas as janelas dele já fecharam, clique em \"Já terminou\".", zh: "正在等待卸载程序完成。如果它的窗口都已关闭，请按“已完成”。", es: "Esperando a que termine el desinstalador. Si ya se cerraron todas sus ventanas, pulse «Ya terminó».", de: "Warten auf das Deinstallationsprogramm. Sind alle seine Fenster zu, klicken Sie auf „Ist fertig“.", fr: "En attente de la désinstallation. Si toutes ses fenêtres sont fermées, cliquez sur « C’est terminé ».", tr: "Kaldırıcının bitmesi bekleniyor. Tüm pencereleri kapandıysa “Bitti” düğmesine basın.", tw: "正在等待解除安裝程式完成。若其視窗已全部關閉，請按「已完成」。", ko: "제거 프로그램이 끝나기를 기다리는 중입니다. 창이 모두 닫혔다면 “완료됨”을 누르세요.", uk: "Чекаємо, поки завершиться програма видалення. Якщо всі її вікна вже закриті, натисніть «Видалення завершено»."), true),
        Msg::Ended(who, Err(e)) => {
            end(h);
            let label = who.label;
            match e {
                uninst::Fail::No => {}
                uninst::Fail::Missing(f) => info(h, &tf!("Программа удаления «{label}» не найдена:\n{f}", "The uninstaller of \"{label}\" is not there:\n{f}", ja: "「{label}」のアンインストーラーが見つかりません:\n{f}", pt: "O desinstalador de \"{label}\" não foi encontrado:\n{f}", zh: "找不到“{label}”的卸载程序：\n{f}", es: "No se encontró el desinstalador de «{label}»:\n{f}", de: "Das Deinstallationsprogramm von „{label}“ fehlt:\n{f}", fr: "Le programme de désinstallation de « {label} » est introuvable :\n{f}", tr: "“{label}” kaldırıcısı yerinde yok:\n{f}", tw: "找不到「{label}」的解除安裝程式：\n{f}", ko: "“{label}” 제거 프로그램이 없습니다:\n{f}", uk: "Програму видалення «{label}» не знайдено:\n{f}")),
                uninst::Fail::Os(code) => info(h, &format!("{label}: {}", crate::remove::os(code))),
            }
        }
        Msg::Ended(who, Ok(_)) => {
            let listed = !who.entry.is_empty() && reg::exists(&who.entry, None);
            end(h);
            let ask = tf!("«{}» всё ещё в списке программ: возможно, она не удалена. Всё равно искать остатки? Делайте это, только если уверены, что программы больше нет.", "\"{}\" is still in the list of programs, so it may not be removed. Look for leftovers anyway? Do so only if you are sure the program is gone.", ja: "「{}」はまだプログラム一覧にあるため、削除されていない可能性があります。それでも残った項目を検索しますか? プログラムがなくなったと確信できる場合にだけ行ってください。", pt: "\"{}\" ainda está na lista de programas; talvez não tenha sido removido. Procurar restos mesmo assim? Só faça isso se tiver certeza de que o programa se foi.", zh: "“{}”仍在程序列表中，可能尚未删除。仍要查找残留项吗？仅当确定该程序已不存在时才这样做。", es: "«{}» sigue en la lista de programas; quizá no se haya quitado. ¿Buscar restos de todos modos? Hágalo solo si está seguro de que ya no está.", de: "„{}“ steht noch in der Programmliste und ist vielleicht nicht entfernt. Trotzdem nach Resten suchen? Nur wenn das Programm sicher weg ist.", fr: "« {} » figure encore dans la liste et n’est peut-être pas désinstallé. Chercher quand même les restes ? Seulement si vous êtes sûr qu’il n’est plus là.", tr: "“{}” hâlâ program listesinde, yani kaldırılmamış olabilir. Yine de kalıntılar aransın mı? Bunu yalnızca programın gittiğinden eminseniz yapın.", tw: "「{}」仍在程式清單中，可能尚未移除。仍要尋找殘留項目嗎？請只在確定程式已不存在時執行。", ko: "“{}”이(가) 아직 프로그램 목록에 있어 제거되지 않았을 수 있습니다. 그래도 남은 항목을 찾으시겠습니까? 프로그램이 없어진 것이 확실할 때만 진행하세요.", uk: "«{}» досі в списку програм: можливо, її не видалено. Все одно шукати залишки? Лише якщо ви впевнені, що програми більше немає.", who.label);
            if !listed || confirm(h, &ask) {
                look(h, *who, listed);
            }
        }
        Msg::StoreRemoved(who, Err(e)) => {
            end(h);
            info(h, &format!("{}: {e}", who.label));
        }
        Msg::StoreRemoved(who, Ok(())) => {
            end(h);
            look(h, *who, false);
        }
        Msg::Found(who, found) => {
            BUSY.set(false);
            main::working(h, "", false);
            if found.is_empty() {
                info(h, &tf!("Остатков «{}» не найдено.", "Nothing of \"{}\" was left behind.", ja: "「{}」の残った項目はありません。", pt: "Nada de \"{}\" ficou para trás.", zh: "“{}”没有残留任何内容。", es: "No quedó nada de «{}».", de: "Von „{}“ ist nichts übrig geblieben.", fr: "Il ne reste rien de « {} ».", tr: "“{}” programından geriye bir şey kalmamış.", tw: "沒有「{}」的殘留項目。", ko: "“{}”에서 남은 항목이 없습니다.", uk: "Залишків «{}» не знайдено.", who.label));
            } else {
                BUSY.set(true); // no second removal behind the window of this one
                found::show(h, &who.label, found);
                BUSY.set(false);
            }
            programs::reload(h);
        }
        _ => {}
    }
}

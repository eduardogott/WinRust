//! "Updates": what winget can bring up to date, and updating the chosen ones one after another. Nothing is looked up
//! before the user opens this and says yes to the network.
use super::{Msg, post, sheet::{CLOSE, Event, Sheet}, table};
use crate::winget::{self, parse::Update};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, thread};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const START: usize = 10;
const STOP: usize = 11;
const ALL: usize = 12;
const INTRO: i32 = 100;
const RESULT: usize = 4;

pub fn label() -> &'static str {
    t!("Обновления…", "Updates…", ja: "更新…", pt: "Atualizações…", zh: "更新…", es: "Actualizaciones…", de: "Updates…", fr: "Mises à jour…", tr: "Güncellemeler…", tw: "更新…", ko: "업데이트…", uk: "Оновлення…")
}

fn set_intro(sheet: &Sheet, text: &str) {
    set_text(unsafe { GetDlgItem(sheet.h, INTRO) }, text);
}

/// `running`: an update is under way; `rows`: how many can be chosen.
fn buttons(sheet: &Sheet, running: bool, rows: usize) {
    for (id, on) in [(START, !running && rows > 0), (ALL, !running && rows > 0), (STOP, running), (CLOSE, !running)] {
        unsafe { EnableWindow(GetDlgItem(sheet.h, id as i32), on as i32) };
    }
}

fn chosen(sheet: &Sheet, rows: &[Update]) -> Vec<usize> {
    (0..rows.len()).filter(|&i| rows[i].can_update() && table::find(sheet.list, i).is_some_and(|at| table::checked(sheet.list, at))).collect()
}

fn result(sheet: &Sheet, row: usize, text: &str) {
    if let Some(at) = table::find(sheet.list, row) {
        table::set_cell(sheet.list, at, RESULT, text);
        send(sheet.list, windows_sys::Win32::UI::Controls::LVM_ENSUREVISIBLE, at, 0);
    }
}

pub fn open(owner: HWND) {
    let Some(exe) = winget::find() else {
        return info(owner, t!("Для обновления нужен winget, а его нет. Он входит в «Установщик приложения» (App Installer): установите или обновите его в Microsoft Store.", "Updating needs winget, which is not there. It comes with \"App Installer\": install or update it from the Microsoft Store.", ja: "更新には winget が必要ですが、見つかりません。「アプリ インストーラー」に含まれています。Microsoft Store でインストールまたは更新してください。", pt: "Para atualizar é preciso o winget, que não está presente. Ele vem com o \"Instalador de Aplicativo\": instale-o ou atualize-o pela Microsoft Store.", zh: "更新需要 winget，但未找到。它包含在“应用安装程序”中：请从 Microsoft Store 安装或更新。", es: "Para actualizar hace falta winget, que no está. Viene con «Instalador de aplicación»: instálalo o actualízalo desde Microsoft Store.", de: "Zum Aktualisieren wird winget benötigt, das fehlt. Es gehört zum „App-Installer“: Installieren oder aktualisieren Sie ihn im Microsoft Store.", fr: "La mise à jour nécessite winget, qui est absent. Il est fourni avec « Programme d’installation d’application » : installez-le ou mettez-le à jour depuis le Microsoft Store.", tr: "Güncellemek için winget gerekiyor ama bulunamadı. \"Uygulama Yükleyicisi\" ile gelir: Microsoft Store'dan yükleyin veya güncelleyin.", tw: "更新需要 winget，但找不到。它隨附於「應用程式安裝程式」：請從 Microsoft Store 安裝或更新。", ko: "업데이트에는 winget이 필요하지만 없습니다. \"앱 설치 관리자\"에 포함되어 있으니 Microsoft Store에서 설치하거나 업데이트하세요.", uk: "Для оновлення потрібен winget, а його немає. Він входить до «Інсталятора застосунків»: встановіть або оновіть його в Microsoft Store."));
    };
    let ask = t!("Проверить обновления? winget обратится по сети к своим источникам (Microsoft Store и репозиторий winget). Нажимая «Да», вы принимаете условия этих источников.", "Check for updates? winget will contact its sources over the network (the Microsoft Store and the winget repository). \"Yes\" also accepts the terms of those sources.", ja: "更新を確認しますか? winget はネットワーク経由でソース (Microsoft Store と winget リポジトリ) に接続します。「はい」はそれらのソースの利用条件への同意を含みます。", pt: "Verificar atualizações? O winget vai acessar as fontes dele pela rede (Microsoft Store e repositório winget). \"Sim\" também aceita os termos dessas fontes.", zh: "检查更新吗？winget 将通过网络访问其源（Microsoft Store 和 winget 仓库）。选择“是”即接受这些源的条款。", es: "¿Buscar actualizaciones? winget contactará por red con sus orígenes (Microsoft Store y el repositorio winget). «Sí» también acepta las condiciones de esos orígenes.", de: "Nach Updates suchen? winget verbindet sich über das Netzwerk mit seinen Quellen (Microsoft Store und winget-Repository). „Ja“ akzeptiert auch die Bedingungen dieser Quellen.", fr: "Rechercher des mises à jour ? winget contactera ses sources par le réseau (Microsoft Store et dépôt winget). « Oui » accepte aussi les conditions de ces sources.", tr: "Güncellemeler denetlensin mi? winget ağ üzerinden kaynaklarına bağlanır (Microsoft Store ve winget deposu). \"Evet\" bu kaynakların koşullarını da kabul eder.", tw: "要檢查更新嗎？winget 會透過網路連線到它的來源（Microsoft Store 與 winget 存放庫）。選「是」亦表示接受這些來源的條款。", ko: "업데이트를 확인하시겠습니까? winget이 네트워크를 통해 원본(Microsoft Store 및 winget 리포지토리)에 연결합니다. \"예\"를 누르면 해당 원본의 약관에도 동의합니다.", uk: "Перевірити оновлення? winget звернеться по мережі до своїх джерел (Microsoft Store і репозиторій winget). «Так» означає також згоду з умовами цих джерел.");
    if !confirm(owner, ask) {
        return;
    }
    run(owner, exe);
}

fn run(owner: HWND, exe: std::path::PathBuf) {
    let cols = [
        (t!("Название", "Name", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Назва"), 220),
        ("ID", 200),
        (t!("Сейчас", "Installed", ja: "現在", pt: "Instalada", zh: "当前版本", es: "Instalada", de: "Installiert", fr: "Installée", tr: "Yüklü", tw: "目前版本", ko: "현재", uk: "Зараз"), 90),
        (t!("Новая", "New", ja: "新バージョン", pt: "Nova", zh: "新版本", es: "Nueva", de: "Neu", fr: "Nouvelle", tr: "Yeni", tw: "新版本", ko: "새 버전", uk: "Нова"), 90),
        (t!("Результат", "Result", ja: "結果", pt: "Resultado", zh: "结果", es: "Resultado", de: "Ergebnis", fr: "Résultat", tr: "Sonuç", tw: "結果", ko: "결과", uk: "Результат"), 260),
    ];
    let sheet = Sheet::open(owner, t!("Обновления программ", "Program updates", ja: "プログラムの更新", pt: "Atualizações de programas", zh: "程序更新", es: "Actualizaciones de programas", de: "Programm-Updates", fr: "Mises à jour des programmes", tr: "Program güncellemeleri", tw: "程式更新", ko: "프로그램 업데이트", uk: "Оновлення програм"),
        t!("winget ищет обновления…", "winget is looking for updates…", ja: "winget が更新を確認しています…", pt: "O winget está procurando atualizações…", zh: "winget 正在查找更新…", es: "winget está buscando actualizaciones…", de: "winget sucht nach Updates…", fr: "winget recherche des mises à jour…", tr: "winget güncellemeleri arıyor…", tw: "winget 正在尋找更新…", ko: "winget이 업데이트를 찾는 중…", uk: "winget шукає оновлення…"), &cols,
        &[(ALL, t!("Все / ничего", "All / none", ja: "すべて選択/解除", pt: "Tudo / nada", zh: "全选/全不选", es: "Todo / nada", de: "Alle / keine", fr: "Tout / rien", tr: "Tümü / hiçbiri", tw: "全選/全不選", ko: "전체/해제", uk: "Усе / нічого")),
          (START, t!("Обновить отмеченные", "Update selected", ja: "選択した項目を更新", pt: "Atualizar marcados", zh: "更新所选项", es: "Actualizar marcados", de: "Ausgewählte aktualisieren", fr: "Mettre à jour la sélection", tr: "Seçilenleri güncelle", tw: "更新所選項目", ko: "선택 항목 업데이트", uk: "Оновити позначені")),
          (STOP, t!("Остановить после этой", "Stop after this one", ja: "この項目の後で中止", pt: "Parar após este", zh: "完成当前项后停止", es: "Parar tras este", de: "Nach diesem anhalten", fr: "Arrêter après celui-ci", tr: "Bundan sonra dur", tw: "完成目前項目後停止", ko: "이 항목 후 중지", uk: "Зупинити після цієї")),
          (CLOSE, t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", ko: "닫기", uk: "Закрити"))]);
    table::checkboxes(sheet.list);
    buttons(&sheet, false, 0);
    let window = sheet.h as isize;
    let looker = exe.clone();
    thread::spawn(move || {
        post(window, Msg::Updates(winget::list(&looker)));
    });

    let mut rows: Vec<Update> = Vec::new();
    let stop = Arc::new(AtomicBool::new(false));
    let (mut running, mut leave) = (false, false);
    loop {
        match sheet.next() {
            Event::Work(Msg::Updates(Ok(found))) => {
                rows = found;
                for (i, u) in rows.iter().enumerate() {
                    let note = if u.can_update() { "" } else { t!("идентификатор обрезан: обновите через winget", "the id is cut off: update it with winget itself", ja: "ID が省略されています。winget で直接更新してください", pt: "ID cortado: atualize pelo próprio winget", zh: "ID 被截断：请直接用 winget 更新", es: "ID cortado: actualízalo con winget", de: "ID abgeschnitten: direkt mit winget aktualisieren", fr: "identifiant tronqué : mettez à jour avec winget", tr: "kimlik kesilmiş: winget ile güncelleyin", tw: "識別碼被截斷：請直接用 winget 更新", ko: "ID가 잘렸습니다: winget에서 직접 업데이트하세요", uk: "ідентифікатор обрізано: оновіть через winget") };
                    table::add(sheet.list, i, 0, &[&u.name, &u.id, &u.current, &u.available, note]);
                }
                let n = rows.len();
                set_intro(&sheet, &if n == 0 {
                    t!("winget не нашёл обновлений.", "winget found no updates.", ja: "更新は見つかりませんでした。", pt: "O winget não encontrou atualizações.", zh: "winget 未找到更新。", es: "winget no encontró actualizaciones.", de: "winget hat keine Updates gefunden.", fr: "winget n’a trouvé aucune mise à jour.", tr: "winget güncelleme bulamadı.", tw: "winget 找不到更新。", ko: "업데이트가 없습니다.", uk: "winget не знайшов оновлень.").to_string()
                } else {
                    tf!("Найдено обновлений: {n}. Отметьте нужные и нажмите «Обновить отмеченные»: они устанавливаются по одному.", "Updates found: {n}. Tick those you want and press \"Update selected\": they are installed one at a time.", ja: "更新が {n} 件あります。必要なものにチェックを入れて「選択した項目を更新」を押すと、1 つずつインストールします。", pt: "Atualizações encontradas: {n}. Marque as que quiser e pressione \"Atualizar marcados\": são instaladas uma de cada vez.", zh: "找到 {n} 个更新。勾选需要的项目，然后点击“更新所选项”：将逐个安装。", es: "Actualizaciones encontradas: {n}. Marca las que quieras y pulsa «Actualizar marcados»: se instalan de una en una.", de: "Gefundene Updates: {n}. Haken Sie die gewünschten an und drücken Sie „Ausgewählte aktualisieren“: Sie werden nacheinander installiert.", fr: "Mises à jour trouvées : {n}. Cochez celles voulues puis « Mettre à jour la sélection » : elles sont installées une par une.", tr: "Bulunan güncelleme: {n}. İstediklerinizi işaretleyip \"Seçilenleri güncelle\"ye basın: teker teker yüklenir.", tw: "找到 {n} 個更新。勾選要更新的項目後按「更新所選項目」，會逐一安裝。", ko: "업데이트 {n}개를 찾았습니다. 원하는 항목을 선택하고 \"선택 항목 업데이트\"를 누르면 하나씩 설치합니다.", uk: "Знайдено оновлень: {n}. Позначте потрібні й натисніть «Оновити позначені»: вони встановлюються по одному.")
                });
                buttons(&sheet, false, n);
            }
            Event::Work(Msg::Updates(Err(why))) => set_intro(&sheet, &tf!("winget не смог проверить обновления: {why}", "winget could not check for updates: {why}", ja: "winget は更新を確認できませんでした: {why}", pt: "O winget não conseguiu verificar atualizações: {why}", zh: "winget 无法检查更新：{why}", es: "winget no pudo buscar actualizaciones: {why}", de: "winget konnte nicht nach Updates suchen: {why}", fr: "winget n’a pas pu rechercher les mises à jour : {why}", tr: "winget güncellemeleri denetleyemedi: {why}", tw: "winget 無法檢查更新：{why}", ko: "winget이 업데이트를 확인할 수 없습니다: {why}", uk: "winget не зміг перевірити оновлення: {why}")),
            Event::Click(ALL) if !running => {
                let on = chosen(&sheet, &rows).len() < rows.iter().filter(|u| u.can_update()).count();
                for (i, u) in rows.iter().enumerate() {
                    if let Some(at) = table::find(sheet.list, i) {
                        table::set_checked(sheet.list, at, on && u.can_update());
                    }
                }
            }
            Event::Click(START) if !running => {
                let todo = chosen(&sheet, &rows);
                if todo.is_empty() {
                    continue;
                }
                let n = todo.len();
                let ask = tf!("Обновить программы: {n}? Нажимая «Да», вы принимаете лицензии этих пакетов. Программы могут закрыться, а установщики — запросить права администратора.", "Update {n} program(s)? \"Yes\" accepts the license agreements of these packages. Programs may be closed, and installers may ask for an administrator.", ja: "{n} 個のプログラムを更新しますか?「はい」はこれらのパッケージのライセンス条項への同意です。プログラムが終了したり、インストーラーが管理者権限を求めたりすることがあります。", pt: "Atualizar {n} programa(s)? \"Sim\" aceita os contratos de licença desses pacotes. Programas podem ser fechados e instaladores podem pedir um administrador.", zh: "要更新 {n} 个程序吗？选择“是”即接受这些软件包的许可协议。程序可能会被关闭，安装程序可能要求管理员权限。", es: "¿Actualizar {n} programa(s)? «Sí» acepta los acuerdos de licencia de esos paquetes. Puede que se cierren programas y que los instaladores pidan un administrador.", de: "{n} Programm(e) aktualisieren? „Ja“ akzeptiert die Lizenzbedingungen dieser Pakete. Programme werden eventuell geschlossen, und Installer können nach einem Administrator fragen.", fr: "Mettre à jour {n} programme(s) ? « Oui » accepte les contrats de licence de ces paquets. Des programmes peuvent être fermés et les installateurs demander un administrateur.", tr: "{n} program güncellensin mi? \"Evet\" bu paketlerin lisans sözleşmelerini kabul eder. Programlar kapatılabilir ve yükleyiciler yönetici izni isteyebilir.", tw: "要更新 {n} 個程式嗎？選「是」即接受這些套件的授權條款。程式可能會被關閉，安裝程式可能要求系統管理員權限。", ko: "프로그램 {n}개를 업데이트하시겠습니까? \"예\"를 누르면 해당 패키지의 사용권 계약에 동의합니다. 프로그램이 종료될 수 있고 설치 프로그램이 관리자 권한을 요청할 수 있습니다.", uk: "Оновити програм: {n}? «Так» означає згоду з ліцензіями цих пакетів. Програми можуть закритися, а інсталятори — попросити права адміністратора.");
                if !confirm(sheet.h, &ask) {
                    continue;
                }
                running = true;
                stop.store(false, Ordering::Relaxed);
                buttons(&sheet, true, rows.len());
                unsafe { SetFocus(sheet.list) }; // the button that had it is grey now
                let waiting = t!("В очереди", "Waiting", ja: "待機中", pt: "Aguardando", zh: "等待中", es: "En espera", de: "Wartet", fr: "En attente", tr: "Bekliyor", tw: "等待中", ko: "대기 중", uk: "У черзі");
                todo.iter().for_each(|&i| result(&sheet, i, waiting));
                let jobs: Vec<(usize, String)> = todo.iter().map(|&i| (i, rows[i].id.clone())).collect();
                let (exe, stop) = (exe.clone(), stop.clone());
                thread::spawn(move || {
                    for (i, id) in jobs {
                        if stop.load(Ordering::Relaxed) {
                            post(window, Msg::UpdateSkipped(i));
                            continue;
                        }
                        post(window, Msg::UpdateStarted(i));
                        post(window, Msg::UpdateDone(i, winget::upgrade(&exe, &id)));
                    }
                    post(window, Msg::UpdatesEnd);
                });
            }
            Event::Work(Msg::UpdateStarted(i)) => result(&sheet, i, t!("Обновляется…", "Updating…", ja: "更新中…", pt: "Atualizando…", zh: "正在更新…", es: "Actualizando…", de: "Wird aktualisiert…", fr: "Mise à jour…", tr: "Güncelleniyor…", tw: "更新中…", ko: "업데이트 중…", uk: "Оновлюється…")),
            Event::Work(Msg::UpdateSkipped(i)) => result(&sheet, i, t!("Пропущено", "Not run", ja: "実行していません", pt: "Não executado", zh: "未执行", es: "No ejecutado", de: "Nicht ausgeführt", fr: "Non exécuté", tr: "Çalıştırılmadı", tw: "未執行", ko: "실행 안 함", uk: "Пропущено")),
            Event::Work(Msg::UpdateDone(i, done)) => match done {
                Ok(()) => {
                    result(&sheet, i, t!("Обновлено", "Updated", ja: "更新しました", pt: "Atualizado", zh: "已更新", es: "Actualizado", de: "Aktualisiert", fr: "Mis à jour", tr: "Güncellendi", tw: "已更新", ko: "업데이트됨", uk: "Оновлено"));
                    if let Some(at) = table::find(sheet.list, i) {
                        table::set_checked(sheet.list, at, false);
                    }
                }
                Err(why) => result(&sheet, i, &why),
            },
            Event::Work(Msg::UpdatesEnd) => {
                running = false;
                buttons(&sheet, false, rows.len());
                if leave {
                    break;
                }
            }
            // closing the window in the middle means: finish the one under way, then close
            Event::Click(id @ (STOP | CLOSE)) if running => {
                stop.store(true, Ordering::Relaxed);
                leave |= id == CLOSE;
                unsafe { EnableWindow(GetDlgItem(sheet.h, STOP as i32), 0) };
                set_intro(&sheet, t!("Остановка: текущая программа доустановится, остальные не начнутся.", "Stopping: the current program is finished, the rest are not started.", ja: "中止します。現在のプログラムは完了し、残りは開始しません。", pt: "Parando: o programa atual será concluído e os demais não serão iniciados.", zh: "正在停止：当前程序会完成，其余不再开始。", es: "Deteniendo: el programa actual termina y los demás no se inician.", de: "Wird angehalten: Das laufende Programm wird fertig, die übrigen werden nicht gestartet.", fr: "Arrêt : le programme en cours se termine, les autres ne démarrent pas.", tr: "Durduruluyor: geçerli program tamamlanır, diğerleri başlatılmaz.", tw: "停止中：目前的程式會完成，其餘不再開始。", ko: "중지 중: 현재 프로그램은 완료하고 나머지는 시작하지 않습니다.", uk: "Зупинка: поточна програма довстановиться, решта не почнуться."));
            }
            Event::Click(CLOSE) => break,
            Event::Quit => {
                stop.store(true, Ordering::Relaxed);
                break;
            }
            _ => {}
        }
    }
}

//! Hit testing, clicks and the window procedure.
use super::*;

/// Clickable thing under the cursor (ID_*). While a panel is up only its buttons count; while a job runs nothing does.
pub(crate) unsafe fn hit(hwnd: HWND, lp: isize) -> Option<usize> {
    let (x, y) = ((lp & 0xFFFF) as i16 as f32, ((lp >> 16) & 0xFFFF) as i16 as f32);
    let mut rc: RECT = zeroed();
    let s = scale();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right as f32 / s;
    let inside = |b: Box4| x >= b[0] * s && x <= b[2] * s && y >= b[1] * s && y <= b[3] * s;
    if SETTINGS.get().is_some() {
        let (_, _, closeb) = settings_boxes(w);
        return if inside(switch_box(w)) { Some(ID_SWITCH) } else if inside(closeb) { Some(ID_CANCEL) } else { None };
    }
    if DIALOG.with_borrow(|d| d.is_some()) {
        let (_, cancel, ok) = dialog_boxes(w);
        return if inside(ok) { Some(ID_OK) } else if inside(cancel) { Some(ID_CANCEL) } else { None };
    }
    if BUSY.load(Relaxed) {
        return None;
    }
    if inside(lang_box()) {
        return Some(ID_LANG);
    }
    if update::NEWER.lock().unwrap().is_some() && inside(update_box()) {
        return Some(ID_UPDATE);
    }
    if PAGE.get() == 0 && update::NEWER.lock().unwrap().is_none() && PREVIOUS.lock().unwrap().is_some() && inside(update_box()) {
        return Some(ID_GO_BACK);
    }
    let n_inst = rows().any(|i| INSTALLED[i].load(Relaxed));
    match PAGE.get() {
        0 => {
            let upd = UPD_ONLY.get();
            if let Some(i) = desk::gear_at(inside).filter(|_| !upd) {
                return Some(ID_GEAR + i);
            }
            if let Some(i) = desk::part_at(inside) {
                return (!upd || STALE[i].load(Relaxed)).then_some(ID_CHECK + i);
            }
            if !upd && n_inst && inside(rollback_box()) {
                return Some(ID_ROLLBACK);
            }
            if !upd && n_inst && winrust_common::shortcuts::tool_exe().is_some() && inside(shortcuts_box()) {
                return Some(ID_SHORTCUTS);
            }
            if !upd && !n_inst && inside(wide_link_box()) {
                return Some(ID_TRY);
            }
            if inside(back_box()) {
                return desk::secondary().map(|(id, _)| id);
            }
            (inside(primary_box()) && desk::primary().1 != 3).then_some(ID_MAIN)
        }
        3 => {
            // a failed component shows its own error when pointed at
            if let Some(i) = desk::part_at(inside) {
                return RESULTS.lock().unwrap().iter().any(|r| r.0 == i && r.2.is_some()).then_some(ID_CHECK + i);
            }
            if show_default_link() && inside(wide_link_box()) {
                return Some(ID_DEFAULT_APPS);
            }
            if inside(back_box()) {
                return Some(ID_BACK);
            }
            inside(primary_box()).then_some(ID_MAIN)
        }
        _ => None,
    }
}

/// Runs `job` off the UI thread; its Ok/Err text becomes the status line and the done page follows. `which` = plugin
/// index, n = rollback.
pub(crate) unsafe fn click(hwnd: HWND, id: usize) {
    if let Some(i) = SETTINGS.get() {
        if id == ID_SWITCH && PLUGINS[i].name == "rust-search" {
            switch_windows_search(hwnd);
        } else if id == ID_SWITCH {
            if let Err(e) = set_od_hidden(!od_hidden()) {
                *MSG.lock().unwrap() = (tf!("Ошибка: {e}", "Error: {e}", ja: "エラー: {e}", pt: "Erro: {e}", zh: "错误：{e}", es: "Error: {e}", de: "Fehler: {e}", fr: "Erreur : {e}", tr: "Hata: {e}", tw: "錯誤：{e}", uk: "Помилка: {e}"), false);
            }
        } else if id == ID_CANCEL {
            SETTINGS.set(None);
        }
        HOVER.set(None);
        InvalidateRect(hwnd, null(), 0);
        return;
    }
    if id == ID_OK || id == ID_CANCEL {
        return close_dialog(hwnd, id == ID_OK);
    }
    if BUSY.load(Relaxed) {
        return;
    }
    let repaint = || InvalidateRect(hwnd, null(), 0);
    match (PAGE.get(), id) {
        (_, ID_LANG) => {
            open_lang_list(hwnd);
            HOVER.set(None);
            repaint();
        }
        (_, ID_UPDATE) => {
            let _ = Command::new(winrust_common::launch::system_program("explorer.exe")).arg(format!("{}/latest", update::BASE)).spawn();
        }
        (0, ID_GO_BACK) => {
            let Some(v) = PREVIOUS.lock().unwrap().clone() else { return };
            ask(hwnd, Dialog { title: format!("{}?", i18n::install::go_back_label(&v)), text: i18n::install::go_back_text(&v), ok: i18n::install::go_back_label(&v), danger: false, act: Act::GoBack });
        }
        (_, ID_SHORTCUTS) => {
            let _ = winrust_common::shortcuts::open_tool(None);
        }
        (0, ID_UPD_PAGE) => {
            open_update_page();
            repaint();
        }
        (0, ID_MAIN) if !UPD_ONLY.get() && diff() == (vec![], vec![]) && any_stale() => {
            open_update_page();
            repaint();
        }
        (0, ID_TRY) => {
            // its own process: the trial outlives this window and always puts the taskbar back
            match env::current_exe().and_then(|e| Command::new(e).arg("try").spawn()) {
                Ok(_) => { ShowWindow(hwnd, SW_MINIMIZE); }
                Err(e) => *MSG.lock().unwrap() = (tf!("Ошибка: {e}", "Error: {e}", ja: "エラー: {e}", pt: "Erro: {e}", zh: "错误：{e}", es: "Error: {e}", de: "Fehler: {e}", fr: "Erreur : {e}", tr: "Hata: {e}", tw: "錯誤：{e}", uk: "Помилка: {e}"), false),
            }
            repaint();
        }
        (0, ID_ROLLBACK) => {
            let all = names(&(0..PLUGINS.len()).filter(|&i| INSTALLED[i].load(Relaxed)).collect::<Vec<_>>());
            ask(hwnd, Dialog {
            title: t!("Вернуть Windows как было?", "Restore Windows?", ja: "Windows を元に戻す?", pt: "Restaurar o Windows?", zh: "恢复 Windows？", es: "¿Restaurar Windows?", de: "Windows wiederherstellen?", fr: "Restaurer Windows ?", tr: "Windows'u geri yükle?", tw: "還原 Windows？", ko: "Windows 되돌리기?", uk: "Повернути Windows?").into(),
            text: tf!("Все компоненты WinRust будут удалены: {all}.\n\nВернутся панель задач, Проводник, диспетчер задач и остальные программы Windows, а также значения, которые WinRust изменил. Затем проверяется, что ничего не осталось.\n\nВаши файлы, заметки и настройки программ остаются. Приложения, удалённые компонентом «Удалить приложения», не вернутся: они есть в Microsoft Store.", "All WinRust components will be removed: {all}.\n\nThe taskbar, Explorer, Task Manager and the other programs of Windows come back, and so does every value WinRust changed. Then it is checked that nothing is left.\n\nYour files, notes and program settings stay. Apps removed with 'Remove apps' do not come back: they are in the Microsoft Store.", ja: "WinRust のすべてのコンポーネントが削除されます: {all}。\n\nタスクバー、エクスプローラー、タスク マネージャーなど Windows 標準のプログラムと、WinRust が変更した値が元に戻ります。その後、何も残っていないことを確認します。\n\nファイル、ノート、プログラムの設定は残ります。「アプリを削除」で削除したアプリは戻りません。Microsoft Store から入手できます。", pt: "Todos os componentes do WinRust serão removidos: {all}.\n\nA barra de tarefas, o Explorador, o Gerenciador de Tarefas e os outros programas do Windows voltam, assim como cada valor que o WinRust alterou. Depois é verificado se não sobrou nada.\n\nSeus arquivos, notas e configurações dos programas ficam. Os apps removidos com “Remover apps” não voltam: eles estão na Microsoft Store.", zh: "将移除所有 WinRust 组件：{all}。\n\n任务栏、资源管理器、任务管理器及其他 Windows 自带程序会恢复，WinRust 更改过的值也会还原。随后会检查是否有残留。\n\n您的文件、笔记和程序设置会保留。用“删除应用”移除的应用不会恢复，可从 Microsoft Store 重新安装。", es: "Se quitarán todos los componentes de WinRust: {all}.\n\nVuelven la barra de tareas, el Explorador, el Administrador de tareas y los demás programas de Windows, y también cada valor que WinRust cambió. Después se comprueba que no quede nada.\n\nSus archivos, notas y ajustes de los programas se quedan. Las apps quitadas con «Quitar apps» no vuelven: están en Microsoft Store.", de: "Alle WinRust-Komponenten werden entfernt: {all}.\n\nTaskleiste, Explorer, Task-Manager und die übrigen Programme von Windows kommen zurück, ebenso jeder Wert, den WinRust geändert hat. Danach wird geprüft, ob nichts übrig ist.\n\nIhre Dateien, Notizen und Programmeinstellungen bleiben. Mit „Apps entfernen“ gelöschte Apps kommen nicht zurück: Es gibt sie im Microsoft Store.", fr: "Tous les composants de WinRust seront supprimés : {all}.\n\nLa barre des tâches, l’Explorateur, le Gestionnaire des tâches et les autres programmes de Windows reviennent, ainsi que chaque valeur modifiée par WinRust. Il est ensuite vérifié qu’il ne reste rien.\n\nVos fichiers, notes et réglages des programmes restent. Les applications supprimées avec « Supprimer des applications » ne reviennent pas : elles sont dans le Microsoft Store.", tr: "Tüm WinRust bileşenleri kaldırılacak: {all}.\n\nGörev çubuğu, Gezgin, Görev Yöneticisi ve Windows'un diğer programları, WinRust'un değiştirdiği her değerle birlikte geri gelir. Ardından geriye bir şey kalmadığı denetlenir.\n\nDosyalarınız, notlarınız ve program ayarlarınız kalır. “Uygulamaları kaldır” ile silinen uygulamalar geri gelmez: Microsoft Store'dadır.", tw: "將移除所有 WinRust 元件：{all}。\n\n工作列、檔案總管、工作管理員及其他 Windows 內建程式會恢復，WinRust 變更過的值也會還原。接著會檢查是否有殘留。\n\n您的檔案、筆記和程式設定會保留。以「移除應用程式」移除的應用程式不會恢復，可從 Microsoft Store 重新安裝。", ko: "모든 WinRust 구성 요소가 제거됩니다: {all}.\n\n작업 표시줄, 탐색기, 작업 관리자 등 Windows 프로그램과 WinRust가 변경한 값이 모두 돌아옵니다. 그런 다음 남은 것이 없는지 확인합니다.\n\n파일, 노트, 프로그램 설정은 그대로 유지됩니다. '앱 제거'로 삭제한 앱은 돌아오지 않으며 Microsoft Store에 있습니다.", uk: "Усі компоненти WinRust буде видалено: {all}.\n\nПовернуться панель завдань, Провідник, диспетчер завдань та інші програми Windows, а також кожне значення, яке змінив WinRust. Потім перевіряється, що нічого не лишилося.\n\nВаші файли, нотатки та налаштування програм залишаються. Застосунки, вилучені компонентом «Видалити застосунки», не повернуться: вони є в Microsoft Store."),
            ok: t!("Вернуть Windows как было", "Restore Windows", ja: "Windows を元に戻す", pt: "Restaurar o Windows", zh: "恢复 Windows", es: "Restaurar Windows", de: "Windows wiederherstellen", fr: "Restaurer Windows", tr: "Windows'u geri yükle", tw: "還原 Windows", ko: "Windows 되돌리기", uk: "Повернути Windows").into(),
            danger: true,
            act: Act::Rollback,
            });
        }
        (0, ID_BACK) => {
            UPD_ONLY.set(false);
            HOVER.set(None);
            repaint();
        }
        (0, i) if (ID_GEAR..ID_CHECK).contains(&i) => {
            SETTINGS.set(Some(i - ID_GEAR));
            HOVER.set(None);
            repaint();
        }
        (0, i) if i >= ID_CHECK && UPD_ONLY.get() => {
            let i = i - ID_CHECK;
            if STALE[i].load(Relaxed) {
                PICK[i].fetch_xor(true, Relaxed);
            }
            repaint();
        }
        (0, ID_MAIN) if UPD_ONLY.get() => {
            ask(hwnd, Dialog {
                title: t!("Обновить выбранные?", "Update the selected?", ja: "選択したものを更新しますか?", pt: "Atualizar os selecionados?", zh: "更新所选项目？", es: "¿Actualizar lo seleccionado?", tw: "要更新所選項目嗎？", uk: "Оновити вибрані?").into(),
                text: tf!("Будут обновлены из этой версии установщика: {}. Остальные компоненты не трогаются, настройки сохраняются.", "Updated from this installer: {}. The other components are left alone, settings are kept.", ja: "このインストーラーから更新: {}。他のコンポーネントは変更されず、設定は保持されます。", pt: "Atualizados a partir deste instalador: {}. Os outros componentes ficam como estão, as configurações são mantidas.", zh: "将用此安装程序更新：{}。其他组件保持不变，设置会保留。", es: "Actualizado desde este instalador: {}. Los demás componentes se dejan como están, la configuración se conserva.", tw: "將由此安裝程式更新：{}。其他元件保持不變，設定將會保留。", uk: "Буде оновлено з цієї версії інсталятора: {}. Інші компоненти залишаться без змін, налаштування збережуться.", names(&picked())),
                ok: t!("Обновить", "Update", ja: "更新", pt: "Atualizar", zh: "更新", es: "Actualizar", tw: "更新", uk: "Оновити").into(),
                danger: false,
                act: Act::UpdatePicked,
            })
        }
        (0, i) if i >= ID_CHECK => {
            let i = i - ID_CHECK;
            if !locked(i) {
                MSG.lock().unwrap().0.clear(); // an old error would hide what the choice does
                let on = !SELECTED[i].fetch_xor(true, Relaxed);
                let links: Vec<_> = linked(PLUGINS[i].name, on).iter().filter_map(|&(other, v)| Some((PLUGINS.iter().position(|p| p.name == other)?, v))).collect();
                let (set, memory) = drag(DRAGGED.get(), i, &links, |o| SELECTED[o].load(Relaxed));
                for (o, v) in set.into_iter().flatten() {
                    SELECTED[o].store(v, Relaxed);
                }
                DRAGGED.set(memory);
            }
            repaint();
        }
        (0, ID_MAIN) => {
            let (rm, add) = diff();
            if rm.is_empty() && add.iter().all(|&i| replaces_nothing(PLUGINS[i].name)) {
                let h = hwnd as isize;
                return start(hwnd, STARTING, move || apply(h)); // nothing in Windows changes: no questions
            }
            let mut text = String::new();
            if !add.is_empty() {
                text.push_str(&tf!("Будет установлено: {}.", "To be installed: {}.", ja: "インストールされるもの: {}。", pt: "Serão instalados: {}.", zh: "将安装：{}。", es: "Se instalará: {}.", de: "Wird installiert: {}.", fr: "À installer : {}.", tr: "Yüklenecek: {}.", tw: "將安裝：{}。", uk: "Буде встановлено: {}.", names(&add)));
            }
            if !rm.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&tf!("Будет удалено: {} (вернутся стандартные части Windows).", "To be removed: {} (the stock Windows parts come back).", ja: "削除されるもの: {} (Windows 標準の部品が元に戻ります)。", pt: "Serão removidos: {} (as partes originais do Windows voltam).", zh: "将移除：{}（系统自带的 Windows 部件会恢复）。", es: "Se quitará: {} (vuelven las partes originales de Windows).", de: "Wird entfernt: {} (die Standardteile von Windows kommen zurück).", fr: "À supprimer : {} (les composants Windows d’origine seront restaurés).", tr: "Kaldırılacak: {} (Windows'un kendi bileşenleri geri gelir).", tw: "將移除：{}（Windows 原廠元件將會還原）。", uk: "Буде видалено: {} (повернуться стандартні компоненти Windows).", names(&rm)));
            }
            // what the big ones change gets its own warning
            let mut big: Vec<usize> = add.iter().copied().filter(|&i| PLUGINS[i].name == RUST_EXPLORER || !PLUGINS[i].bulk).collect();
            big.sort_by_key(|&i| PLUGINS[i].name != "purge"); // the one that cannot be undone is read first
            for i in big {
                text.push_str(&format!("\n\n{}: {}", PLUGINS[i].title.get(), PLUGINS[i].warn.get()));
                if let Some(note) = (PLUGINS[i].name == RUST_EXPLORER).then(rx_guests_note).flatten() {
                    text.push_str(&format!("\n{note}"));
                }
            }
            if !add.is_empty() {
                text.push_str(t!("\n\nТочка восстановления создаётся, если включена защита системы.", "\n\nA restore point is made if System Protection is on.", ja: "\n\nシステムの保護が有効なら復元ポイントを作成します。", pt: "\n\nUm ponto de restauração é criado se a Proteção do Sistema estiver ativa.", zh: "\n\n如果已开启系统保护，安装前会创建还原点。", es: "\n\nSe crea un punto de restauración si la Protección del sistema está activada.", de: "\n\nEin Wiederherstellungspunkt wird erstellt, wenn der Systemschutz aktiviert ist.", fr: "\n\nUn point de restauration est créé si la protection du système est activée.", tr: "\n\nSistem Koruması açıksa geri yükleme noktası oluşturulur.", tw: "\n\n如果已開啟系統保護，將會建立還原點。", uk: "\n\nТочка відновлення створюється, якщо увімкнено захист системи."));
            }
            let purge = add.iter().any(|&i| PLUGINS[i].name == "purge");
            let (title, ok, danger) = if purge {
                (t!("Удалить приложения навсегда?", "Remove apps for good?", ja: "アプリを完全に削除しますか?", pt: "Remover os apps de vez?", zh: "永久删除应用？", es: "¿Quitar las aplicaciones para siempre?", de: "Apps dauerhaft entfernen?", fr: "Supprimer définitivement les applications ?", tr: "Uygulamalar kalıcı olarak silinsin mi?", tw: "要永久移除應用程式嗎？", uk: "Видалити програми назавжди?"), t!("Удалить навсегда", "Remove for good", ja: "完全に削除", pt: "Remover de vez", zh: "永久删除", es: "Quitar para siempre", de: "Dauerhaft entfernen", fr: "Supprimer définitivement", tr: "Kalıcı olarak sil", tw: "永久移除", uk: "Видалити назавжди"), true)
            } else if add.is_empty() {
                (t!("Удалить выбранное?", "Remove the selected?", ja: "選択したものを削除しますか?", pt: "Remover os selecionados?", zh: "移除所选项目？", es: "¿Quitar lo seleccionado?", de: "Auswahl entfernen?", fr: "Supprimer les éléments sélectionnés ?", tr: "Seçilenler kaldırılsın mı?", tw: "要移除選取的項目嗎？", uk: "Видалити вибране?"), t!("Удалить", "Remove", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", uk: "Видалити"), true)
            } else if rm.is_empty() {
                (t!("Установить выбранное?", "Install the selected?", ja: "選択したものをインストールしますか?", pt: "Instalar os selecionados?", zh: "安装所选项目？", es: "¿Instalar lo seleccionado?", de: "Auswahl installieren?", fr: "Installer les éléments sélectionnés ?", tr: "Seçilenler yüklensin mi?", tw: "要安裝選取的項目嗎？", uk: "Установити вибране?"), t!("Установить", "Install", ja: "インストール", pt: "Instalar", zh: "安装", es: "Instalar", de: "Installieren", fr: "Installer", tr: "Yükle", tw: "安裝", ko: "설치", uk: "Установити"), false)
            } else {
                (t!("Применить изменения?", "Apply the changes?", ja: "変更を適用しますか?", pt: "Aplicar as alterações?", zh: "应用更改？", es: "¿Aplicar los cambios?", de: "Änderungen anwenden?", fr: "Appliquer les modifications ?", tr: "Değişiklikler uygulansın mı?", tw: "要套用變更嗎？", uk: "Застосувати зміни?"), t!("Применить", "Apply", ja: "適用", pt: "Aplicar", zh: "应用", es: "Aplicar", de: "Anwenden", fr: "Appliquer", tr: "Uygula", tw: "套用", uk: "Застосувати"), false)
            };
            ask(hwnd, Dialog { title: title.into(), text, ok: ok.into(), danger, act: Act::InstallAll });
        }
        (3, ID_DEFAULT_APPS) => {
            // the installer runs elevated: explorer.exe opens Settings as the desktop user; one click there sets the default
            // RegisteredApplications keeps the English name in every UI language
            let uri = winrust_common::settings::default_apps_uri("WinRust Notepad");
            let _ = Command::new(winrust_common::launch::system_program("explorer.exe")).arg(uri).spawn();
        }
        (3, ID_BACK) => {
            reset_selection();
            MSG.lock().unwrap().0.clear();
            PAGE.set(0);
            HOVER.set(None);
            repaint();
        }
        (3, ID_MAIN) => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let h = hit(hwnd, lp);
            if h != HOVER.get() {
                HOVER.set(h);
                InvalidateRect(hwnd, null(), 0);
            }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), if HOVER.get().is_some() { IDC_HAND } else { IDC_ARROW }));
            return 1;
        }
        WM_MOUSELEAVE => {
            HOVER.set(None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONUP => {
            if let Some(i) = hit(hwnd, lp) {
                click(hwnd, i);
            }
        }
        WM_KEYDOWN if SETTINGS.get().is_some() && wp as u16 == VK_ESCAPE => {
            SETTINGS.set(None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_KEYDOWN if DIALOG.with_borrow(|d| d.is_some()) => match wp as u16 {
            VK_ESCAPE => close_dialog(hwnd, false),
            VK_RETURN if DIALOG.with_borrow(|d| d.as_ref().is_some_and(|d| !d.danger)) => close_dialog(hwnd, true), // a dangerous one needs the click

            _ => {}
        },
        WM_LANG_DONE => lang_changed(hwnd, wp != 0),
        WM_DONE => finished(hwnd),
        WM_TIMER if wp == 1 => {
            InvalidateRect(hwnd, null(), 0); // the progress page's animation
        }
        WM_CLOSE if BUSY.load(Relaxed) => {} // closing mid-install would leave the system half-changed
        WM_DESTROY => {
            LANG_OPEN.with(|o| {
                if let Some(h) = o.take() {
                    DestroyWindow(h);
                }
            });
            PostQuitMessage(0)
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

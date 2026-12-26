//! The chosen entry in words, painted under the list. Its command and buttons are controls (see layout).
use super::{STATE, layout::{measure, painted}, state::Row};
use crate::entry::{Target, trust::Sign};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{autostart::Source, style::{BAD, pal}, t, tf};
use winrust_gui::{anim, draw::{self, Font}, gui::*, theme};

const ICON_SIZE: i32 = 32;

/// Publisher and what its signature is worth.
fn publisher(r: &Row) -> String {
    let who = r.entry.publisher();
    let sign = match &r.entry.info.sign {
        _ if r.entry.file().is_none() => "",
        Sign::Pending => t!("подпись проверяется…", "checking the signature…", pt: "verificando a assinatura…", es: "comprobando la firma…", de: "Signatur wird geprüft …", fr: "vérification de la signature…", tw: "正在檢查簽章…", uk: "підпис перевіряється…"),
        Sign::By(_) => t!("подпись верна", "signature is valid", pt: "assinatura válida", es: "firma válida", de: "Signatur gültig", fr: "signature valide", tw: "簽章有效", uk: "підпис дійсний"),
        Sign::No => t!("без подписи: издателя подтвердить нельзя", "not signed: the publisher cannot be confirmed", pt: "sem assinatura: não é possível confirmar o editor", es: "sin firma: no se puede confirmar el editor", de: "nicht signiert: Herausgeber nicht bestätigt", fr: "non signé : l’éditeur ne peut pas être confirmé", tw: "未簽署：無法確認發行者", uk: "без підпису: видавця підтвердити не можна"),
        Sign::Broken => t!("подпись недействительна: файл изменён или сертификату нет доверия", "signature is not valid: the file was changed or its certificate is not trusted", pt: "assinatura inválida: o arquivo foi alterado ou o certificado não é confiável", es: "firma no válida: el archivo cambió o su certificado no es de confianza", de: "Signatur ungültig: Datei geändert oder Zertifikat nicht vertrauenswürdig", fr: "signature non valide : fichier modifié ou certificat non approuvé", tw: "簽章無效：檔案已變更或憑證不受信任", uk: "підпис недійсний: файл змінено або сертифікату немає довіри"),
        Sign::Unknown => t!("подпись проверить не удалось", "the signature could not be checked", pt: "não foi possível verificar a assinatura", es: "no se pudo comprobar la firma", de: "Signatur konnte nicht geprüft werden", fr: "la signature n’a pas pu être vérifiée", tw: "無法檢查簽章", uk: "підпис перевірити не вдалося"),
    };
    [who.as_str(), &r.entry.info.description, sign].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// What somebody should know before changing the entry.
fn remark(r: &Row) -> Option<String> {
    let (e, source) = (&r.entry, r.entry.item.source);
    if let Target::Missing(file) = &e.target {
        return Some(tf!("Файла нет: {file}. Запись ничего не запускает.", "The file is missing: {file}. The entry starts nothing.", pt: "O arquivo não existe: {file}. A entrada não inicia nada.", es: "Falta el archivo: {file}. La entrada no inicia nada.", de: "Die Datei fehlt: {file}. Der Eintrag startet nichts.", fr: "Fichier absent : {file}. L’entrée ne démarre rien.", tw: "檔案遺失：{file}。此項目不會啟動任何程式。", uk: "Файлу немає: {file}. Запис нічого не запускає."));
    }
    let s = match source {
        Source::Debugger if e.ours => t!("Так WinRust открывает свою программу вместо программы Windows. Меняется в установщике WinRust.", "This is how WinRust opens its own program instead of the one of Windows. The WinRust installer changes it.", pt: "É assim que o WinRust abre o próprio programa no lugar do programa do Windows. O instalador do WinRust altera isso.", es: "Así abre WinRust su propio programa en lugar del de Windows. Se cambia en el instalador de WinRust.", de: "So öffnet WinRust sein eigenes Programm statt des Windows-Programms. Das ändert der WinRust-Installer.", fr: "C’est ainsi que WinRust ouvre son propre programme à la place de celui de Windows. L’installateur de WinRust le modifie.", tw: "WinRust 以此開啟自己的程式來取代 Windows 的程式。請在 WinRust 安裝程式中變更。", uk: "Так WinRust відкриває свою програму замість програми Windows. Змінюється в інсталяторі WinRust."),
        Source::Debugger => t!("Вместо названной программы Windows запускает эту команду. Отсюда не меняется.", "Windows runs this command instead of the named program. It is not changed from here.", pt: "O Windows executa este comando no lugar do programa indicado. Não é alterado aqui.", es: "Windows ejecuta este comando en lugar del programa indicado. No se cambia desde aquí.", de: "Windows führt diesen Befehl statt des genannten Programms aus. Hier nicht änderbar.", fr: "Windows exécute cette commande à la place du programme indiqué. Non modifiable ici.", tw: "Windows 會執行此命令來取代所指的程式。無法從這裡變更。", uk: "Замість названої програми Windows запускає цю команду. Звідси не змінюється."),
        Source::Winlogon => t!("Обычно здесь стоят только программы самой Windows. Ошибка в этом месте не даст войти в систему, поэтому отсюда не меняется.", "Normally only programs of Windows itself stand here. A mistake here can lock you out, so it is not changed from here.", pt: "Normalmente só há programas do próprio Windows aqui. Um erro pode impedir o logon, por isso não é alterado aqui.", es: "Normalmente aquí solo hay programas del propio Windows. Un error puede impedir el inicio de sesión, por eso no se cambia desde aquí.", de: "Normalerweise stehen hier nur Programme von Windows. Ein Fehler kann die Anmeldung verhindern, daher hier nicht änderbar.", fr: "Normalement, seuls des programmes de Windows figurent ici. Une erreur peut empêcher l’ouverture de session ; non modifiable ici.", tw: "這裡通常只有 Windows 自己的程式。出錯可能導致無法登入，因此無法從這裡變更。", uk: "Зазвичай тут стоять лише програми самої Windows. Помилка в цьому місці не дасть увійти, тому звідси не змінюється."),
        Source::AppInit => t!("Эти библиотеки загружаются в каждую программу с окном. Отсюда не меняется.", "These libraries are loaded into every program with a window. It is not changed from here.", pt: "Estas bibliotecas são carregadas em todo programa com janela. Não é alterado aqui.", es: "Estas bibliotecas se cargan en cada programa con ventana. No se cambia desde aquí.", de: "Diese Bibliotheken werden in jedes Programm mit Fenster geladen. Hier nicht änderbar.", fr: "Ces bibliothèques sont chargées dans chaque programme à fenêtre. Non modifiable ici.", tw: "這些程式庫會載入每個有視窗的程式。無法從這裡變更。", uk: "Ці бібліотеки завантажуються в кожну програму з вікном. Звідси не змінюється."),
        s if s.policy() => t!("Задано политикой: меняет тот, кто её настроил", "Set by a policy: whoever made it can change it", pt: "Definido por uma política: quem a criou pode alterá-la", es: "Definido por una directiva: la cambia quien la creó", de: "Durch eine Richtlinie festgelegt: nur dort änderbar", fr: "Défini par une stratégie : à modifier par son auteur", tw: "由原則設定：只有設定者可以變更", uk: "Задано політикою: змінює той, хто її налаштував"),
        s if s.once() => t!("Запустится один раз при следующем входе и исчезнет", "Runs once at the next sign-in and then disappears", pt: "Executa uma vez no próximo logon e depois desaparece", es: "Se ejecuta una vez en el próximo inicio de sesión y desaparece", de: "Startet einmal bei der nächsten Anmeldung und verschwindet dann", fr: "S’exécute une fois à la prochaine ouverture de session, puis disparaît", tw: "下次登入時執行一次，然後消失", uk: "Запуститься один раз під час наступного входу та зникне"),
        Source::Package if e.locked => t!("Переключатель держит политика или само приложение", "The switch is held by a policy or by the app itself", pt: "A opção é controlada por uma política ou pelo próprio app", es: "El interruptor lo controla una directiva o la propia aplicación", de: "Der Schalter wird von einer Richtlinie oder der App selbst festgehalten", fr: "Le réglage est imposé par une stratégie ou par l’application", tw: "開關由原則或應用程式本身控制", uk: "Перемикач тримає політика або сам застосунок"),
        _ => return None,
    };
    Some(s.into())
}

fn lines(r: &Row) -> [String; 3] {
    [publisher(r), r.entry.item.source_label().into(), remark(r).unwrap_or_default()]
}

fn title_font() -> Font {
    Font::new(theme::ui_face(), 11, 600)
}

fn title_height() -> i32 {
    px(22)
}

fn indent() -> i32 {
    px(ICON_SIZE + 12)
}

/// Of the texts above the command, for a panel `room` wide inside.
pub fn height(h: HWND, room: i32) -> i32 {
    let line = measure(h, "Ag", 0).1 + px(3);
    let remark = STATE.with_borrow(|s| s.chosen().and_then(remark)).map_or(0, |r| measure(h, &r, room - indent()).1);
    px(10) + title_height() + line * 2 + remark.max(line)
}

fn nothing(count: usize, ready: bool) -> &'static str {
    match (ready, count) {
        (false, _) => t!("Загрузка…", "Loading…", pt: "Carregando…", es: "Cargando…", de: "Wird geladen…", fr: "Chargement…", tw: "載入中…", uk: "Завантаження…"),
        (_, 0) => t!("Здесь ничего нет. Измените поиск или место.", "Nothing here. Change the search or the place.", pt: "Nada aqui. Altere a pesquisa ou o local.", es: "Aquí no hay nada. Cambie la búsqueda o el lugar.", de: "Hier ist nichts. Suche oder Ort ändern.", fr: "Rien ici. Modifiez la recherche ou l’emplacement.", tw: "這裡沒有項目。請變更搜尋或位置。", uk: "Тут нічого немає. Змініть пошук або місце."),
        _ => t!("Выберите запись в списке", "Choose an entry in the list", pt: "Escolha uma entrada na lista", es: "Elija una entrada de la lista", de: "Wählen Sie einen Eintrag in der Liste", fr: "Choisissez une entrée dans la liste", tw: "請在清單中選擇項目", uk: "Виберіть запис у списку"),
    }
}

pub fn paint(dc: HDC) {
    let (p, r) = (pal(), painted().details);
    let back = draw::card();
    draw::round(dc, &r, if winrust_common::style::style().square() { 0 } else { px(12) }, back, Some(p.line));
    let plain = Font::new(theme::ui_face(), 9, 400);
    STATE.with_borrow(|s| {
        let Some(row) = s.chosen() else {
            return draw::text(dc, nothing(s.count(), s.ready), r, p.dim, &plain, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        };
        let left = r.left + px(8);
        let mut at = RECT { left: left + indent(), top: r.top + px(10), right: r.right - px(8), bottom: r.top + px(10) + title_height() };
        if row.entry.info.large != 0 {
            unsafe { DrawIconEx(dc, left, at.top + px(2), row.entry.info.large as HICON, px(ICON_SIZE), px(ICON_SIZE), 0, std::ptr::null_mut(), DI_NORMAL) };
        }
        draw::text(dc, &row.entry.title, at, p.text, &title_font(), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let line = draw::height(dc, "Ag", 0, &plain, DT_SINGLELINE) + px(3);
        let soft = anim::mix(p.text, back, 0.25);
        let bad = matches!(row.entry.info.sign, Sign::Broken);
        let [who, from, more] = lines(row);
        for (text, ink) in [(who, if bad { BAD } else { soft }), (from, soft)] {
            (at.top, at.bottom) = (at.bottom, at.bottom + line);
            draw::text(dc, &text, at, ink, &plain, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
        (at.top, at.bottom) = (at.bottom, r.bottom);
        draw::text(dc, &more, at, if row.entry.missing() { BAD } else { p.text }, &plain, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
    });
}

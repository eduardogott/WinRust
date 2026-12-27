//! Texts of the page "Settings backup".
use super::Part;
use winrust_common::backup::{EXT, Refused};

/// The page's name.
pub(crate) fn title() -> &'static str {
    t!("Копия настроек", "Settings backup", ja: "設定のバックアップ", zh: "设置备份", tr: "Ayar yedeği", ko: "설정 백업", pt: "Backup do WinRust", es: "Copia de ajustes", de: "Einstellungen sichern", fr: "Sauvegarde WinRust", tw: "設定備份", uk: "Копія налаштувань")
}

pub(super) fn intro() -> &'static str {
    t!("Все настройки программ WinRust в одном файле: на память или для другого ПК", "All settings of the WinRust programs in one file: to keep, or for another PC", pt: "Todas as configurações do WinRust em um arquivo: para guardar ou levar a outro PC", es: "Toda la configuración de WinRust en un archivo: para guardarla o llevarla a otro PC", de: "Alle Einstellungen von WinRust in einer Datei: zum Aufheben oder für einen neuen PC", fr: "Tous les paramètres de WinRust dans un fichier : à garder ou pour un autre PC", tw: "將所有 WinRust 程式的設定存成一個檔案：可保存或用於另一台電腦", uk: "Усі налаштування програм WinRust в одному файлі: на згадку або для іншого ПК")
}

pub(super) fn personal_text() -> &'static str {
    t!("Сохранять и личное", "Personal content too", pt: "Incluir também conteúdo pessoal", es: "Incluir también contenido personal", de: "Auch persönliche Inhalte", fr: "Inclure aussi le contenu personnel", tw: "同時包含個人內容", uk: "Зберігати й особисте")
}

pub(super) fn personal_about() -> &'static str {
    t!("Напоминания, свои выходные, календари, закреплённое в поиске. Файл сможет прочесть любой", "Reminders, days off, calendars, pins in search. Anyone who has the file can read them", pt: "Lembretes, folgas, calendários, itens fixados na pesquisa. Quem tiver o arquivo poderá lê-los", es: "Recordatorios, días libres, calendarios, lo anclado en la búsqueda. Cualquiera podrá leer el archivo", de: "Erinnerungen, freie Tage, Kalender, Angeheftetes der Suche. Wer die Datei hat, kann sie lesen", fr: "Rappels, jours de repos, calendriers, épingles de recherche. Quiconque a le fichier peut les lire", tw: "提醒、休假日、行事曆、搜尋中的釘選項目。取得檔案的人都能讀取", uk: "Нагадування, свої вихідні, календарі, закріплене в пошуку. Файл зможе прочитати будь-хто")
}

pub(super) fn save_text() -> &'static str {
    t!("Сохранить в файл…", "Save to a file…", pt: "Salvar em um arquivo…", es: "Guardar en un archivo…", de: "In Datei speichern …", fr: "Enregistrer dans un fichier…", tw: "儲存至檔案…", uk: "Зберегти у файл…")
}

pub(super) fn open_text() -> &'static str {
    t!("Восстановить из файла…", "Restore from a file…", pt: "Restaurar de um arquivo…", es: "Restaurar desde un archivo…", de: "Aus Datei wiederherstellen …", fr: "Restaurer depuis un fichier…", tw: "從檔案還原…", uk: "Відновити з файлу…")
}

/// For the file dialogs.
pub(super) fn filter() -> String {
    let what = t!("Настройки WinRust", "WinRust settings", pt: "Configurações do WinRust", es: "Configuración de WinRust", de: "WinRust-Einstellungen", fr: "Paramètres de WinRust", tw: "WinRust 設定", uk: "Налаштування WinRust");
    format!("{what} (*.{EXT})\0*.{EXT}")
}

/// The note at the top of the file.
pub(super) fn file_note() -> &'static str {
    t!("Настройки WinRust. Восстановить: Параметры > Копия настроек > Восстановить из файла", "Settings of WinRust. To restore: Settings > Settings backup > Restore from a file", pt: "Configurações do WinRust. Para restaurar: Configurações > Backup do WinRust > Restaurar de um arquivo", es: "Configuración de WinRust. Para restaurarla: Configuración > Copia de ajustes > Restaurar desde un archivo", de: "Einstellungen von WinRust. Wiederherstellen: Einstellungen > Einstellungen sichern > Aus Datei wiederherstellen", fr: "Paramètres de WinRust. Pour restaurer : Paramètres > Sauvegarde WinRust > Restaurer depuis un fichier", tw: "WinRust 設定。還原方式：設定 > 設定備份 > 從檔案還原", uk: "Налаштування WinRust. Відновити: Параметри > Копія налаштувань > Відновити з файлу")
}

pub(super) fn saved_text(count: usize, file: &str) -> String {
    tf!("Сохранено. Настроек, изменённых вами: {}. {}", "Saved. Settings you had changed: {}. {}", pt: "Salvo. Configurações que você alterou: {}. {}", es: "Guardado. Opciones que habías cambiado: {}. {}", de: "Gespeichert. Von dir geänderte Einstellungen: {}. {}", fr: "Enregistré. Paramètres que vous aviez modifiés : {}. {}", tw: "已儲存。您變更過的設定：{} 項。{}", uk: "Збережено. Налаштувань, змінених вами: {}. {}", count, file)
}

pub(super) fn not_saved() -> &'static str {
    t!("Не сохранено", "Not saved", pt: "Não foi salvo", es: "No se guardó", de: "Nicht gespeichert", fr: "Non enregistré", tw: "未儲存", uk: "Не збережено")
}

pub(super) fn not_opened() -> &'static str {
    t!("Файл не открыт", "The file was not opened", pt: "O arquivo não foi aberto", es: "No se abrió el archivo", de: "Datei nicht geöffnet", fr: "Fichier non ouvert", tw: "無法開啟檔案", uk: "Файл не відкрито")
}

pub(super) fn not_restored() -> &'static str {
    t!("Не восстановлено, ничего не изменено", "Not restored, nothing was changed", pt: "Não restaurado, nada foi alterado", es: "No se restauró, no se cambió nada", de: "Nicht wiederhergestellt, nichts wurde geändert", fr: "Non restauré, rien n’a été modifié", tw: "未還原，未變更任何內容", uk: "Не відновлено, нічого не змінено")
}

pub(super) fn partly_restored() -> &'static str {
    t!("Изменено только частично, часть настроек не удалось вернуть", "Changed only in part, some settings could not be put back", pt: "Alterado só em parte, algumas configurações não puderam ser repostas", es: "Cambiado solo en parte, algunas opciones no se pudieron reponer", de: "Nur teilweise geändert, einige Einstellungen ließen sich nicht zurücksetzen", fr: "Modifié en partie seulement, certains paramètres n’ont pas pu être remis", tw: "僅部分變更，有些設定無法改回", uk: "Змінено лише частково, деякі налаштування не вдалося повернути")
}

pub(super) fn refused_text(why: &Refused) -> &'static str {
    match why {
        Refused::Foreign => t!("это не настройки WinRust", "these are not WinRust settings", pt: "não são configurações do WinRust", es: "no es configuración de WinRust", de: "das sind keine WinRust-Einstellungen", fr: "ce ne sont pas des paramètres WinRust", tw: "這不是 WinRust 設定檔", uk: "це не налаштування WinRust"),
        Refused::Newer => t!("его сохранил более новый WinRust, сначала обновите этот", "a newer WinRust saved it, update this one first", pt: "foi salvo por um WinRust mais novo, atualize este primeiro", es: "lo guardó un WinRust más nuevo, actualiza primero este", de: "ein neueres WinRust hat sie gespeichert, bitte zuerst aktualisieren", fr: "enregistré par un WinRust plus récent, mettez d’abord celui-ci à jour", tw: "此檔案由較新的 WinRust 儲存，請先更新", uk: "його зберіг новіший WinRust, спершу оновіть цей"),
        Refused::TooBig => t!("слишком большой для файла настроек", "too large for a settings file", pt: "grande demais para um arquivo de configurações", es: "demasiado grande para un archivo de configuración", de: "zu groß für eine Einstellungsdatei", fr: "trop volumineux pour un fichier de paramètres", tw: "檔案過大，不是設定檔", uk: "завеликий для файлу налаштувань"),
    }
}

pub(super) fn file_head(name: &str) -> String {
    tf!("Отличия в файле «{}»", "What differs in \"{}\"", pt: "O que difere em \"{}\"", es: "Qué cambia en «{}»", de: "Unterschiede in „{}“", fr: "Ce qui diffère dans « {} »", tw: "「{}」中的差異", uk: "Відмінності у файлі «{}»", name)
}

pub(super) fn view_text() -> &'static str {
    t!("Посмотреть весь файл в Блокноте", "See the whole file in Notepad", pt: "Ver o arquivo inteiro no Bloco de Notas", es: "Ver todo el archivo en el Bloc de notas", de: "Ganze Datei im Editor ansehen", fr: "Voir tout le fichier dans le Bloc-notes", tw: "在記事本中檢視整個檔案", uk: "Переглянути весь файл у Блокноті")
}

pub(super) fn part_head(part: Part) -> &'static str {
    match part {
        Part::Settings => t!("Настройки", "Settings", pt: "Configurações", es: "Opciones", de: "Einstellungen", fr: "Paramètres", tw: "設定", uk: "Налаштування"),
        Part::Names => t!("Программы, папки и файлы", "Programs, folders and files", pt: "Programas, pastas e arquivos", es: "Programas, carpetas y archivos", de: "Programme, Ordner und Dateien", fr: "Programmes, dossiers et fichiers", tw: "程式、資料夾與檔案", uk: "Програми, папки та файли"),
        Part::Personal => t!("Личное", "Personal", pt: "Pessoal", es: "Personal", de: "Persönliches", fr: "Personnel", tw: "個人內容", uk: "Особисте"),
    }
}

pub(super) fn part_about(part: Part) -> Option<&'static str> {
    match part {
        Part::Settings => None,
        Part::Names => Some(t!("WinRust будет запускать и открывать названное здесь: отмечайте только знакомое", "WinRust would start and open what is named here: tick only what you recognise", pt: "O WinRust abriria o que está listado aqui: marque só o que você reconhece", es: "WinRust abriría lo que se nombra aquí: marca solo lo que reconozcas", de: "WinRust würde öffnen, was hier steht: nur ankreuzen, was du kennst", fr: "WinRust ouvrirait ce qui est nommé ici : ne cochez que ce que vous reconnaissez", tw: "WinRust 會啟動並開啟此處列出的項目：請只勾選您認得的項目", uk: "WinRust запускатиме й відкриватиме назване тут: позначайте лише знайоме")),
        Part::Personal => Some(t!("Заменит то, что есть на этом ПК, а не добавится к нему", "Replaces what is on this PC, it is not added to it", pt: "Substitui o que há neste PC, não é somado", es: "Reemplaza lo que hay en este PC, no se añade", de: "Ersetzt, was auf diesem PC ist, wird nicht ergänzt", fr: "Remplace ce qui est sur ce PC, ne s’y ajoute pas", tw: "會取代這台電腦上的現有內容，而非加入其中", uk: "Замінить те, що є на цьому ПК, а не додасться до нього")),
    }
}

pub(super) fn all_text() -> &'static str {
    t!("Все настройки ниже", "All settings below", pt: "Todas as configurações abaixo", es: "Todas las opciones de abajo", de: "Alle Einstellungen darunter", fr: "Tous les paramètres ci-dessous", tw: "以下所有設定", uk: "Усі налаштування нижче")
}

pub(super) fn trust_ask() -> &'static str {
    t!("Взять это из файла? Соглашайтесь, только если всё здесь вам знакомо.", "Take this from the file? Agree only if you know everything here.", pt: "Usar isto do arquivo? Concorde só se você conhece tudo o que está aqui.", es: "¿Tomar esto del archivo? Acepta solo si conoces todo lo que aparece.", de: "Das aus der Datei übernehmen? Nur zustimmen, wenn du alles hier kennst.", fr: "Reprendre ceci du fichier ? N’acceptez que si vous connaissez tout ce qui figure ici.", tw: "要從檔案採用這些項目嗎？請確認您認得所有項目後再同意。", uk: "Узяти це з файлу? Погоджуйтеся, лише якщо все тут вам знайоме.")
}

pub(super) fn restore_head() -> &'static str {
    t!("Восстановление", "Restore", pt: "Restauração", es: "Restauración", de: "Wiederherstellung", fr: "Restauration", tw: "還原", uk: "Відновлення")
}

pub(super) fn same_text() -> &'static str {
    t!("Всё уже так, как в файле", "Everything is already as in the file", pt: "Tudo já está como no arquivo", es: "Todo está ya como en el archivo", de: "Alles ist schon wie in der Datei", fr: "Tout est déjà comme dans le fichier", tw: "所有設定都已與檔案相同", uk: "Усе вже так, як у файлі")
}

pub(super) fn unknown_text() -> &'static str {
    t!("Не знакомо этой версии, пропущено", "Unknown to this version, skipped", pt: "Desconhecido nesta versão, ignorado", es: "Desconocido en esta versión, omitido", de: "Dieser Version unbekannt, übersprungen", fr: "Inconnu de cette version, ignoré", tw: "此版本無法辨識，已略過", uk: "Невідоме цій версії, пропущено")
}

pub(super) fn bad_text() -> &'static str {
    t!("Испорчено в файле, пропущено", "Damaged in the file, skipped", pt: "Danificado no arquivo, ignorado", es: "Dañado en el archivo, omitido", de: "In der Datei beschädigt, übersprungen", fr: "Endommagé dans le fichier, ignoré", tw: "檔案中已損毀，已略過", uk: "Пошкоджено у файлі, пропущено")
}

pub(super) fn odd_text() -> &'static str {
    t!("Не читается на этом ПК, пропущено", "Not readable on this PC, skipped", pt: "Ilegível neste PC, ignorado", es: "Ilegible en este PC, omitido", de: "Auf diesem PC nicht lesbar, übersprungen", fr: "Illisible sur ce PC, ignoré", tw: "這台電腦上無法讀取，已略過", uk: "Не читається на цьому ПК, пропущено")
}

pub(super) fn restore_text() -> &'static str {
    t!("Восстановить отмеченное…", "Restore what is ticked…", pt: "Restaurar o que está marcado…", es: "Restaurar lo marcado…", de: "Angekreuztes wiederherstellen …", fr: "Restaurer ce qui est coché…", tw: "還原勾選的項目…", uk: "Відновити позначене…")
}

pub(super) fn of_text(n: usize, all: usize) -> String {
    tf!("{} из {}", "{} of {}", pt: "{} de {}", es: "{} de {}", de: "{} von {}", fr: "{} sur {}", tw: "{} / {}", uk: "{} з {}", n, all)
}

pub(super) fn cancel_text() -> &'static str {
    t!("Закрыть файл, ничего не меняя", "Close the file and change nothing", pt: "Fechar o arquivo sem alterar nada", es: "Cerrar el archivo sin cambiar nada", de: "Datei schließen, nichts ändern", fr: "Fermer le fichier sans rien changer", tw: "關閉檔案，不做任何變更", uk: "Закрити файл, нічого не змінюючи")
}

pub(super) fn tick_first() -> &'static str {
    t!("Сначала отметьте, что восстановить", "Tick what to restore first", pt: "Marque primeiro o que restaurar", es: "Marca primero qué restaurar", de: "Zuerst ankreuzen, was wiederhergestellt werden soll", fr: "Cochez d’abord ce qu’il faut restaurer", tw: "請先勾選要還原的項目", uk: "Спершу позначте, що відновити")
}

pub(super) fn sure_text(n: usize) -> String {
    tf!("Заменить настройки этого ПК настройками из файла? Групп: {}.\n\nНынешние настройки сохранятся на этом ПК, восстановление можно будет отменить на этой же странице.", "Replace this PC's settings with the ones in the file? Groups: {}.\n\nThe present settings are kept on this PC, and the restore can be undone on this page.", pt: "Substituir as configurações deste PC pelas do arquivo? Grupos: {}.\n\nAs configurações atuais ficam guardadas neste PC, e a restauração pode ser desfeita nesta página.", es: "¿Reemplazar la configuración de este PC por la del archivo? Grupos: {}.\n\nLa configuración actual se guarda en este PC y la restauración se puede deshacer en esta página.", de: "Die Einstellungen dieses PCs durch die aus der Datei ersetzen? Gruppen: {}.\n\nDie jetzigen Einstellungen bleiben auf diesem PC gesichert, und die Wiederherstellung lässt sich auf dieser Seite rückgängig machen.", fr: "Remplacer les paramètres de ce PC par ceux du fichier ? Groupes : {}.\n\nLes paramètres actuels sont conservés sur ce PC, et la restauration peut être annulée sur cette page.", tw: "要用檔案中的設定取代這台電腦的設定嗎？群組：{} 個。\n\n目前的設定會保留在這台電腦上，您可以在此頁面復原這次還原。", uk: "Замінити налаштування цього ПК налаштуваннями з файлу? Груп: {}.\n\nТеперішні налаштування збережуться на цьому ПК, відновлення можна буде скасувати на цій самій сторінці.", n)
}

pub(super) fn close_tasks() -> &'static str {
    t!("Сначала закройте Диспетчер задач WinRust (и его значок у часов): закрываясь, он записывает свои настройки поверх восстановленных.", "Close WinRust Task Manager first (its icon by the clock too): when it closes, it writes its own settings over the restored ones.", pt: "Feche primeiro o Gerenciador de Tarefas do WinRust (e o ícone perto do relógio): ao fechar, ele grava as próprias configurações por cima das restauradas.", es: "Cierra primero el Administrador de tareas de WinRust (también su icono junto al reloj): al cerrarse escribe su configuración sobre la restaurada.", de: "Schließe zuerst den WinRust Task-Manager (auch sein Symbol bei der Uhr): Beim Schließen überschreibt er die wiederhergestellten Einstellungen.", fr: "Fermez d’abord le Gestionnaire des tâches WinRust (et son icône près de l’horloge) : en se fermant, il écrit ses paramètres par-dessus ceux restaurés.", tw: "請先關閉 WinRust 工作管理員（包括時鐘旁的圖示）：它關閉時會用自己的設定覆寫還原後的設定。", uk: "Спершу закрийте Диспетчер завдань WinRust (і його значок біля годинника): закриваючись, він записує свої налаштування поверх відновлених.")
}

pub(super) fn restored_text(n: usize) -> String {
    tf!("Восстановлено групп настроек: {}", "Groups of settings restored: {}", pt: "Grupos de configurações restaurados: {}", es: "Grupos de opciones restaurados: {}", de: "Wiederhergestellte Einstellungsgruppen: {}", fr: "Groupes de paramètres restaurés : {}", tw: "已還原的設定群組：{} 個", uk: "Відновлено груп налаштувань: {}", n)
}

pub(super) fn undone_text() -> &'static str {
    t!("Восстановление отменено, прежние настройки вернулись", "The restore was undone, the earlier settings are back", pt: "Restauração desfeita, as configurações anteriores voltaram", es: "Restauración deshecha, ha vuelto la configuración anterior", de: "Wiederherstellung rückgängig gemacht, die früheren Einstellungen sind zurück", fr: "Restauration annulée, les paramètres précédents sont de retour", tw: "已復原這次還原，恢復先前的設定", uk: "Відновлення скасовано, колишні налаштування повернулися")
}

/// What the topics `has` names still need from the user.
pub(super) fn later(has: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let any = |ids: &[&str]| ids.iter().any(|id| has(id));
    let mut out = vec![];
    if any(&["bar", "buttons", "tray", "start", "island", "alttab", "screens", "dim", "shot", "start-program", "reminders", "days", "calendars"]) {
        out.push(t!("Панель задач увидит всё это после выхода из Windows и нового входа", "The bar takes all of this in after you sign out of Windows and in again", pt: "A barra só usará tudo isto depois de sair do Windows e entrar de novo", es: "La barra lo aplicará todo cuando cierres la sesión de Windows y la inicies de nuevo", de: "Die Leiste übernimmt das alles nach dem Ab- und Anmelden bei Windows", fr: "La barre prendra tout en compte après déconnexion et reconnexion à Windows", tw: "工作列會在您登出並重新登入 Windows 後套用所有變更", uk: "Панель завдань побачить усе це після виходу з Windows і нового входу"));
    }
    if has("reminders") {
        out.push(t!("До этого не меняйте напоминания: панель записала бы свой прежний список", "Do not change reminders before that: the bar would write its old list", pt: "Não altere lembretes antes disso: a barra gravaria a lista antiga", es: "No cambies recordatorios antes: la barra escribiría su lista anterior", de: "Bis dahin keine Erinnerungen ändern: Die Leiste würde ihre alte Liste schreiben", fr: "Ne modifiez pas les rappels d’ici là : la barre écrirait son ancienne liste", tw: "在此之前請勿變更提醒：工作列會寫入舊的清單", uk: "До того не змінюйте нагадувань: панель записала б свій попередній список"));
    }
    if any(&["explorer", "desktop", "quick-access", "folder-program", "share", "search", "privacy", "color"]) {
        out.push(t!("Уже открытые окна других программ WinRust могут увидеть это только при новом запуске", "Windows of other WinRust programs that are open now may need to be opened again", pt: "Janelas já abertas de outros programas do WinRust talvez precisem ser reabertas", es: "Puede que haya que volver a abrir las ventanas de otros programas de WinRust", de: "Schon offene Fenster anderer WinRust-Programme müssen eventuell neu geöffnet werden", fr: "Les fenêtres déjà ouvertes des programmes WinRust seront peut-être à rouvrir", tw: "其他已開啟的 WinRust 程式視窗可能需要重新開啟", uk: "Відкриті вікна інших програм WinRust можуть побачити це лише після нового запуску"));
    }
    out
}

pub(super) fn undo_head() -> &'static str {
    t!("Последнее восстановление", "Last restore", pt: "Última restauração", es: "Última restauración", de: "Letzte Wiederherstellung", fr: "Dernière restauration", tw: "上次還原", uk: "Останнє відновлення")
}

pub(super) fn undo_text(date: &str) -> String {
    tf!("Отменить восстановление {}", "Undo the restore of {}", pt: "Desfazer a restauração de {}", es: "Deshacer la restauración del {}", de: "Wiederherstellung vom {} rückgängig machen", fr: "Annuler la restauration du {}", tw: "復原 {} 的還原", uk: "Скасувати відновлення {}", date)
}

pub(super) fn not_in_head() -> &'static str {
    t!("Чего в файле не бывает", "What is never in the file", pt: "O que nunca vai no arquivo", es: "Lo que nunca va en el archivo", de: "Was nie in der Datei steht", fr: "Ce qui n’est jamais dans le fichier", tw: "檔案中絕不包含的內容", uk: "Чого у файлі не буває")
}

pub(super) fn not_in() -> [&'static str; 4] {
    [
        t!("Истории, журналы, текст открытых вкладок Блокнота", "Histories, logs, the text of Notepad's open tabs", pt: "Históricos, registros, o texto das abas abertas do Bloco de Notas", es: "Historiales, registros, el texto de las pestañas abiertas del Bloc de notas", de: "Verläufe, Protokolle, der Text offener Tabs des Editors", fr: "Historiques, journaux, texte des onglets ouverts du Bloc-notes", tw: "歷程記錄、記錄檔、記事本開啟分頁中的文字", uk: "Історії, журнали, текст відкритих вкладок Блокнота"),
        t!("Адрес и ключи отправки снимков экрана", "The address and keys screenshots are uploaded with", pt: "O endereço e as chaves de envio das capturas", es: "La dirección y las claves para subir capturas", de: "Adresse und Schlüssel zum Hochladen von Screenshots", fr: "L’adresse et les clés d’envoi des captures", tw: "上傳螢幕擷取畫面的位址與金鑰", uk: "Адреса й ключі надсилання знімків екрана"),
        t!("Моды и их разрешения, закреплённые на панели программы, что установлено", "Mods and their permissions, programs pinned to the bar, what is installed", pt: "Mods e suas permissões, programas fixados na barra, o que está instalado", es: "Mods y sus permisos, programas anclados a la barra, lo instalado", de: "Mods und ihre Rechte, an die Leiste geheftete Programme, was installiert ist", fr: "Mods et leurs autorisations, programmes épinglés à la barre, ce qui est installé", tw: "模組及其權限、釘選在工作列的程式、已安裝的內容", uk: "Моди та їхні дозволи, закріплені на панелі програми, що встановлено"),
        t!("Места окон и значков, выбор по экранам: на другом ПК другие экраны", "Places of windows and icons, choices per display: another PC has other displays", pt: "Posições de janelas e ícones, opções por tela: outro PC tem outras telas", es: "Posiciones de ventanas e iconos, opciones por pantalla: otro PC tiene otras pantallas", de: "Plätze von Fenstern und Symbolen, Wahl je Bildschirm: Ein anderer PC hat andere", fr: "Places des fenêtres et icônes, choix par écran : un autre PC a d’autres écrans", tw: "視窗與圖示的位置、各顯示器的選項：另一台電腦的顯示器不同", uk: "Місця вікон і значків, вибір за екранами: на іншому ПК інші екрани"),
    ]
}

//! The calendar files (.ics) of `ics/` in the Date and time section: a row for each, and one to add another.

use super::*;
use crate::ics::{MAX_EVENTS, MAX_FILES, State, add, files, forget, read_again};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};

pub(super) const READ: u32 = WM_APP + 87;
static WAITING: AtomicIsize = AtomicIsize::new(0); // the window that shows the files

/// The worker has read the files: the rows can say how that went.
pub(crate) fn calendar_files_read() {
    let h = WAITING.swap(0, Relaxed) as HWND;
    if !h.is_null() {
        unsafe { PostMessageW(h, READ, 0, 0) };
    }
}

pub(super) fn rows() -> Vec<Row> {
    let list = files();
    if !WIN.get().is_null() && list.iter().any(|f| f.1.is_none()) {
        WAITING.store(WIN.get() as isize, Relaxed);
        read_again();
    }
    let mut v = vec![
        head(t!("Файлы календаря (.ics)", "Calendar files (.ics)", ja: "カレンダー ファイル (.ics)", pt: "Arquivos de calendário (.ics)", zh: "日历文件 (.ics)", cs: "Soubory kalendáře (.ics)", es: "Archivos de calendario (.ics)", de: "Kalenderdateien (.ics)", fr: "Fichiers de calendrier (.ics)", tr: "Takvim dosyaları (.ics)", tw: "行事曆檔案 (.ics)", ko: "캘린더 파일 (.ics)", uk: "Файли календаря (.ics)")),
        Row::new(t!("События из этих файлов видны в календаре панели. Файлы только читаются, из интернета ничего не загружается.", "Events of these files show in the bar's calendar. The files are only read, nothing is downloaded.", ja: "これらのファイルの予定がバーのカレンダーに表示されます。ファイルは読み取られるだけで、何もダウンロードされません。", pt: "Os eventos destes arquivos aparecem no calendário da barra. Os arquivos são apenas lidos e nada é baixado.", zh: "这些文件中的事件会显示在任务栏的日历中。文件只会被读取，不会下载任何内容。", cs: "Události z těchto souborů se zobrazují v kalendáři panelu. Soubory se jen čtou, nic se nestahuje.", es: "Los eventos de estos archivos aparecen en el calendario de la barra. Los archivos solo se leen y no se descarga nada.", de: "Termine aus diesen Dateien erscheinen im Kalender der Leiste. Die Dateien werden nur gelesen, nichts wird heruntergeladen.", fr: "Les événements de ces fichiers s’affichent dans le calendrier de la barre. Les fichiers sont seulement lus, rien n’est téléchargé.", tr: "Bu dosyalardaki etkinlikler çubuğun takviminde görünür. Dosyalar yalnızca okunur, hiçbir şey indirilmez.", tw: "這些檔案中的活動會顯示在工作列的行事曆中。檔案只會被讀取，不會下載任何內容。", ko: "이 파일의 일정이 작업 표시줄 캘린더에 표시됩니다. 파일은 읽기만 하며 아무것도 다운로드하지 않습니다.", uk: "Події з цих файлів видно в календарі панелі. Файли лише читаються, з інтернету нічого не завантажується."), Kind::Note, |_| {}),
    ];
    let full = list.len() >= MAX_FILES;
    for (path, state) in list {
        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
        let hint = state.map_or(path.clone(), describe);
        let remove = t!("Убрать из списка", "Remove from list", ja: "リストから削除", pt: "Remover da lista", zh: "从列表中移除", cs: "Odebrat ze seznamu", es: "Quitar de la lista", de: "Aus der Liste entfernen", fr: "Retirer de la liste", tr: "Listeden kaldır", tw: "從清單移除", ko: "목록에서 제거", uk: "Прибрати зі списку");
        v.push(Row::new(name, Kind::Choice(vec![remove.to_string()], None), move |_| forget(&path)).hint(hint));
    }
    if !full {
        v.push(Row::new(t!("Добавить файл…", "Add a file…", ja: "ファイルを追加…", pt: "Adicionar arquivo…", zh: "添加文件…", cs: "Přidat soubor…", es: "Agregar archivo…", de: "Datei hinzufügen…", fr: "Ajouter un fichier…", tr: "Dosya ekle…", tw: "新增檔案…", ko: "파일 추가…", uk: "Додати файл…"), Kind::Action, |_| {
            if let Some(path) = unsafe { pick_file(WIN.get(), false, "iCalendar (*.ics)\0*.ics;*.ical\0", "ics", "") } {
                add(path);
            }
        }));
    }
    v
}

fn describe(s: State) -> String {
    match s {
        State::Events(n) => tf!("событий: {n}", "events: {n}", ja: "予定: {n}", pt: "eventos: {n}", zh: "事件：{n}", cs: "událostí: {n}", es: "eventos: {n}", de: "Termine: {n}", fr: "événements : {n}", tr: "etkinlik: {n}", tw: "活動：{n}", ko: "일정: {n}", uk: "подій: {n}"),
        State::Cut => {
            let n = MAX_EVENTS;
            tf!("показаны первые события: {n}", "only the first {n} events", ja: "最初の {n} 件のみ", pt: "apenas os primeiros {n} eventos", zh: "仅前 {n} 个事件", cs: "jen prvních {n} událostí", es: "solo los primeros {n} eventos", de: "nur die ersten {n} Termine", fr: "seulement les {n} premiers événements", tr: "yalnızca ilk {n} etkinlik", tw: "僅前 {n} 個活動", ko: "처음 {n}개 일정만", uk: "лише перші події: {n}")
        }
        State::TooBig => t!("файл больше 16 МБ", "larger than 16 MB", ja: "16 MB を超えています", pt: "maior que 16 MB", zh: "大于 16 MB", cs: "větší než 16 MB", es: "mayor que 16 MB", de: "größer als 16 MB", fr: "plus de 16 Mo", tr: "16 MB'tan büyük", tw: "大於 16 MB", ko: "16MB 초과", uk: "більший за 16 МБ").into(),
        State::Unreadable => t!("файл не читается", "cannot be read", ja: "読み取れません", pt: "não pode ser lido", zh: "无法读取", cs: "nelze přečíst", es: "no se puede leer", de: "nicht lesbar", fr: "illisible", tr: "okunamıyor", tw: "無法讀取", ko: "읽을 수 없음", uk: "не читається").into(),
    }
}

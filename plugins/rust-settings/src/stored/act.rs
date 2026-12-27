//! What the rows of "Stored on this PC" do. Everything that deletes asks first; the deleting itself runs in a thread.
use super::*;
use winrust_common::records::{DAYS, Outcome};

/// The live rows of the page.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Ask {
    /// The switch "Remember" of the open record.
    Keep,
    /// Its "Forget after".
    Days,
    /// "Forget everything older than...": a choice acts once.
    Older,
}

#[derive(Clone, Copy)]
pub(crate) enum Do {
    /// Shows the details of a record, or hides them when they show.
    Details(&'static str, bool),
    View(&'static str),
    Clear(&'static str),
    ClearAll,
}

/// Tidies and measures in a thread, then shows the result.
pub(crate) fn refresh() {
    work(|| {
        records::tidy_all();
        None
    });
}

/// `job` in a thread (one at a time), then a fresh look at the disk; the message it returns goes to the bottom bar.
fn work(job: impl FnOnce() -> Option<String> + Send + 'static) {
    static ORDER: Mutex<()> = Mutex::new(());
    std::thread::spawn(move || {
        let _one = ORDER.lock().unwrap_or_else(|e| e.into_inner());
        let said = job();
        let sizes = RECORDS.iter().map(|r| {
            let found = records::found(r.id);
            (r.id, Size { files: found.len(), bytes: found.iter().map(|f| f.bytes).sum(), changed: found.iter().filter_map(|f| f.modified).max() })
        }).collect();
        {
            let mut s = state();
            s.sizes = sizes;
            let State { sizes, errors } = &mut *s;
            errors.retain(|id, _| sizes.get(id).is_some_and(|z| z.files > 0));
        }
        match said {
            Some(m) => note(m),
            None => ping(),
        }
    });
}

/// Keeps the reason of a failure with its record.
fn told(id: &'static str, o: &Outcome) {
    let mut s = state();
    match o.failed.first() {
        Some(e) => s.errors.insert(id, e.clone()),
        None => s.errors.remove(id),
    };
}

fn result(o: &Outcome) -> String {
    let mut m = match (o.failed.len(), o.removed) {
        (0, 0) => t!("Очищать нечего", "There was nothing to clear", pt: "Não havia nada para limpar", es: "No había nada que borrar", de: "Es gab nichts zu löschen", fr: "Il n’y avait rien à effacer", tw: "沒有可清除的項目", uk: "Нічого очищати").to_string(),
        (0, _) => t!("Очищено", "Cleared", pt: "Limpo", es: "Borrado", de: "Gelöscht", fr: "Effacé", tw: "已清除", uk: "Очищено").to_string(),
        (n, _) => tf!("Не удалось очистить: {}. Причина у отмеченных строк", "Could not be cleared: {}. The marked rows say why", pt: "Não foi possível limpar: {}. As linhas marcadas dizem por quê", es: "No se pudo borrar: {}. Las filas marcadas dicen por qué", de: "Konnte nicht gelöscht werden: {}. Die markierten Zeilen nennen den Grund", fr: "Impossible à effacer : {}. Les lignes marquées disent pourquoi", tw: "無法清除：{}。標示的列會說明原因", uk: "Не вдалося очистити: {}. Причина в позначених рядках", n),
    };
    if o.kept > 0 {
        m = format!("{m} · {}", tf!("оставлено папок с изменёнными файлами: {}", "folders with changed files kept: {}", pt: "pastas com arquivos alterados mantidas: {}", es: "carpetas con archivos modificados conservadas: {}", de: "behaltene Ordner mit geänderten Dateien: {}", fr: "dossiers aux fichiers modifiés conservés : {}", tw: "保留含已修改檔案的資料夾：{}", uk: "залишено папок зі зміненими файлами: {}", o.kept));
    }
    m
}

unsafe fn confirm(hwnd: HWND, text: &str) -> bool {
    unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), wide(title()).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES }
}

/// What is lost with a record that may hold the only copy of something.
fn warning(r: &Record) -> String {
    let what = match r.id {
        "notes-unsaved" => t!("Это единственная копия текста, который не успели сохранить. Другой копии нет.", "This is the only copy of text that was never saved. There is no other copy.", ja: "保存されなかったテキストの唯一のコピーです。他にコピーはありません。", pt: "Esta é a única cópia de texto que nunca foi salvo. Não há outra cópia.", zh: "这是从未保存过的文本的唯一副本，没有其他副本。", es: "Es la única copia de texto que nunca se guardó. No hay otra copia.", de: "Dies ist die einzige Kopie von Text, der nie gespeichert wurde. Es gibt keine andere.", fr: "C’est la seule copie d’un texte jamais enregistré. Il n’en existe pas d’autre.", tr: "Bu, hiç kaydedilmemiş metnin tek kopyasıdır. Başka kopyası yok.", tw: "這是從未儲存過的文字的唯一副本，沒有其他副本。", uk: "Це єдина копія тексту, який не встигли зберегти. Іншої копії немає.", ko: "저장하지 않은 텍스트의 유일한 사본입니다. 다른 사본은 없습니다."),
        "notepad" => t!("Вкладки, закрытые вместе с Блокнотом, вернуть будет нельзя. Текст, который не сохранён в файл, пропадёт НАВСЕГДА: другой копии нет.", "The tabs Notepad would bring back are gone then. Text that was not saved to a file is lost FOR GOOD: there is no other copy.", pt: "As abas que o Bloco de Notas reabriria deixarão de existir. O texto não salvo em arquivo será perdido PARA SEMPRE: não há outra cópia.", es: "Se perderán las pestañas que el Bloc de notas volvería a abrir. El texto no guardado en un archivo se pierde PARA SIEMPRE: no hay otra copia.", de: "Die Tabs, die der Editor wieder öffnen würde, sind dann weg. Nicht in einer Datei gespeicherter Text geht FÜR IMMER verloren: Es gibt keine andere Kopie.", fr: "Les onglets que le Bloc-notes rouvrirait disparaîtront. Le texte non enregistré dans un fichier sera perdu DÉFINITIVEMENT : il n’en existe pas d’autre copie.", tw: "記事本原本會還原的分頁將會消失。未存成檔案的文字將永久遺失：沒有其他副本。", uk: "Вкладки, які Блокнот відкрив би знову, зникнуть. Текст, не збережений у файл, буде втрачено НАЗАВЖДИ: іншої копії немає."),
        _ => t!("Моды хранят здесь то, что вы в них записали, например заметки. Другой копии нет.", "Mods keep here what you wrote in them, such as notes. There is no other copy.", pt: "Os mods guardam aqui o que você escreveu neles, como notas. Não há outra cópia.", es: "Los mods guardan aquí lo que escribiste en ellos, como notas. No hay otra copia.", de: "Mods bewahren hier auf, was Sie in ihnen geschrieben haben, etwa Notizen. Es gibt keine andere Kopie.", fr: "Les mods gardent ici ce que vous y avez écrit, par exemple des notes. Il n’en existe pas d’autre copie.", tw: "模組會在這裡保存您寫入的內容，例如筆記。沒有其他副本。", uk: "Моди зберігають тут те, що ви в них записали, наприклад нотатки. Іншої копії немає."),
    };
    format!("{}\n\n{what}\n\n{}", r.name(), t!("Всё равно удалить?", "Delete it all the same?", pt: "Excluir mesmo assim?", es: "¿Eliminar de todos modos?", de: "Trotzdem löschen?", fr: "Supprimer quand même ?", tw: "仍要刪除嗎？", uk: "Усе одно видалити?"))
}

/// Records that may hold the only copy of something are cleared one by one, never with the rest.
fn everything() -> impl Iterator<Item = &'static Record> {
    RECORDS.iter().filter(|r| !r.care)
}

fn left_alone() -> String {
    let names: Vec<String> = RECORDS.iter().filter(|r| r.care).map(|r| format!("• {}", r.name())).collect();
    format!("{}\n{}", t!("Не трогается, у этого есть своя кнопка:", "Left alone, each has its own button:", pt: "Não será alterado, cada um tem seu próprio botão:", es: "No se toca, cada uno tiene su propio botón:", de: "Bleibt unberührt, jedes hat einen eigenen Knopf:", fr: "Laissés intacts, chacun a son propre bouton :", tw: "不會變動，各有自己的按鈕：", uk: "Не чіпається, для цього є окрема кнопка:"), names.join("\n"))
}

/// A click on an `Item` row. `label`: the row's, for the second click.
pub(crate) unsafe fn run(hwnd: HWND, label: &str, what: Do) {
    unsafe {
        match what {
            Do::Clear(id) => {
                let Some(r) = records::record(id) else { return };
                let sure = if r.care { confirm(hwnd, &warning(r)) } else { once_more(label) };
                if sure {
                    clear(id);
                }
                return;
            }
            Do::Details(id, shown) => OPEN.set((!shown).then_some(id)),
            Do::View(id) => view(id),
            Do::ClearAll => {
                let ask = t!("Удалить всё, что программы WinRust запомнили о вас на этом ПК: счётчики, истории, списки, журналы, копии для отмены?", "Delete everything WinRust programs remember about you on this PC: counts, histories, lists, logs and copies kept for undoing?", pt: "Excluir tudo o que os programas WinRust lembram sobre você neste PC: contagens, históricos, listas, registros e cópias para desfazer?", es: "¿Eliminar todo lo que los programas de WinRust recuerdan de usted en este PC: recuentos, historiales, listas, registros y copias para deshacer?", de: "Alles löschen, was WinRust-Programme sich auf diesem PC über Sie gemerkt haben: Zähler, Verläufe, Listen, Protokolle und Kopien zum Rückgängigmachen?", fr: "Supprimer tout ce que les programmes WinRust ont retenu de vous sur ce PC : compteurs, historiques, listes, journaux et copies d’annulation ?", tw: "要刪除 WinRust 程式在這台電腦上記住的所有關於您的資料嗎？包括次數、記錄、清單、記錄檔與供復原的備份。", uk: "Видалити все, що програми WinRust запам'ятали про вас на цьому ПК: лічильники, історії, списки, журнали та копії для скасування?");
                if confirm(hwnd, &format!("{ask}\n\n{}", left_alone())) {
                    each(records::clear);
                }
            }
        }
        APP.with_borrow_mut(|a| a.armed = None);
    }
}

fn clear(id: &'static str) {
    work(move || {
        let o = records::clear(id);
        told(id, &o);
        Some(result(&o))
    });
}

/// `act` on every record that may be cleared with the others.
fn each(act: impl Fn(&str) -> Outcome + Send + 'static) {
    work(move || {
        let mut all = Outcome::default();
        for r in everything() {
            let o = act(r.id);
            told(r.id, &o);
            all.join(o);
        }
        Some(result(&all))
    });
}

/// Opens the file in Notepad, or its folder with the newest file selected.
fn view(id: &'static str) {
    let Some(r) = records::record(id) else { return };
    std::thread::spawn(move || {
        let Some(f) = records::found(id).into_iter().max_by_key(|f| f.modified) else { return refresh() };
        let path = f.path.to_string_lossy();
        if !r.text || !winrust_common::launch::executable_args(std::path::Path::new(&winrust_common::launch::system_program("notepad.exe")), &[&path]) {
            winrust_common::reveal(&path);
        }
    });
}

/// The switch "Remember" of the open record. Off also deletes what is there, so it asks when there is something.
pub(crate) unsafe fn toggle(hwnd: HWND) {
    let Some(r) = OPEN.get().and_then(records::record) else { return };
    let on = !records::on(r.id);
    if !on && !records::found(r.id).is_empty() {
        let ask = if r.care { warning(r) } else {
            tf!("{}\n\nБольше не запоминать и удалить то, что уже есть?", "{}\n\nStop remembering this and delete what is already there?", pt: "{}\n\nParar de lembrar isto e excluir o que já existe?", es: "{}\n\n¿Dejar de recordarlo y eliminar lo que ya hay?", de: "{}\n\nNicht mehr merken und löschen, was schon da ist?", fr: "{}\n\nNe plus mémoriser et supprimer ce qui existe déjà ?", tw: "{}\n\n不再記住並刪除現有內容嗎？", uk: "{}\n\nБільше не запам'ятовувати й видалити те, що вже є?", r.name())
        };
        if !unsafe { confirm(hwnd, &ask) } {
            return;
        }
    }
    change(r.id, move || records::set_on(r.id, on));
}

/// Saves a choice and says why when that failed.
fn change(id: &'static str, act: impl FnOnce() -> Result<Outcome, String> + Send + 'static) {
    work(move || match act() {
        Ok(o) => {
            told(id, &o);
            (!o.failed.is_empty()).then(|| result(&o))
        }
        Err(e) => Some(e),
    });
}

/// The values of the two lists of the page and the current one.
pub(crate) fn choices(ask: Ask) -> Option<(Vec<String>, Option<usize>)> {
    match ask {
        Ask::Keep => None,
        Ask::Days => {
            let days = records::keep_days(OPEN.get()?);
            Some((DAYS.iter().map(|&d| days_text(d)).collect(), DAYS.iter().position(|&d| d == days)))
        }
        Ask::Older => Some((DAYS[1..].iter().map(|&d| days_text(d)).collect(), None)),
    }
}

pub(crate) unsafe fn choose(hwnd: HWND, ask: Ask, i: usize) {
    match ask {
        Ask::Keep => {}
        Ask::Days => {
            if let (Some(id), Some(&days)) = (OPEN.get(), DAYS.get(i)) {
                change(id, move || records::set_keep_days(id, days));
            }
        }
        Ask::Older => {
            let Some(&days) = DAYS.get(i + 1) else { return };
            let text = tf!("Удалить всё, что старше срока: {}?\n\nФайлы без дат внутри (счётчики, команды Win+R, индекс текста) очищаются целиком: в них может быть и старое.", "Delete everything older than: {}?\n\nFiles without dates in them (counts, Win+R commands, the text index) are cleared as a whole: they may hold older things.", pt: "Excluir tudo com mais de: {}?\n\nArquivos sem datas (contagens, comandos do Win+R, índice de texto) são limpos por inteiro: podem conter coisas mais antigas.", es: "¿Eliminar todo lo anterior a: {}?\n\nLos archivos sin fechas (recuentos, comandos de Win+R, índice de texto) se borran enteros: pueden contener cosas más antiguas.", de: "Alles löschen, was älter ist als: {}?\n\nDateien ohne Datum (Zähler, Win+R-Befehle, Textindex) werden ganz geleert: Sie können Älteres enthalten.", fr: "Supprimer tout ce qui a plus de : {} ?\n\nLes fichiers sans dates (compteurs, commandes Win+R, index du texte) sont effacés en entier : ils peuvent contenir des éléments plus anciens.", tw: "要刪除早於此期限的所有記錄嗎：{}？\n\n不含日期的檔案（次數、Win+R 命令、文字索引）會整個清除：其中可能有更舊的內容。", uk: "Видалити все, що старше за: {}?\n\nФайли без дат усередині (лічильники, команди Win+R, індекс тексту) очищуються повністю: у них може бути й старіше.", days_text(days));
            if unsafe { confirm(hwnd, &format!("{text}\n\n{}", left_alone())) } {
                each(move |id| records::forget_older(id, days));
            }
        }
    }
}

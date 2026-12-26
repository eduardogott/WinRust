//! Draws the "duplicates" view: groups of identical files and, below an open one, its copies with a box to tick.
use super::{Phase, commands::buttons, keep::ticked, remove::{Report, Why}};
use crate::{layout::{App, color}, list::size_title, paint::{Canvas, ONE}, texts::footer_text, toolbar};
use std::sync::atomic::Ordering::Relaxed;
use winrust_common::{disk::same::{Progress, Skipped}, mft::{human, path_of}, search::when, style::pal, t, tf};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

/// The part of a row, from the left edge, that ticks its box.
pub(crate) fn box_width(k: f64) -> i32 { (56.0 * k) as i32 }

/// Left edges of the columns: name, copies, size of one, what can be freed; the last is where that ends.
fn columns(w: i32, k: f64) -> [i32; 5] {
    let at = |v: f64| (v * k) as i32;
    let (name, right) = (at(60.0), (w - at(20.0)).max(at(80.0)));
    let col = |v: f64| (right - at(v)).max(name);
    [name, col(310.0), col(220.0), col(120.0), right]
}

pub(crate) fn skipped(s: &Skipped, stopped: bool) -> String {
    let mut v = vec![];
    if stopped { v.push(t!("Поиск остановлен: сравнены не все файлы", "The search was stopped: not all files were compared", pt: "A busca foi interrompida: nem todos os arquivos foram comparados", es: "Se detuvo la búsqueda: no se compararon todos los archivos", de: "Suche angehalten: nicht alle Dateien wurden verglichen", fr: "Recherche arrêtée : tous les fichiers n’ont pas été comparés", tw: "已停止尋找：並未比較所有檔案", uk: "Пошук зупинено: порівняно не всі файли").to_string()); }
    if s.cloud > 0 { v.push(tf!("в облаке, не скачивались: {}", "in the cloud, not downloaded: {}", pt: "na nuvem, não baixados: {}", es: "en la nube, no descargados: {}", de: "in der Cloud, nicht heruntergeladen: {}", fr: "dans le cloud, non téléchargés : {}", tw: "在雲端，未下載：{}", uk: "у хмарі, не завантажувалися: {}", s.cloud)); }
    if s.changed > 0 { v.push(tf!("изменились после чтения диска: {}", "changed since the scan: {}", pt: "alterados desde a leitura do disco: {}", es: "modificados desde el análisis: {}", de: "seit dem Einlesen geändert: {}", fr: "modifiés depuis l’analyse : {}", tw: "掃描後已變更：{}", uk: "змінилися після читання диска: {}", s.changed)); }
    if s.unreadable > 0 { v.push(tf!("не удалось прочитать: {}", "could not be read: {}", pt: "não puderam ser lidos: {}", es: "no se pudieron leer: {}", de: "nicht lesbar: {}", fr: "illisibles : {}", tw: "無法讀取：{}", uk: "не вдалося прочитати: {}", s.unreadable)); }
    v.join("    ")
}

pub(crate) fn removed(r: &Report) -> String {
    let mut s = tf!("Удалено в корзину файлов: {0}, {1}. Место освободится, когда вы её очистите.", "Files deleted to the Recycle Bin: {0}, {1}. The space is freed when you empty it.", pt: "Arquivos enviados para a Lixeira: {0}, {1}. O espaço é liberado quando você a esvaziar.", es: "Archivos enviados a la Papelera: {0}, {1}. El espacio se libera al vaciarla.", de: "Dateien im Papierkorb: {0}, {1}. Der Platz wird frei, wenn Sie ihn leeren.", fr: "Fichiers envoyés à la Corbeille : {0}, {1}. L’espace est libéré quand vous la videz.", tw: "已移至資源回收筒的檔案：{0}，{1}。清空後才會釋放空間。", uk: "Видалено до кошика файлів: {0}, {1}. Місце звільниться, коли ви його очистите.", r.gone.len(), human(r.bytes));
    if !r.left.is_empty() { s += &tf!("    Осталось на месте: {}", "    Left in place: {}", pt: "    Deixados no lugar: {}", es: "    Sin tocar: {}", de: "    Nicht gelöscht: {}", fr: "    Laissés en place : {}", tw: "    未刪除：{}", uk: "    Залишилося на місці: {}", r.left.len()); }
    if r.stopped { s += t!("    Остановлено.", "    Stopped.", pt: "    Interrompido.", es: "    Detenido.", de: "    Angehalten.", fr: "    Arrêté.", tw: "    已停止。", uk: "    Зупинено."); }
    s
}

fn progress(c: &Canvas, k: f64, y: i32, p: &Progress, deleting: bool) {
    let (done, all, reading) = (p.done.load(Relaxed), p.all.load(Relaxed), p.reading.load(Relaxed));
    let half = ((c.w / 2 - (24.0 * k) as i32).min((260.0 * k) as i32)).max(1);
    let r = RECT { left: c.w / 2 - half, top: y, right: c.w / 2 + half, bottom: y + (8.0 * k) as i32 };
    c.fill(&r, pal().line);
    c.fill(&RECT { right: r.left + (f64::from(2 * half) * (done as f64 / all.max(1) as f64).min(1.0)) as i32, ..r }, pal().accent);
    let what = match (deleting, reading) {
        (true, _) => t!("Сверка с оставшейся копией и удаление", "Comparing with the copy that stays, and deleting", pt: "Comparando com a cópia que fica e excluindo", es: "Comparando con la copia que se queda y eliminando", de: "Vergleich mit der bleibenden Kopie und Löschen", fr: "Comparaison avec la copie conservée et suppression", tw: "正在與保留的複本比對並刪除", uk: "Звіряння з копією, що залишається, і видалення"),
        (_, false) => t!("Файлы одного размера: сравнение начала и конца", "Files of one size: comparing their ends", pt: "Arquivos do mesmo tamanho: comparando o início e o fim", es: "Archivos del mismo tamaño: comparando principio y final", de: "Dateien gleicher Größe: Anfang und Ende werden verglichen", fr: "Fichiers de même taille : comparaison du début et de la fin", tw: "大小相同的檔案：正在比較開頭與結尾", uk: "Файли одного розміру: порівняння початку та кінця"),
        _ => t!("Похожие файлы: чтение целиком", "Files that look alike: reading all of them", pt: "Arquivos parecidos: lendo por inteiro", es: "Archivos parecidos: leyendo por completo", de: "Ähnliche Dateien: vollständiges Lesen", fr: "Fichiers semblables : lecture complète", tw: "相似的檔案：正在讀取完整內容", uk: "Схожі файли: читання повністю"),
    };
    let n = if reading { format!("{} / {}", human(done), human(all)) } else { format!("{done} / {all}") };
    c.text(&format!("{what}\n{n}"), RECT { left: 0, top: r.bottom + (8.0 * k) as i32, right: c.w, bottom: c.h }, pal().dim, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
}

/// The texts in the middle of an empty view.
fn note(a: &App) -> String {
    let least = human(a.dups.least).replace(".0", "");
    if matches!(a.dups.phase, Phase::Found) {
        return tf!("В {0} нет одинаковых файлов от {1}.", "There are no identical files of {1} or more in {0}.", pt: "Não há arquivos idênticos de {1} ou mais em {0}.", es: "No hay archivos idénticos de {1} o más en {0}.", de: "In {0} gibt es keine gleichen Dateien ab {1}.", fr: "Aucun fichier identique de {1} ou plus dans {0}.", tw: "{0} 中沒有 {1} 以上的相同檔案。", uk: "У {0} немає однакових файлів від {1}.", a.dups.scope, least);
    }
    let dir = a.tree.as_ref().map_or(String::new(), |t| path_of(&t.recs, a.cur, a.drive).0);
    tf!("Поиск одинаковых файлов в {0}\n\nЧтобы искать в другой папке, сначала откройте её на карте.\nФайлы читаются, но ничего не меняется. Папки Windows и программ не проверяются, файлы из облака не скачиваются.", "Looks for identical files in {0}\n\nTo search another folder, open it on the map first.\nFiles are read and nothing is changed. The folders of Windows and of programs are left out, files in the cloud are not downloaded.", pt: "Procura arquivos idênticos em {0}\n\nPara procurar em outra pasta, abra-a antes no mapa.\nOs arquivos são lidos e nada é alterado. As pastas do Windows e dos programas ficam de fora, e arquivos na nuvem não são baixados.", es: "Busca archivos idénticos en {0}\n\nPara buscar en otra carpeta, ábrela antes en el mapa.\nLos archivos se leen y no se cambia nada. Las carpetas de Windows y de los programas quedan fuera, y los archivos de la nube no se descargan.", de: "Sucht gleiche Dateien in {0}\n\nUm einen anderen Ordner zu durchsuchen, öffnen Sie ihn zuerst auf der Karte.\nDateien werden gelesen, nichts wird geändert. Die Ordner von Windows und Programmen bleiben außen vor, Dateien in der Cloud werden nicht heruntergeladen.", fr: "Recherche les fichiers identiques dans {0}\n\nPour chercher dans un autre dossier, ouvrez-le d’abord sur la carte.\nLes fichiers sont lus et rien n’est modifié. Les dossiers de Windows et des programmes sont exclus, les fichiers du cloud ne sont pas téléchargés.", tw: "在 {0} 中尋找相同的檔案\n\n若要尋找其他資料夾，請先在地圖上開啟該資料夾。\n只會讀取檔案，不會變更任何內容。不檢查 Windows 與程式的資料夾，也不會下載雲端檔案。", uk: "Пошук однакових файлів у {0}\n\nЩоб шукати в іншій папці, спочатку відкрийте її на карті.\nФайли читаються, але нічого не змінюється. Папки Windows і програм не перевіряються, файли з хмари не завантажуються.", dir)
}

/// Draws the view. Returns the texts above and below it.
pub(crate) fn draw(a: &mut App, c: &Canvas) -> (String, String) {
    a.scroll(a.top as i64, c.h);
    toolbar::draw(a, c, buttons(a));
    let (k, p, (first, row, fit)) = (a.k(), pal(), a.grid(c.h));
    let d = &a.dups;
    if d.lines.is_empty() || super::busy(a) {
        match &d.phase {
            Phase::Finding(g) => progress(c, k, first + 2 * row, g, false),
            Phase::Deleting(g) => progress(c, k, first + 2 * row, g, true),
            _ => {
                let pad = (24.0 * k) as i32;
                c.text(&note(a), RECT { left: pad, top: first + row, right: (c.w - pad).max(pad), bottom: c.h - a.bars().1 }, p.dim, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
            }
        }
        let head = if super::busy(a) || matches!(d.phase, Phase::Found) { d.scope.clone() } else { format!("{}:", a.drive) };
        return (head, if d.said.is_empty() { a.status.clone() } else { d.said.clone() });
    }
    let (col, gap) = (columns(c.w, k), (8.0 * k) as i32);
    let right = (ONE & !DT_LEFT) | DT_RIGHT;
    let cell = |y: i32, x0: i32, x1: i32| RECT { left: x0, top: y, right: (x1 - gap).max(x0), bottom: y + row };
    let titles = [t!("Файл", "File", pt: "Arquivo", es: "Archivo", de: "Datei", fr: "Fichier", tw: "檔案", uk: "Файл"), t!("Копий", "Copies", pt: "Cópias", es: "Copias", de: "Kopien", fr: "Copies", tw: "複本", uk: "Копій"), size_title(),
        t!("Лишнее", "Extra", pt: "Excesso", es: "De más", de: "Überzählig", fr: "En trop", tw: "多餘", uk: "Зайве")];
    for (n, s) in titles.into_iter().enumerate() { c.text(s, cell(first - row, col[n], col[n + 1]), p.dim, if n == 0 { ONE } else { right }); }
    for (n, &(set, copy)) in d.lines.iter().enumerate().skip(a.top).take(fit) {
        let (s, y) = (&d.sets[set], first + row * (n - a.top) as i32);
        if n == a.row { c.fill(&RECT { left: 0, top: y, right: c.w, bottom: y + row }, p.hover); }
        let side = (12.0 * k) as i32;
        let square = |x: i32| RECT { left: x, top: y + (row - side) / 2, right: x + side, bottom: y + (row + side) / 2 };
        let Some(i) = copy else {
            let name = s.group.copies[0].path.rsplit('\\').next().unwrap_or("");
            c.text(if s.open { "\u{25BC}" } else { "\u{25BA}" }, cell(y, (14.0 * k) as i32, (40.0 * k) as i32), p.dim, ONE);
            c.fill(&square((36.0 * k) as i32), color(name, false));
            c.text(name, cell(y, col[0], col[1]), p.text, ONE);
            let on = s.ticks.iter().filter(|t| **t).count();
            let copies = if on > 0 { format!("{on} / {}", s.ticks.len()) } else { s.ticks.len().to_string() };
            c.text(&copies, cell(y, col[1], col[2]), if on > 0 { p.accent } else { p.dim }, right);
            c.text(&human(s.group.size), cell(y, col[2], col[3]), p.dim, right);
            c.text(&human(s.group.wasted()), cell(y, col[3], col[4]), p.text, right);
            continue;
        };
        let r = square((36.0 * k) as i32);
        if s.ticks[i] { c.fill(&r, p.accent); c.check(&r, toolbar::on(p.accent)); }
        else if !s.locked[i] { c.frame(&r, p.dim); }
        let f = &s.group.copies[i];
        c.text(&f.path, cell(y, col[0], col[3]), if s.ticks[i] { p.dim } else { p.text }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX);
        c.text(&when::short_date(when::from_filetime(f.seen.modified)), cell(y, col[3], col[4]), p.dim, right);
    }
    if let Some((track, thumb)) = a.bar(c.w, c.h) { c.bar(&track, &thumb, k); }
    let on = ticked(&d.sets);
    let mut head = tf!("{0}    групп: {1}    лишнее: {2}", "{0}    groups: {1}    extra: {2}", pt: "{0}    grupos: {1}    excesso: {2}", es: "{0}    grupos: {1}    de más: {2}", de: "{0}    Gruppen: {1}    überzählig: {2}", fr: "{0}    groupes : {1}    en trop : {2}", tw: "{0}    群組：{1}    多餘：{2}", uk: "{0}    груп: {1}    зайве: {2}", d.scope, d.sets.len(), human(d.wasted()));
    if on.0 > 0 { head += &tf!("    отмечено: {0}, {1}", "    ticked: {0}, {1}", pt: "    marcados: {0}, {1}", es: "    marcados: {0}, {1}", de: "    markiert: {0}, {1}", fr: "    cochés : {0}, {1}", tw: "    已勾選：{0}，{1}", uk: "    позначено: {0}, {1}", on.0, human(on.1)); }
    // a message first, then the whole path (with the note about hard links), then the keys
    let full = d.copy(a.row).map(|f| {
        let links = if f.seen.links > 1 { tf!("    имён (жёстких ссылок): {}, удаление этого места не освободит", "    names (hard links): {}, deleting this one frees nothing", pt: "    nomes (links físicos): {}, excluir este não libera espaço", es: "    nombres (vínculos físicos): {}, eliminar este no libera espacio", de: "    Namen (feste Links): {}, das Löschen dieses Namens gibt nichts frei", fr: "    noms (liens physiques) : {}, supprimer celui-ci ne libère rien", tw: "    名稱（永久連結）：{}，刪除此名稱不會釋放空間", uk: "    імен (жорстких посилань): {}, видалення цього місця не звільнить", f.seen.links) } else { String::new() };
        let locked = matches!(d.lines.get(a.row), Some(&(s, Some(i))) if d.sets[s].locked[i]);
        format!("{}{links}{}", f.path, if locked { format!("    {}", Why::Refused.text()) } else { String::new() })
    });
    let tip = d.tip.as_ref().filter(|t| t.0 == a.row).map(|t| t.1.clone());
    let foot = footer_text(if d.said.is_empty() { &a.status } else { &d.said }, tip.or(full), || t!("Щелчок или Enter: раскрыть группу, показать файл    Пробел: отметить копию    Delete: удалить отмеченные    ПКМ: меню", "Click or Enter: open a group, show a file    Space: tick a copy    Delete: delete the ticked ones    Right click: menu", pt: "Clique ou Enter: abrir um grupo, mostrar um arquivo    Espaço: marcar uma cópia    Delete: excluir os marcados    Botão direito: menu", es: "Clic o Entrar: abrir un grupo, mostrar un archivo    Espacio: marcar una copia    Supr: eliminar los marcados    Clic derecho: menú", de: "Klick oder Eingabe: Gruppe öffnen, Datei anzeigen    Leertaste: Kopie markieren    Entf: Markierte löschen    Rechtsklick: Menü", fr: "Clic ou Entrée : ouvrir un groupe, afficher un fichier    Espace : cocher une copie    Suppr : supprimer les cochés    Clic droit : menu", tw: "按一下或 Enter：展開群組、顯示檔案    空白鍵：勾選複本    Delete：刪除已勾選的    右鍵：選單", uk: "Клацання або Enter: розгорнути групу, показати файл    Пробіл: позначити копію    Delete: видалити позначені    ПКМ: меню").into());
    (head, foot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_stay_in_order_in_any_window() {
        for w in [0, 200, 500, 1280, 4000] { for k in [1.0, 1.5, 2.0] { assert!(columns(w, k).windows(2).all(|c| c[0] <= c[1]), "{w} {k}"); } }
    }

    #[test]
    fn what_was_not_compared_is_said() {
        assert_eq!(skipped(&Skipped { links: 5, ..Default::default() }, false), "");
        let s = skipped(&Skipped { cloud: 12, changed: 3, unreadable: 4, links: 1 }, true);
        assert!(s.contains("остановлен") && s.contains("12") && s.contains(": 3") && s.contains(": 4"), "{s}");
        let r = Report { gone: vec![], bytes: 0, left: vec![("x".into(), Why::Failed)], stopped: true };
        assert!(removed(&r).contains("на месте: 1") && removed(&r).ends_with("Остановлено."));
    }
}

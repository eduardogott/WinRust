//! Draws the "growth" view: a folder in each row with its size then and now.
use super::{State, buttons};
use crate::{layout::{App, color}, paint::{Canvas, ONE}, texts::footer_text, toolbar};
use winrust_common::{disk::{growth::Change, shots::Saved}, mft::{ROOT, human}, search::when, style::pal, t, tf};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

/// A day, and how long ago that is.
pub(super) fn day(time: u64, now: u64) -> String {
    let (date, days) = (when::short_date(time), (now.saturating_sub(time) + 43_200) / 86_400);
    if days == 0 { return format!("{date} ({})", t!("меньше дня назад", "less than a day ago", pt: "há menos de um dia", es: "hace menos de un día", de: "vor weniger als einem Tag", fr: "il y a moins d’un jour", tw: "不到一天前", uk: "менше дня тому")); }
    tf!("{date} (дней назад: {days})", "{date} (days ago: {days})", pt: "{date} (dias atrás: {days})", es: "{date} (días atrás: {days})", de: "{date} (Tage her: {days})", fr: "{date} (jours écoulés : {days})", tw: "{date}（{days} 天前）", uk: "{date} (днів тому: {days})")
}

pub(super) fn since(time: u64, now: u64) -> String {
    let day = day(time, now);
    tf!("Сравнение с {day}", "Compared with {day}", pt: "Comparado com {day}", es: "Comparado con {day}", de: "Vergleich mit {day}", fr: "Comparé au {day}", tw: "與 {day} 比較", uk: "Порівняння з {day}")
}

fn signed(d: i64) -> String { format!("{}{}", if d < 0 { "\u{2212}" } else { "+" }, human(d.unsigned_abs())) }

/// Left edges of the columns: folder, then, now, difference; the last is where that ends.
fn columns(w: i32, k: f64) -> [i32; 5] {
    let at = |v: f64| (v * k) as i32;
    let (name, right) = (at(36.0), (w - at(20.0)).max(at(60.0)));
    let col = |v: f64| (right - at(v)).max(name);
    [name, col(310.0), col(210.0), col(110.0), right]
}

/// The text in the middle of an empty view.
fn note(g: &State, drive: char) -> String {
    let mine = t!("Сравниваются только чтения диска, которые делаете вы: сама программа по расписанию ничего не читает.", "Only the scans you make are compared: the program scans nothing on a schedule.", pt: "Só são comparadas as leituras que você faz: o programa não examina nada por agendamento.", es: "Solo se comparan los análisis que haces tú: el programa no analiza nada de forma programada.", de: "Verglichen wird nur, was Sie selbst einlesen: Nach Zeitplan liest das Programm nichts ein.", fr: "Seules les analyses que vous lancez sont comparées : le programme n’analyse rien de façon planifiée.", tw: "只會比較您自己執行的掃描：程式不會排程掃描任何內容。", uk: "Порівнюються лише читання диска, які робите ви: сама програма за розкладом нічого не читає.");
    if let Some(b) = &g.base {
        let day = day(b.time, g.now);
        return tf!("С {day} ни одна папка не выросла и не уменьшилась на 10 МБ или больше.", "Since {day} no folder grew or shrank by 10 MB or more.", pt: "Desde {day} nenhuma pasta cresceu ou diminuiu 10 MB ou mais.", es: "Desde {day} ninguna carpeta creció ni disminuyó 10 MB o más.", de: "Seit {day} ist kein Ordner um 10 MB oder mehr gewachsen oder geschrumpft.", fr: "Depuis le {day}, aucun dossier n’a grossi ni diminué de 10 Mo ou plus.", tw: "自 {day} 以來，沒有資料夾增加或減少 10 MB 以上。", uk: "Від {day} жодна папка не виросла й не зменшилася на 10 МБ або більше.");
    }
    if g.cleared { return format!("{}\n\n{mine}", t!("Сохранённые размеры удалены. Следующее чтение диска станет первым, с которым можно сравнить.", "The kept sizes were deleted. The next scan is the first one to compare with.", pt: "Os tamanhos guardados foram excluídos. A próxima leitura será a primeira para comparar.", es: "Se eliminaron los tamaños guardados. El próximo análisis será el primero con el que comparar.", de: "Die gespeicherten Größen wurden gelöscht. Der nächste Scan ist der erste, mit dem verglichen werden kann.", fr: "Les tailles conservées ont été supprimées. La prochaine analyse sera la première à laquelle comparer.", tw: "已刪除保存的大小。下一次掃描將成為第一個比較基準。", uk: "Збережені розміри видалено. Наступне читання диска стане першим, з яким можна порівняти.")); }
    match g.saved {
        Saved::Off => t!("Размеры папок не сохраняются: это выключено в Параметрах WinRust, раздел «Хранится на этом ПК». Поэтому сравнивать не с чем.", "Folder sizes are not kept: that is switched off in WinRust Settings, \"Stored on this PC\". So there is nothing to compare with.", pt: "Os tamanhos das pastas não são guardados: isso está desativado nas Configurações do WinRust, em “Armazenado neste PC”. Por isso não há com o que comparar.", es: "Los tamaños de las carpetas no se guardan: está desactivado en la Configuración de WinRust, en «Guardado en este PC». Por eso no hay con qué comparar.", de: "Ordnergrößen werden nicht gespeichert: Das ist in den WinRust-Einstellungen unter „Auf diesem PC gespeichert“ ausgeschaltet. Deshalb gibt es nichts zu vergleichen.", fr: "Les tailles des dossiers ne sont pas conservées : c’est désactivé dans les Paramètres WinRust, « Stocké sur ce PC ». Il n’y a donc rien à comparer.", tw: "未保存資料夾大小：這項功能已在 WinRust 設定的「儲存在此電腦上」中關閉，因此沒有可比較的資料。", uk: "Розміри папок не зберігаються: це вимкнено в Параметрах WinRust, розділ «Зберігається на цьому ПК». Тому порівнювати ні з чим.").into(),
        Saved::Failed => t!("Сравнить не с чем, и размеры папок этого чтения сохранить не удалось: папка %LOCALAPPDATA%\\WinRust\\disk недоступна или ведёт в другое место.", "There is nothing to compare with, and the folder sizes of this scan could not be saved: the folder %LOCALAPPDATA%\\WinRust\\disk cannot be written to or leads somewhere else.", pt: "Não há com o que comparar, e os tamanhos desta leitura não puderam ser salvos: a pasta %LOCALAPPDATA%\\WinRust\\disk não aceita gravação ou leva a outro lugar.", es: "No hay con qué comparar y no se pudieron guardar los tamaños de este análisis: no se puede escribir en la carpeta %LOCALAPPDATA%\\WinRust\\disk o lleva a otro lugar.", de: "Es gibt nichts zu vergleichen, und die Ordnergrößen dieses Scans konnten nicht gespeichert werden: Der Ordner %LOCALAPPDATA%\\WinRust\\disk ist nicht beschreibbar oder führt woandershin.", fr: "Il n’y a rien à comparer, et les tailles de cette analyse n’ont pas pu être enregistrées : le dossier %LOCALAPPDATA%\\WinRust\\disk n’est pas accessible en écriture ou mène ailleurs.", tw: "沒有可比較的資料，而且無法保存這次掃描的資料夾大小：%LOCALAPPDATA%\\WinRust\\disk 資料夾無法寫入，或指向其他位置。", uk: "Порівнювати ні з чим, і розміри папок цього читання зберегти не вдалося: папка %LOCALAPPDATA%\\WinRust\\disk недоступна або веде в інше місце.").into(),
        Saved::Yes | Saved::Already => {
            let first = tf!("Сравнивать пока не с чем: размеры папок диска {drive}: только что сохранены впервые.\nПрочитайте диск снова через несколько дней, и здесь будет видно, какие папки выросли.", "There is nothing to compare with yet: the folder sizes of drive {drive}: were saved just now for the first time.\nScan the drive again in a few days and the folders that grew are shown here.", pt: "Ainda não há com o que comparar: os tamanhos das pastas da unidade {drive}: acabaram de ser salvos pela primeira vez.\nExamine a unidade de novo daqui a alguns dias e aqui aparecerão as pastas que cresceram.", es: "Todavía no hay con qué comparar: los tamaños de las carpetas de la unidad {drive}: se acaban de guardar por primera vez.\nVuelve a analizar la unidad dentro de unos días y aquí verás las carpetas que crecieron.", de: "Noch gibt es nichts zu vergleichen: Die Ordnergrößen von Laufwerk {drive}: wurden gerade zum ersten Mal gespeichert.\nLesen Sie das Laufwerk in einigen Tagen wieder ein, dann stehen hier die gewachsenen Ordner.", fr: "Il n’y a encore rien à comparer : les tailles des dossiers du lecteur {drive}: viennent d’être enregistrées pour la première fois.\nAnalysez à nouveau le lecteur dans quelques jours et les dossiers qui ont grossi s’afficheront ici.", tw: "目前沒有可比較的資料：磁碟機 {drive}: 的資料夾大小剛剛首次保存。\n幾天後再次掃描磁碟機，這裡就會顯示變大的資料夾。", uk: "Порівнювати поки ні з чим: розміри папок диска {drive}: щойно збережено вперше.\nПрочитайте диск знову за кілька днів, і тут буде видно, які папки виросли.");
            format!("{first}\n\n{mine}")
        }
    }
}

fn path(drive: char, c: &Change) -> String { format!(r"{drive}:\{}", c.path) }

/// Without the folders that are in the list themselves.
fn rest_text() -> &'static str { t!("без папок с отдельными строками", "without the folders that have rows of their own", pt: "sem as pastas que têm linha própria", es: "sin las carpetas que tienen fila propia", de: "ohne die Ordner mit eigener Zeile", fr: "sans les dossiers qui ont leur propre ligne", tw: "不含另外列出的資料夾", uk: "без папок з окремими рядками") }

fn then_text(c: &Change, floor: u64) -> String { c.then.map_or_else(|| format!("< {}", human(floor).replace(".0", "")), human) }

fn now_text(c: &Change) -> String { if c.id.is_none() { t!("нет", "gone", pt: "não existe", es: "no está", de: "weg", fr: "disparu", tw: "已不存在", uk: "немає").into() } else { human(c.now) } }

/// Draws the view. Returns the texts above and below it.
pub(crate) fn draw(a: &mut App, c: &Canvas) -> (String, String) {
    a.scroll(a.top as i64, c.h);
    toolbar::draw(a, c, buttons(a));
    let (k, p, (first, row, fit)) = (a.k(), pal(), a.grid(c.h));
    let g = &a.grew;
    let mut head = format!("{}:", a.drive);
    if let (Some(b), Some(t)) = (&g.base, &a.tree) {
        let d = (t.size(ROOT) as i128 - b.all[0].size as i128).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        head += &tf!("    всего: {0}, было {1}    {2}", "    in all: {0}, was {1}    {2}", pt: "    no total: {0}, antes {1}    {2}", es: "    en total: {0}, antes {1}    {2}", de: "    insgesamt: {0}, vorher {1}    {2}", fr: "    au total : {0}, avant {1}    {2}", tw: "    合計：{0}，先前 {1}    {2}", uk: "    усього: {0}, було {1}    {2}", human(t.size(ROOT)), human(b.all[0].size), signed(d));
    }
    let floor = g.base.as_ref().map_or(0, |b| b.floor);
    if g.rows.is_empty() {
        let pad = (24.0 * k) as i32;
        c.text(&note(g, a.drive), RECT { left: pad, top: first + row, right: (c.w - pad).max(pad), bottom: c.h - a.bars().1 }, p.dim, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
        return (head, if g.said.is_empty() { a.status.clone() } else { g.said.clone() });
    }
    let (col, gap) = (columns(c.w, k), (8.0 * k) as i32);
    let right = (ONE & !DT_LEFT) | DT_RIGHT;
    let cell = |y: i32, x0: i32, x1: i32| RECT { left: x0, top: y, right: (x1 - gap).max(x0), bottom: y + row };
    let titles = [t!("Папка", "Folder", pt: "Pasta", es: "Carpeta", de: "Ordner", fr: "Dossier", tw: "資料夾", uk: "Папка"), t!("Было", "Then", pt: "Antes", es: "Antes", de: "Vorher", fr: "Avant", tw: "先前", uk: "Було"),
        t!("Сейчас", "Now", pt: "Agora", es: "Ahora", de: "Jetzt", fr: "Maintenant", tw: "現在", uk: "Зараз"), t!("Разница", "Difference", pt: "Diferença", es: "Diferencia", de: "Unterschied", fr: "Différence", tw: "差異", uk: "Різниця")];
    for (n, s) in titles.into_iter().enumerate() { c.text(s, cell(first - row, col[n], col[n + 1]), p.dim, if n == 0 { ONE } else { right }); }
    for (n, r) in g.rows.iter().enumerate().skip(a.top).take(fit) {
        let (y, up) = (first + row * (n - a.top) as i32, r.diff() > 0);
        if n == a.row { c.fill(&RECT { left: 0, top: y, right: c.w, bottom: y + row }, p.hover); }
        let side = (12.0 * k) as i32;
        let name = r.path.rsplit('\\').next().unwrap_or("");
        c.fill(&RECT { left: side, top: y + (row - side) / 2, right: 2 * side, bottom: y + (row + side) / 2 }, color(name, true)); // as on the map
        // the mark of a remainder has its own place: a long path must not push it out
        let mark = if r.rest { format!("  ({})", t!("остальное", "the rest", pt: "restante", es: "el resto", de: "Rest", fr: "le reste", tw: "其餘", uk: "решта")) } else { String::new() };
        let room = cell(y, col[0], col[1]);
        let full = path(a.drive, r);
        let end = (room.left + c.width(&full)).min((room.right - c.width(&mark)).max(room.left));
        c.text(&full, RECT { right: end, ..room }, if r.id.is_some() { p.text } else { p.dim }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX);
        c.text(&mark, RECT { left: end, ..room }, p.dim, ONE);
        c.text(&then_text(r, floor), cell(y, col[1], col[2]), p.dim, right);
        c.text(&now_text(r), cell(y, col[2], col[3]), p.dim, right);
        c.text(&signed(r.diff()), cell(y, col[3], col[4]), if up { p.accent } else { p.text }, right);
    }
    if let Some((track, thumb)) = a.bar(c.w, c.h) { c.bar(&track, &thumb, k); }
    let full = g.rows.get(a.row).filter(|_| g.said.is_empty()).map(|r| {
        let rest = if r.rest { format!("    {}", rest_text()) } else { String::new() };
        format!("{}    {} \u{2192} {}{rest}", path(a.drive, r), then_text(r, floor), now_text(r))
    });
    (head, footer_text(&g.said, full, String::new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_stay_in_order_in_any_window() {
        for w in [0, 200, 500, 1280, 4000] { for k in [1.0, 1.5, 2.0] { assert!(columns(w, k).windows(2).all(|c| c[0] <= c[1]), "{w} {k}"); } }
    }

    #[test]
    fn sizes_have_a_sign() {
        assert_eq!((signed(5 << 20), signed(-(5 << 30)), signed(0)), ("+5.0 MB".into(), "\u{2212}5.0 GB".into(), "+0.0 B".into()));
        assert!(signed(i64::MIN).starts_with('\u{2212}'));
    }

    #[test]
    fn an_empty_view_says_why() {
        let of = |saved| note(&State { saved, ..Default::default() }, 'D');
        assert!(of(Saved::Yes).contains("впервые") && of(Saved::Yes).contains("D:") && of(Saved::Yes).contains("по расписанию"));
        assert!(of(Saved::Off).contains("выключено") && of(Saved::Failed).contains(r"%LOCALAPPDATA%\WinRust\disk"));
        assert!(note(&State { cleared: true, ..Default::default() }, 'D').contains("удалены"));
    }
}

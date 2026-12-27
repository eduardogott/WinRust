//! The page "Data use": per program today, this month and last month, and the switch for the note about new programs.
use super::{PAGE_USAGE, STATE, USAGE, ctl_h, lists, open_page, show};
use crate::{data::{meter, usage::{Bytes, Line, OTHER, TOTAL}}, firewall::rules, watch};
use std::cell::{Cell, RefCell};
use winrust_common::{t, tf};
use winrust_gui::gui::*;

thread_local! {
    /// This page is open.
    pub static OPEN: Cell<bool> = const { Cell::new(false) };
    /// `--show`: the program to choose once the first tables are here.
    static WANTED: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Col { Program, Today, Month, Last }

#[derive(Default)]
pub struct View {
    pub lines: Vec<Line>,
    rows: Vec<usize>,
    pub chosen: Option<String>,
    /// Asked for with `--show` and maybe not counted at all: its row stays.
    pinned: Option<String>,
    pub sort: Option<(Col, bool)>,
}

pub fn name(program: &str) -> String {
    match program {
        TOTAL => t!("Весь компьютер (весь трафик)", "This PC (all traffic)", ja: "この PC（すべての通信）", pt: "Este PC (todo o tráfego)", zh: "本机（全部流量）", es: "Este PC (todo el tráfico)", de: "Dieser PC (gesamter Verkehr)", fr: "Ce PC (tout le trafic)", tw: "本機（全部流量）", uk: "Увесь комп’ютер (весь трафік)").into(),
        OTHER => t!("Прочее", "Other", ja: "その他", pt: "Outros", zh: "其他", es: "Otros", de: "Sonstiges", fr: "Autres", tw: "其他", uk: "Інше").into(),
        path => rules::file_name(path).into(),
    }
}

/// "1.4 GB"; nothing for nothing.
pub fn amount(b: Bytes) -> String {
    let n = b.0.saturating_add(b.1);
    let units = [t!("КБ", "KB", pt: "KB", es: "KB", de: "KB", fr: "Ko", tw: "KB", uk: "КБ"), t!("МБ", "MB", pt: "MB", es: "MB", de: "MB", fr: "Mo", tw: "MB", uk: "МБ"), t!("ГБ", "GB", pt: "GB", es: "GB", de: "GB", fr: "Go", tw: "GB", uk: "ГБ")];
    if n == 0 { return String::new(); }
    let (mut value, mut unit) = (n as f64 / 1024.0, 0);
    while value >= 1000.0 && unit < 2 { value /= 1024.0; unit += 1; }
    let text = if unit == 0 { format!("{:.0}", value.ceil()) } else { format!("{value:.1}").replace('.', t!(",", ".", pt: ",", es: ",", de: ",", fr: ",", tw: ".", uk: ",")) };
    format!("{text} {}", units[unit])
}

impl View {
    /// New numbers from the worker.
    pub fn set(&mut self, lines: Vec<Line>) {
        self.lines = lines;
        self.keep_pinned();
    }

    fn keep_pinned(&mut self) {
        let Some(path) = &self.pinned else { return };
        if !self.lines.iter().any(|l| rules::same_path(&l.program, path)) {
            self.lines.push(Line { program: path.clone(), ..Line::default() });
        }
    }

    fn pin(&mut self, path: &str) {
        self.pinned = Some(path.to_string());
        self.keep_pinned();
        self.chosen = self.lines.iter().find(|l| rules::same_path(&l.program, path)).map(|l| l.program.clone());
    }

    pub fn sort_of(&self) -> (Col, bool) { self.sort.unwrap_or((Col::Month, true)) }

    /// Filtered and sorted; the PC's total always first. (rows, chosen)
    pub fn arrange(&mut self, needle: &str) -> (usize, Option<usize>) {
        let needle = needle.to_lowercase();
        let lines = &self.lines;
        let mut rows: Vec<usize> = (0..lines.len()).filter(|&i| {
            let text = format!("{} {}", name(&lines[i].program), lines[i].program).to_lowercase();
            needle.split_whitespace().all(|word| text.contains(word))
        }).collect();
        let (by, down) = self.sort_of();
        let sum = |b: Bytes| b.0.saturating_add(b.1);
        rows.sort_by(|&a, &b| {
            let (x, y) = (&lines[a], &lines[b]);
            let o = match by {
                Col::Program => name(&x.program).to_lowercase().cmp(&name(&y.program).to_lowercase()),
                Col::Today => sum(x.today).cmp(&sum(y.today)),
                Col::Month => sum(x.month).cmp(&sum(y.month)),
                Col::Last => sum(x.last).cmp(&sum(y.last)),
            };
            (x.program != TOTAL).cmp(&(y.program != TOTAL)).then(if down { o.reverse() } else { o }).then_with(|| x.program.cmp(&y.program))
        });
        self.rows = rows;
        (self.rows.len(), self.chosen.as_ref().and_then(|c| self.rows.iter().position(|&i| lines[i].program == *c)))
    }

    pub fn line(&self, row: usize) -> Option<&Line> { self.lines.get(*self.rows.get(row)?) }

    pub fn choose(&mut self, row: Option<usize>) { self.chosen = row.and_then(|i| self.line(i)).map(|l| l.program.clone()); }

    /// The exe of the chosen row, for "Block" and "Show in folder".
    pub fn chosen_path(&self) -> Option<String> { self.chosen.clone().filter(|p| rules::valid_path(p)) }

    pub fn cell(&self, row: usize, col: Col) -> String {
        let Some(l) = self.line(row) else { return String::new() };
        match col { Col::Program => name(&l.program), Col::Today => amount(l.today), Col::Month => amount(l.month), Col::Last => amount(l.last) }
    }

    /// Down and up of the chosen row, for the status line.
    pub fn detail(&self) -> Option<String> {
        let l = self.lines.iter().find(|l| Some(&l.program) == self.chosen.as_ref())?;
        let some = |n: u64| Some(amount((n, 0))).filter(|a| !a.is_empty()).unwrap_or_else(|| "0".into());
        let pair = |b: Bytes| format!("↓ {}  ↑ {}", some(b.0), some(b.1));
        Some(tf!("Сегодня: {}. Этот месяц: {}. {}", "Today: {}. This month: {}. {}", pt: "Hoje: {}. Este mês: {}. {}", es: "Hoy: {}. Este mes: {}. {}", de: "Heute: {}. Dieser Monat: {}. {}", fr: "Aujourd’hui : {}. Ce mois : {}. {}", tw: "今天：{}。本月：{}。{}", uk: "Сьогодні: {}. Цей місяць: {}. {}", pair(l.today), pair(l.month), if rules::valid_path(&l.program) { l.program.as_str() } else { "" }))
    }
}

pub fn columns() -> Vec<(Col, &'static str, i32)> {
    vec![
        (Col::Program, t!("Программа", "Program", pt: "Programa", es: "Programa", de: "Programm", fr: "Programme", tw: "程式", uk: "Програма"), 0),
        (Col::Today, t!("Сегодня", "Today", ja: "今日", pt: "Hoje", zh: "今天", es: "Hoy", de: "Heute", fr: "Aujourd’hui", tw: "今天", uk: "Сьогодні"), 130),
        (Col::Month, t!("Этот месяц", "This month", ja: "今月", pt: "Este mês", zh: "本月", es: "Este mes", de: "Dieser Monat", fr: "Ce mois-ci", tw: "本月", uk: "Цей місяць"), 140),
        (Col::Last, t!("Прошлый месяц", "Last month", ja: "先月", pt: "Mês passado", zh: "上月", es: "Mes pasado", de: "Letzter Monat", fr: "Mois dernier", tw: "上個月", uk: "Минулий місяць"), 140),
    ]
}

/// Says what is counted and what is not.
pub fn explanation() -> String {
    let base = t!("Считается только то, что прошло, пока работает WinRust Network (окно или уведомления в фоне). По программам — только когда окно запущено от администратора; весь компьютер — по счётчикам сетевых карт. По программам учитывается и обмен внутри компьютера.", "Only what goes through while WinRust Network runs is counted (this window, or the background notes). Per program only while the window runs as administrator; \"This PC\" comes from the network cards' own counters. Per-program numbers include traffic that stays inside this PC.", ja: "WinRust Network の実行中の通信だけを数えます（このウィンドウまたは常駐通知）。プログラム別はウィンドウを管理者として実行中のみ。「この PC」はネットワーク カードのカウンターです。プログラム別の値には PC 内部の通信も含まれます。", pt: "Só conta o que passa enquanto o WinRust Network está em execução (esta janela ou os avisos em segundo plano). Por programa, apenas com a janela como administrador; \"Este PC\" vem dos contadores das placas de rede. Os valores por programa incluem o tráfego interno do PC.", zh: "仅统计 WinRust Network 运行期间的流量（本窗口或后台通知）。按程序统计仅在窗口以管理员身份运行时进行；“本机”来自网卡计数器。按程序的数值包含本机内部流量。", es: "Solo se cuenta lo que pasa mientras WinRust Network está en marcha (esta ventana o los avisos en segundo plano). Por programa, solo con la ventana como administrador; «Este PC» viene de los contadores de las tarjetas de red. Las cifras por programa incluyen el tráfico interno del PC.", de: "Gezählt wird nur, was durchläuft, während WinRust Network läuft (dieses Fenster oder die Hinweise im Hintergrund). Je Programm nur, wenn das Fenster als Administrator läuft; „Dieser PC“ stammt aus den Zählern der Netzwerkkarten. Werte je Programm enthalten auch Verkehr innerhalb des PCs.", fr: "Seul ce qui passe pendant que WinRust Network fonctionne est compté (cette fenêtre ou les avis en arrière-plan). Par programme, seulement avec la fenêtre en administrateur ; « Ce PC » vient des compteurs des cartes réseau. Les chiffres par programme incluent le trafic interne au PC.", tw: "僅計算 WinRust Network 執行期間的流量（此視窗或背景通知）。依程式統計僅在視窗以系統管理員身分執行時進行；「本機」來自網路卡計數器。依程式的數值包含本機內部流量。", uk: "Рахується лише те, що пройшло, поки працює WinRust Network (це вікно або фонові сповіщення). За програмами — лише коли вікно запущене від адміністратора; увесь комп’ютер — за лічильниками мережевих карт. За програмами враховується й обмін усередині комп’ютера.");
    base.into()
}

pub fn notify_label() -> &'static str { t!("Сообщать, когда программа впервые выходит в сеть", "Tell me when a program goes online for the first time", ja: "プログラムが初めて接続したら知らせる", pt: "Avisar quando um programa acessar a internet pela primeira vez", zh: "程序首次联网时通知我", es: "Avisarme cuando un programa se conecte por primera vez", de: "Melden, wenn ein Programm zum ersten Mal online geht", fr: "Me prévenir quand un programme se connecte pour la première fois", tw: "程式第一次連上網路時通知我", uk: "Повідомляти, коли програма вперше виходить у мережу") }

pub fn clear_label() -> &'static str { t!("Очистить…", "Clear…", ja: "消去…", pt: "Limpar…", zh: "清除…", es: "Borrar…", de: "Leeren…", fr: "Effacer…", tw: "清除…", uk: "Очистити…") }

pub fn clear(h: HWND) {
    if !confirm(h, t!("Удалить всё, что подсчитано о трафике?", "Delete everything counted about data use?", ja: "通信量の記録をすべて削除しますか？", pt: "Excluir tudo o que foi contado sobre o uso de dados?", zh: "删除所有流量统计吗？", es: "¿Borrar todo lo contado sobre el uso de datos?", de: "Alles Gezählte zum Datenverbrauch löschen?", fr: "Supprimer tout ce qui a été compté ?", tw: "要刪除所有流量統計嗎？", uk: "Видалити все, що пораховано про трафік?")) { return; }
    if !meter::clear() {
        info(h, t!("Не удалось очистить: файл занят.", "Could not clear: the file is in use.", pt: "Não foi possível limpar: o arquivo está em uso.", es: "No se pudo borrar: el archivo está en uso.", de: "Leeren nicht möglich: Die Datei ist in Benutzung.", fr: "Impossible d’effacer : le fichier est utilisé.", tw: "無法清除：檔案使用中。", uk: "Не вдалося очистити: файл зайнятий."));
    }
    STATE.with_borrow_mut(|s| s.usage.lines.clear());
    show(h);
    crate::data::order(crate::data::Order::Refresh);
}

/// The checkbox was clicked: it shows what is really set.
pub fn toggle_notify(h: HWND, box_: HWND) {
    let want = send(box_, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    if !watch::set(want) {
        info(h, t!("Не удалось изменить автозагрузку.", "The startup entry could not be changed.", pt: "Não foi possível alterar a entrada de inicialização.", es: "No se pudo cambiar la entrada de inicio.", de: "Der Autostart-Eintrag ließ sich nicht ändern.", fr: "Impossible de modifier l’entrée de démarrage.", tw: "無法變更啟動項目。", uk: "Не вдалося змінити автозавантаження."));
    }
    show_notify(box_);
}

/// The button shows the switch as it is.
pub fn show_notify(box_: HWND) {
    let on = watch::on();
    send(box_, BM_SETCHECK, if on { BST_CHECKED as usize } else { 0 }, 0);
    super::mark(super::NOTIFY, on);
}

/// `--show path`: chooses that program now, or when the first tables arrive.
pub fn want(h: HWND, path: String) {
    WANTED.set(Some(path));
    if STATE.with_borrow(|s| s.ready) { apply_wanted(h); }
}

/// The program's row among the connections; if it has none any more, its row in "Data use", where it can be blocked too.
pub fn apply_wanted(h: HWND) {
    let Some(path) = WANTED.take() else { return };
    let found = STATE.with_borrow_mut(|s| {
        let key = s.programs.iter().find(|p| p.path.as_deref().is_some_and(|x| rules::same_path(x, &path))).map(|p| p.key.clone());
        match key {
            Some(key) => { s.program = Some(key); true }
            None => {
                s.usage.pin(&path);
                false
            }
        }
    });
    set_text(ctl_h(super::FILTER), "");
    send(ctl_h(super::INTERNET), BM_SETCHECK, 0, 0);
    super::mark(super::INTERNET, false);
    open_page(h, if found { super::PAGE_CONNS } else { PAGE_USAGE });
    let list = if found { super::PROGRAMS } else { USAGE };
    unsafe { SetFocus(ctl_h(list)) };
    if let Some(row) = selected(ctl_h(list)) { send(ctl_h(list), LVM_ENSUREVISIBLE, row, 0); }
    lists::stretch(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_total_stays_on_top_and_amounts_are_short() {
        let line = |p: &str, n: u64| Line { program: p.into(), month: (n, 0), ..Line::default() };
        let mut v = View { lines: vec![line(r"C:\b.exe", 5), line(TOTAL, 1), line(r"C:\a.exe", 9)], chosen: Some(r"C:\b.exe".into()), ..View::default() };
        assert_eq!(v.arrange(""), (3, Some(2)));
        assert_eq!(v.line(0).unwrap().program, TOTAL);
        assert_eq!(v.cell(1, Col::Program), "a.exe");
        assert_eq!(v.arrange("a.exe"), (1, None));
        assert_eq!([(0, 0), (1, 0), (1 << 20, 0), (3 << 29, 3 << 29)].map(amount), ["".to_string(), "1 КБ".into(), "1,0 МБ".into(), "3,0 ГБ".into()]);
    }
}

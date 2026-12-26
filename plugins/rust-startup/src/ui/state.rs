//! What the window shows: which entries, in which order, and which one is chosen. No Windows calls here.
use crate::{entry::{self, Entry, info::Info}, seen::Key};
use std::{cmp::Ordering, collections::HashSet};
use winrust_common::{autostart::Source, t};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Col {
    Name,
    State,
    Publisher,
    Place,
    Command,
}

pub const COLS: [Col; 5] = [Col::Name, Col::State, Col::Publisher, Col::Place, Col::Command];

/// The choices of the "where from" box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    All,
    New,
    Off,
    Run,
    Folders,
    Tasks,
    Services,
    Apps,
    Once,
    Policy,
    Unusual,
}

impl Group {
    pub const ALL: [Group; 11] = [Group::All, Group::New, Group::Off, Group::Run, Group::Folders, Group::Tasks, Group::Services, Group::Apps, Group::Once, Group::Policy, Group::Unusual];

    pub fn label(self) -> &'static str {
        match self {
            Group::All => t!("Все места", "All places", ja: "すべての場所", pt: "Todos os locais", zh: "所有位置", es: "Todos los lugares", de: "Alle Orte", fr: "Tous les emplacements", tr: "Tüm yerler", tw: "所有位置", ko: "모든 위치", uk: "Усі місця"),
            Group::New => t!("Только новые", "Only new ones", ja: "新しい項目のみ", pt: "Só as novas", zh: "仅新条目", es: "Solo las nuevas", de: "Nur neue", fr: "Nouvelles seulement", tr: "Yalnızca yeniler", tw: "僅新項目", ko: "새 항목만", uk: "Лише нові"),
            Group::Off => t!("Только отключённые", "Only turned off", ja: "無効な項目のみ", pt: "Só as desativadas", zh: "仅已禁用", es: "Solo las desactivadas", de: "Nur ausgeschaltete", fr: "Désactivées seulement", tr: "Yalnızca devre dışı olanlar", tw: "僅已關閉", ko: "사용 안 함 항목만", uk: "Лише вимкнені"),
            Group::Run => t!("Реестр", "Registry", ja: "レジストリ", pt: "Registro", zh: "注册表", es: "Registro", de: "Registrierung", fr: "Registre", tr: "Kayıt defteri", tw: "登錄檔", ko: "레지스트리", uk: "Реєстр"),
            Group::Folders => t!("Папки автозагрузки", "Startup folders", ja: "スタートアップ フォルダー", pt: "Pastas Inicializar", zh: "启动文件夹", es: "Carpetas Inicio", de: "Autostart-Ordner", fr: "Dossiers de démarrage", tr: "Başlangıç klasörleri", tw: "啟動資料夾", ko: "시작프로그램 폴더", uk: "Теки автозавантаження"),
            Group::Tasks => t!("Планировщик заданий", "Task Scheduler", ja: "タスク スケジューラ", pt: "Agendador de Tarefas", zh: "任务计划程序", es: "Programador de tareas", de: "Aufgabenplanung", fr: "Planificateur de tâches", tr: "Görev Zamanlayıcı", tw: "工作排程器", ko: "작업 스케줄러", uk: "Планувальник завдань"),
            Group::Services => t!("Службы", "Services", ja: "サービス", pt: "Serviços", zh: "服务", es: "Servicios", de: "Dienste", fr: "Services", tr: "Hizmetler", tw: "服務", ko: "서비스", uk: "Служби"),
            Group::Apps => t!("Приложения Microsoft Store", "Microsoft Store apps", ja: "Microsoft Store アプリ", pt: "Apps da Microsoft Store", zh: "Microsoft Store 应用", es: "Aplicaciones de Microsoft Store", de: "Microsoft Store-Apps", fr: "Applications Microsoft Store", tr: "Microsoft Store uygulamaları", tw: "Microsoft Store 應用程式", ko: "Microsoft Store 앱", uk: "Застосунки Microsoft Store"),
            Group::Once => t!("Однократный запуск", "Runs once", ja: "1 回だけ実行", pt: "Execução única", zh: "运行一次", es: "Se ejecuta una vez", de: "Einmaliger Start", fr: "Exécution unique", tr: "Bir kez çalışanlar", tw: "僅執行一次", ko: "한 번 실행", uk: "Одноразовий запуск"),
            Group::Policy => t!("Политики", "Policies", ja: "ポリシー", pt: "Políticas", zh: "策略", es: "Directivas", de: "Richtlinien", fr: "Stratégies", tr: "İlkeler", tw: "原則", ko: "정책", uk: "Політики"),
            Group::Unusual => t!("Необычные места", "Unusual places", ja: "通常と異なる場所", pt: "Locais incomuns", zh: "异常位置", es: "Lugares inusuales", de: "Ungewöhnliche Orte", fr: "Emplacements inhabituels", tr: "Alışılmadık yerler", tw: "不尋常的位置", ko: "특이한 위치", uk: "Незвичні місця"),
        }
    }

    fn holds(self, r: &Row) -> bool {
        let s = r.entry.item.source;
        match self {
            Group::All => true,
            Group::New => r.fresh,
            Group::Off => !r.entry.item.enabled,
            Group::Run => matches!(s, Source::HkcuRun | Source::HklmRun | Source::HklmRun32),
            Group::Folders => matches!(s, Source::UserFolder | Source::CommonFolder),
            Group::Tasks => s == Source::Task,
            Group::Services => s == Source::Service,
            Group::Apps => s == Source::Package,
            Group::Once => s.once(),
            Group::Policy => s.policy(),
            Group::Unusual => s.unusual(),
        }
    }
}

pub struct Row {
    pub entry: Entry,
    pub id: String,
    /// Not seen in this window before.
    pub fresh: bool,
    /// Place in the image list, once the icon is known.
    pub image: Option<i32>,
}

impl Row {
    pub fn state_text(&self) -> String {
        let on = match (self.entry.item.source.unusual(), self.entry.item.enabled) {
            (true, _) => t!("Действует", "Active", ja: "動作中", pt: "Ativo", zh: "生效中", es: "Activo", de: "Aktiv", fr: "Actif", tr: "Etkin", tw: "作用中", ko: "작동 중", uk: "Діє"),
            (_, true) => t!("Включено", "On", ja: "有効", pt: "Ativado", zh: "已启用", es: "Activado", de: "Ein", fr: "Activé", tr: "Etkin", tw: "開啟", ko: "사용", uk: "Увімкнено"),
            _ => t!("Отключено", "Off", ja: "無効", pt: "Desativado", zh: "已禁用", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Devre dışı", tw: "關閉", ko: "사용 안 함", uk: "Вимкнено"),
        };
        let mut s = String::from(on);
        if self.fresh {
            s = format!("{s}, {}", t!("новое", "new", ja: "新規", pt: "novo", zh: "新增", es: "nuevo", de: "neu", fr: "nouveau", tr: "yeni", tw: "新", ko: "새 항목", uk: "нове"));
        }
        if self.entry.missing() {
            s = format!("{s}, {}", t!("файла нет", "file missing", ja: "ファイルなし", pt: "arquivo ausente", zh: "文件缺失", es: "falta el archivo", de: "Datei fehlt", fr: "fichier absent", tr: "dosya yok", tw: "檔案遺失", ko: "파일 없음", uk: "файлу немає"));
        }
        s
    }

    pub fn cell(&self, col: Col) -> String {
        match col {
            Col::Name => self.entry.title.clone(),
            Col::State => self.state_text(),
            Col::Publisher => self.entry.publisher(),
            Col::Place => self.entry.item.source_label().into(),
            Col::Command => entry::info::clean_long(&self.entry.command),
        }
    }
}

pub struct State {
    rows: Vec<Row>,
    /// Places in `rows` of what the list shows, in its order.
    shown: Vec<usize>,
    pub needle: String,
    pub group: Group,
    pub hide_microsoft: bool,
    pub sort: (Col, bool),
    /// The id of the chosen entry: it stays chosen when the list is read again.
    pub chosen: Option<String>,
    pub ready: bool,
}

impl State {
    pub fn new() -> State {
        State { rows: vec![], shown: vec![], needle: String::new(), group: Group::All, hide_microsoft: false, sort: (Col::Name, false), chosen: None, ready: false }
    }

    /// A new list. Icons, signatures and "new" marks that are known already stay, so nothing flickers.
    pub fn take(&mut self, entries: Vec<Entry>) {
        let mut old: std::collections::HashMap<String, Row> = std::mem::take(&mut self.rows).into_iter().map(|r| (r.id.clone(), r)).collect();
        let kept = self.chosen.as_ref().and_then(|id| old.get(id)).map(|r| (r.entry.item.source, r.entry.item.name.clone()));
        self.rows = entries.into_iter().map(|mut entry| {
            let id = entry.id();
            let before = old.remove(&id).filter(|r| r.entry.target == entry.target);
            let (fresh, image) = before.as_ref().map_or((false, None), |r| (r.fresh, r.image));
            if let Some(r) = before {
                entry.info = r.entry.info;
            }
            Row { entry, id, fresh, image }
        }).collect();
        // the same entry with another command is still the one the user looks at
        if let Some((source, name)) = kept.filter(|_| self.chosen().is_none()) {
            self.chosen = self.rows.iter().find(|r| r.entry.item.source == source && r.entry.item.name == name).map(|r| r.id.clone());
        }
        self.ready = true;
    }

    pub fn mark_fresh(&mut self, keys: Vec<Key>) {
        let keys: HashSet<Key> = keys.into_iter().collect();
        for r in &mut self.rows {
            r.fresh |= keys.contains(&(r.entry.item.source, r.entry.item.name.clone()));
        }
    }

    /// What was found out about a file, for each entry that runs it. `image` as in `Row`.
    pub fn learn(&mut self, path: &str, info: &Info, image: Option<i32>) {
        for r in self.rows.iter_mut().filter(|r| r.entry.file().is_some_and(|f| f.eq_ignore_ascii_case(path))) {
            r.entry.info = info.clone();
            r.image = image.or(r.image);
        }
    }

    fn visible(&self, r: &Row, needle: &str) -> bool {
        let e = &r.entry;
        if e.windows_own() || e.undecided() || self.hide_microsoft && e.microsoft() && !r.fresh || !self.group.holds(r) {
            return false;
        }
        needle.split_whitespace().all(|word| {
            [e.title.as_str(), &e.item.name, &e.command, &e.item.command, &e.publisher(), &e.info.description, e.item.source_label()].iter().any(|s| s.to_lowercase().contains(word))
        })
    }

    pub fn has_image(&self, path: &str) -> bool {
        self.rows.iter().any(|r| r.image.is_some() && r.entry.file().is_some_and(|f| f.eq_ignore_ascii_case(path)))
    }

    /// Filters and sorts again.
    pub fn arrange(&mut self) {
        let needle = self.needle.to_lowercase();
        let mut shown: Vec<(usize, String, String)> = (0..self.rows.len()).filter(|&i| self.visible(&self.rows[i], &needle))
            .map(|i| (i, self.rows[i].cell(self.sort.0).to_lowercase(), self.rows[i].entry.title.to_lowercase())).collect();
        shown.sort_by(|a, b| {
            let by = match (a.1.is_empty(), b.1.is_empty()) {
                (true, false) => return Ordering::Greater, // nothing known: last, whichever way it is sorted
                (false, true) => return Ordering::Less,
                _ => a.1.cmp(&b.1),
            };
            (if self.sort.1 { by.reverse() } else { by }).then_with(|| a.2.cmp(&b.2)).then_with(|| a.0.cmp(&b.0))
        });
        self.shown = shown.into_iter().map(|s| s.0).collect();
    }

    /// A click on a column's title; a second one turns the order round.
    pub fn sort_by(&mut self, col: Col) {
        self.sort = (col, self.sort.0 == col && !self.sort.1);
    }

    pub fn count(&self) -> usize {
        self.shown.len()
    }

    pub fn row(&self, at: usize) -> Option<&Row> {
        self.rows.get(*self.shown.get(at)?)
    }

    pub fn chosen(&self) -> Option<&Row> {
        let id = self.chosen.as_ref()?;
        self.rows.iter().find(|r| r.id == *id)
    }

    /// Where the chosen entry is in the list; None when the filter hides it.
    pub fn chosen_at(&self) -> Option<usize> {
        let id = self.chosen.as_ref()?;
        self.shown.iter().position(|&i| self.rows[i].id == *id)
    }

    /// The first new entry that is shown.
    pub fn first_fresh(&self) -> Option<usize> {
        self.shown.iter().position(|&i| self.rows[i].fresh)
    }

    pub fn fresh_count(&self) -> usize {
        self.rows.iter().filter(|r| r.fresh && !r.entry.windows_own()).count()
    }

    /// For typing the first letters in the list: the next row from `from` on whose name starts with `text`.
    pub fn starting_with(&self, text: &str, from: usize) -> Option<usize> {
        let (text, n) = (text.to_lowercase(), self.shown.len());
        (0..n).map(|i| (from + i) % n).find(|&i| self.rows[self.shown[i]].entry.title.to_lowercase().starts_with(&text))
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

//! What a removed program left behind: `names.rs` (when a name matches), `policy.rs` (what may go at all), `subject.rs`
//! (what is known of the program before it goes), `scan.rs`, `keys.rs`, `links.rs` and `tasks.rs` (looking for it).
pub mod keys;
pub mod links;
pub mod names;
pub mod policy;
pub mod scan;
pub mod subject;
pub mod tasks;

use policy::{Other, World, low};
use winrust_common::{folders::known, guard, launch, programs::{self, sizes}, t, tf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Folder, Menu, Link, Key, Value, Service, Task }

/// One thing to remove. This is all the administrator copy is told.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Item {
    pub kind: Kind,
    /// A folder or file, a key as `HKLM\...` (a service: its key), or a task's path in the scheduler.
    pub path: String,
    /// The value's name; empty for every other kind.
    pub value: String,
}

impl Item {
    pub fn new(kind: Kind, path: impl Into<String>) -> Item {
        Item { kind, path: path.into(), value: String::new() }
    }

    /// Changed only by an administrator?
    pub fn is_machine(&self, w: &World) -> bool {
        match self.kind {
            Kind::Folder | Kind::Menu | Kind::Link => w.is_machine(&self.path),
            Kind::Key | Kind::Value => self.path.get(..4).is_some_and(|r| r.eq_ignore_ascii_case("HKLM")),
            Kind::Service | Kind::Task => true,
        }
    }

    pub fn is_registry(&self) -> bool {
        matches!(self.kind, Kind::Key | Kind::Value | Kind::Service)
    }

    /// One line for a list. Characters that would fake another line or reorder it are shown as spaces.
    pub fn text(&self) -> String {
        let s = match self.kind {
            Kind::Value => format!("{} → {}", self.path, self.value),
            Kind::Service => tf!("Служба: {}", "Service: {}", pt: "Serviço: {}", es: "Servicio: {}", de: "Dienst: {}", fr: "Service : {}", tw: "服務：{}", uk: "Служба: {}", self.path.rsplit('\\').next().unwrap_or("")),
            Kind::Task => tf!("Задание планировщика: {}", "Scheduled task: {}", pt: "Tarefa agendada: {}", es: "Tarea programada: {}", de: "Geplante Aufgabe: {}", fr: "Tâche planifiée : {}", tw: "排定的工作：{}", uk: "Завдання планувальника: {}", self.path),
            _ => self.path.clone(),
        };
        s.chars().map(|c| if c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}') { ' ' } else { c }).collect()
    }
}

/// Why something is on the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { Installed, Named, Company, Points, Entry, StoreData }

impl Why {
    pub fn text(self) -> &'static str {
        match self {
            Why::Installed => t!("Папка установки программы", "The program's install folder", pt: "Pasta de instalação do programa", es: "Carpeta de instalación del programa", de: "Installationsordner des Programms", fr: "Dossier d’installation du programme", tw: "程式的安裝資料夾", uk: "Папка встановлення програми"),
            Why::Named => t!("Называется так же, как программа", "Has the program's name", pt: "Tem o nome do programa", es: "Tiene el nombre del programa", de: "Trägt den Namen des Programms", fr: "Porte le nom du programme", tw: "名稱與程式相同", uk: "Має назву програми"),
            Why::Company => t!("Имя издателя и программы", "The publisher's and the program's name", pt: "Nome do fornecedor e do programa", es: "Nombre del editor y del programa", de: "Name von Herausgeber und Programm", fr: "Nom de l’éditeur et du programme", tw: "發行者與程式的名稱", uk: "Назва видавця та програми"),
            Why::Points => t!("Запускает файл этой программы", "Starts a file of this program", pt: "Inicia um arquivo deste programa", es: "Inicia un archivo de este programa", de: "Startet eine Datei dieses Programms", fr: "Lance un fichier de ce programme", tw: "會啟動此程式的檔案", uk: "Запускає файл цієї програми"),
            Why::Entry => t!("Запись в списке программ", "Its entry in the list of programs", pt: "Entrada na lista de programas", es: "Su entrada en la lista de programas", de: "Eintrag in der Programmliste", fr: "Son entrée dans la liste des programmes", tw: "程式清單中的項目", uk: "Запис у списку програм"),
            Why::StoreData => t!("Данные приложения из Магазина", "Data of the Store app", pt: "Dados do app da Store", es: "Datos de la aplicación de la Store", de: "Daten der Store-App", fr: "Données de l’application du Store", tw: "市集應用程式的資料", uk: "Дані програми з Магазину"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub item: Item,
    /// Of a folder or file; None where a size says nothing.
    pub bytes: Option<u64>,
    pub why: Why,
    /// Certainly the program's: ticked from the start.
    pub sure: bool,
}

impl World {
    /// Reads this PC. The entries whose key is in `gone` are not counted as installed. Not on a window thread.
    pub fn read(gone: &[&str]) -> World {
        use windows_sys::Win32::UI::Shell::*;
        let get = |ids: &[&windows_sys::core::GUID]| ids.iter().filter_map(|id| known(id)).map(|p| low(&p.to_string_lossy())).collect::<Vec<_>>();
        let mut user = get(&[&FOLDERID_RoamingAppData, &FOLDERID_LocalAppData, &FOLDERID_LocalAppDataLow]);
        user.dedup();
        let mut others: Vec<Other> = programs::entries().into_iter().filter(|e| !gone.iter().any(|g| g.eq_ignore_ascii_case(&e.path()))).map(|e| subject::other(&e)).collect();
        others.extend(crate::store::list().into_iter().filter(|a| !a.part).map(|a| a.other()));
        others.push(ourselves());
        World {
            guard: guard::places(),
            machine: get(&[&FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86, &FOLDERID_ProgramData]),
            user,
            links: get(&[&FOLDERID_Programs, &FOLDERID_Desktop]),
            shared_links: get(&[&FOLDERID_CommonPrograms, &FOLDERID_PublicDesktop]),
            personal: get(&[&FOLDERID_Documents, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos, &FOLDERID_Desktop, &FOLDERID_Downloads, &FOLDERID_SkyDrive, &FOLDERID_SavedGames, &FOLDERID_Contacts, &FOLDERID_Favorites,
                &FOLDERID_PublicDocuments, &FOLDERID_PublicDesktop]),
            others,
        }
    }
}

/// WinRust's programs lie in Program Files under names of their own, and its list entry names only one of them.
fn ourselves() -> Other {
    const OURS: [&str; 19] = ["WinRust", "topbar", "smooth", "rust-explorer", "winrust-files", "rs-search", "rtaskmgr", "rust-settings", "rust-shortcuts", "rust-network", "rust-apps", "rust-startup", "rust-color", "photoview",
        "winrust-disk", "wintools", "debloat", "purge", "oxid-settings"];
    let pf = launch::program_files_dir();
    let mut folders: Vec<String> = OURS.iter().map(|d| low(&format!(r"{pf}\{d}"))).collect();
    folders.extend(std::env::current_exe().ok().and_then(|e| Some(low(&e.parent()?.to_string_lossy()))));
    Other { label: "WinRust".into(), folders, ..Other::default() }
}

/// The folder's path in lower case when it is a local folder a program can be measured or found by.
fn folder(s: &str) -> Option<String> {
    let key = sizes::folder(s)?.0;
    // "C:\PROGRA~1\Foo": compared by its long name
    if !key.contains('~') { Some(key) } else { Some(scan::real_dir(&key).map_or(key, |p| low(&p))) }
}

/// The program file a command starts (a service's, a Run value's), without its arguments.
pub fn started(cmd: &str) -> Option<String> {
    let cmd = cmd.trim();
    let cmd = cmd.strip_prefix(r"\??\").unwrap_or(cmd);
    let file = programs::resolve(&programs::expand(cmd))?.0.replace('/', "\\");
    (file.as_bytes().get(1..3) == Some(b":\\")).then_some(file)
}

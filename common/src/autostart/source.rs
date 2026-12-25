//! The places Windows starts programs from.
use crate::{startup::{RUN_KEY, RUN32_KEY, Scope}, t};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// Task Scheduler, at sign-in or boot.
    Task,
    /// An automatic service.
    Service,
    HkcuRun,
    HklmRun,
    HklmRun32,
    UserFolder,
    CommonFolder,
    HkcuRunOnce,
    HklmRunOnce,
    HklmRunOnce32,
    /// `Policies\Explorer\Run`: Group Policy, or something that hides behind it.
    HkcuPolicyRun,
    HklmPolicyRun,
    /// The startup task of a packaged (Store) app.
    Package,
    /// Winlogon's Shell and Userinit when they are not Windows' own.
    Winlogon,
    AppInit,
    /// Image File Execution Options: another program starts instead of the named one.
    Debugger,
}

use Source::*;

impl Source {
    pub const ALL: [Source; 16] = [Task, Service, HkcuRun, HklmRun, HklmRun32, UserFolder, CommonFolder, HkcuRunOnce, HklmRunOnce, HklmRunOnce32, HkcuPolicyRun, HklmPolicyRun, Package, Winlogon, AppInit, Debugger];
    /// What the task manager's Startup page shows, in its order.
    pub const BASIC: [Source; 7] = [Task, Service, HkcuRun, HklmRun, HklmRun32, UserFolder, CommonFolder];

    /// A name for files and arguments; it must never change.
    pub fn id(self) -> &'static str {
        match self {
            Task => "task",
            Service => "service",
            HkcuRun => "hkcu-run",
            HklmRun => "hklm-run",
            HklmRun32 => "hklm-run32",
            UserFolder => "user-folder",
            CommonFolder => "common-folder",
            HkcuRunOnce => "hkcu-once",
            HklmRunOnce => "hklm-once",
            HklmRunOnce32 => "hklm-once32",
            HkcuPolicyRun => "hkcu-policy",
            HklmPolicyRun => "hklm-policy",
            Package => "package",
            Winlogon => "winlogon",
            AppInit => "appinit",
            Debugger => "debugger",
        }
    }

    pub fn from_id(id: &str) -> Option<Source> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Task => t!("Планировщик заданий (при входе или загрузке)", "Task Scheduler (at sign-in or boot)", ja: "タスク スケジューラ (サインイン時または起動時)", pt: "Agendador de Tarefas (no logon ou na inicialização)", zh: "任务计划程序（登录或启动时）", es: "Programador de tareas (al iniciar sesión o arrancar)", de: "Aufgabenplanung (bei Anmeldung oder Start)", fr: "Planificateur de tâches (à l’ouverture de session ou au démarrage)", tr: "Görev Zamanlayıcı (oturum açılışında veya sistem açılışında)", tw: "工作排程器（登入或開機時）", uk: "Планувальник завдань (під час входу або завантаження)"),
            Service => t!("Служба с автозапуском (отключение = запуск вручную)", "Auto-start service (disabling = manual start)", ja: "自動開始サービス (無効にすると手動開始)", pt: "Serviço de início automático (desativar = início manual)", zh: "自动启动服务（禁用 = 手动启动）", es: "Servicio de inicio automático (deshabilitar = inicio manual)", de: "Dienst mit Autostart (Deaktivieren = manueller Start)", fr: "Service à démarrage automatique (la désactivation entraîne un démarrage manuel)", tr: "Otomatik hizmet (devre dışı bırakılınca elle başlar)", tw: "自動啟動服務（停用 = 手動啟動）", uk: "Служба з автозапуском (вимкнення = запуск вручну)"),
            HkcuRun => t!("Реестр, текущий пользователь", "Registry, current user", ja: "レジストリ (現在のユーザー)", pt: "Registro, usuário atual", zh: "注册表，当前用户", es: "Registro, usuario actual", de: "Registrierung, aktueller Benutzer", fr: "Registre, utilisateur actuel", tr: "Kayıt defteri, mevcut kullanıcı", tw: "登錄檔，目前使用者", uk: "Реєстр, поточний користувач"),
            HklmRun => t!("Реестр, все пользователи", "Registry, all users", ja: "レジストリ (全ユーザー)", pt: "Registro, todos os usuários", zh: "注册表，所有用户", es: "Registro, todos los usuarios", de: "Registrierung, alle Benutzer", fr: "Registre, tous les utilisateurs", tr: "Kayıt defteri, tüm kullanıcılar", tw: "登錄檔，所有使用者", uk: "Реєстр, усі користувачі"),
            HklmRun32 => t!("Реестр, все пользователи (32-бит)", "Registry, all users (32-bit)", ja: "レジストリ (全ユーザー、32 ビット)", pt: "Registro, todos os usuários (32 bits)", zh: "注册表，所有用户（32 位）", es: "Registro, todos los usuarios (32 bits)", de: "Registrierung, alle Benutzer (32 Bit)", fr: "Registre, tous les utilisateurs (32 bits)", tr: "Kayıt defteri, tüm kullanıcılar (32 bit)", tw: "登錄檔，所有使用者（32 位元）", uk: "Реєстр, усі користувачі (32-біт)"),
            UserFolder => t!("Папка автозагрузки (пользователь)", "Startup folder (user)", ja: "スタートアップ フォルダー (ユーザー)", pt: "Pasta Inicializar (usuário)", zh: "启动文件夹（当前用户）", es: "Carpeta Inicio (usuario)", de: "Autostart-Ordner (Benutzer)", fr: "Dossier de démarrage (utilisateur)", tr: "Başlangıç klasörü (kullanıcı)", tw: "啟動資料夾（目前使用者）", uk: "Тека автозавантаження (користувач)"),
            CommonFolder => t!("Папка автозагрузки (все)", "Startup folder (all users)", ja: "スタートアップ フォルダー (全ユーザー)", pt: "Pasta Inicializar (todos os usuários)", zh: "启动文件夹（所有用户）", es: "Carpeta Inicio (todos los usuarios)", de: "Autostart-Ordner (alle)", fr: "Dossier de démarrage (tous les utilisateurs)", tr: "Başlangıç klasörü (tüm kullanıcılar)", tw: "啟動資料夾（所有使用者）", uk: "Тека автозавантаження (усі)"),
            HkcuRunOnce => t!("Один раз, текущий пользователь", "Once, current user", pt: "Uma vez, usuário atual", es: "Una vez, usuario actual", de: "Einmalig, aktueller Benutzer", fr: "Une seule fois, utilisateur actuel", tw: "僅執行一次，目前使用者", uk: "Один раз, поточний користувач"),
            HklmRunOnce => t!("Один раз, все пользователи", "Once, all users", pt: "Uma vez, todos os usuários", es: "Una vez, todos los usuarios", de: "Einmalig, alle Benutzer", fr: "Une seule fois, tous les utilisateurs", tw: "僅執行一次，所有使用者", uk: "Один раз, усі користувачі"),
            HklmRunOnce32 => t!("Один раз, все пользователи (32-бит)", "Once, all users (32-bit)", pt: "Uma vez, todos os usuários (32 bits)", es: "Una vez, todos los usuarios (32 bits)", de: "Einmalig, alle Benutzer (32 Bit)", fr: "Une seule fois, tous les utilisateurs (32 bits)", tw: "僅執行一次，所有使用者（32 位元）", uk: "Один раз, усі користувачі (32-біт)"),
            HkcuPolicyRun => t!("Политика, текущий пользователь", "Policy, current user", pt: "Política, usuário atual", es: "Directiva, usuario actual", de: "Richtlinie, aktueller Benutzer", fr: "Stratégie, utilisateur actuel", tw: "原則，目前使用者", uk: "Політика, поточний користувач"),
            HklmPolicyRun => t!("Политика, все пользователи", "Policy, all users", pt: "Política, todos os usuários", es: "Directiva, todos los usuarios", de: "Richtlinie, alle Benutzer", fr: "Stratégie, tous les utilisateurs", tw: "原則，所有使用者", uk: "Політика, усі користувачі"),
            Package => t!("Приложение Microsoft Store", "Microsoft Store app", pt: "App da Microsoft Store", es: "Aplicación de Microsoft Store", de: "Microsoft Store-App", fr: "Application Microsoft Store", tw: "Microsoft Store 應用程式", uk: "Застосунок Microsoft Store"),
            Winlogon => t!("Необычное место: Winlogon", "Unusual place: Winlogon", pt: "Local incomum: Winlogon", es: "Lugar inusual: Winlogon", de: "Ungewöhnlicher Ort: Winlogon", fr: "Emplacement inhabituel : Winlogon", tw: "不尋常的位置：Winlogon", uk: "Незвичне місце: Winlogon"),
            AppInit => t!("Необычное место: AppInit_DLLs", "Unusual place: AppInit_DLLs", pt: "Local incomum: AppInit_DLLs", es: "Lugar inusual: AppInit_DLLs", de: "Ungewöhnlicher Ort: AppInit_DLLs", fr: "Emplacement inhabituel : AppInit_DLLs", tw: "不尋常的位置：AppInit_DLLs", uk: "Незвичне місце: AppInit_DLLs"),
            Debugger => t!("Необычное место: подмена программы (IFEO)", "Unusual place: program replaced (IFEO)", pt: "Local incomum: programa substituído (IFEO)", es: "Lugar inusual: programa sustituido (IFEO)", de: "Ungewöhnlicher Ort: Programm ersetzt (IFEO)", fr: "Emplacement inhabituel : programme remplacé (IFEO)", tw: "不尋常的位置：程式遭取代 (IFEO)", uk: "Незвичне місце: підміна програми (IFEO)"),
        }
    }

    /// The places with Task Manager's on/off flag.
    pub fn scope(self) -> Option<Scope> {
        Some(match self {
            HkcuRun => Scope::HkcuRun,
            HklmRun => Scope::HklmRun,
            HklmRun32 => Scope::HklmRun32,
            UserFolder => Scope::HkcuStartupFolder,
            CommonFolder => Scope::HklmStartupFolder,
            _ => return None,
        })
    }

    /// The key whose values are the entries.
    pub fn run_key(self) -> Option<String> {
        const POLICY: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run";
        Some(match self {
            HkcuRunOnce => format!(r"HKCU\{RUN_KEY}Once"),
            HklmRunOnce => format!(r"HKLM\{RUN_KEY}Once"),
            HklmRunOnce32 => format!(r"HKLM\{RUN32_KEY}Once"),
            HkcuPolicyRun => format!(r"HKCU\{POLICY}"),
            HklmPolicyRun => format!(r"HKLM\{POLICY}"),
            _ => return self.scope()?.run_path(),
        })
    }

    /// Changing an entry needs administrator rights (a user's own task may still do without).
    pub fn needs_admin(self) -> bool {
        !matches!(self, HkcuRun | UserFolder | HkcuRunOnce | HkcuPolicyRun | Package)
    }

    /// Shown only when something there differs from Windows' default, and never changed from here.
    pub fn unusual(self) -> bool {
        matches!(self, Winlogon | AppInit | Debugger)
    }

    pub fn policy(self) -> bool {
        matches!(self, HkcuPolicyRun | HklmPolicyRun)
    }

    pub fn once(self) -> bool {
        matches!(self, HkcuRunOnce | HklmRunOnce | HklmRunOnce32)
    }

    /// Windows has a reversible switch for it. A one-time entry has none.
    pub fn switchable(self) -> bool {
        matches!(self, Task | Service | Package) || self.scope().is_some()
    }

    /// An entry that can be put back from a copy: never a service or a packaged app.
    pub fn deletable(self) -> bool {
        self == Task || self.once() || self.scope().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_round_trip() {
        for s in Source::ALL {
            assert_eq!(Source::from_id(s.id()), Some(s));
            assert!(s.id().bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            assert!(!s.label().is_empty());
        }
        assert_eq!(Source::from_id("hkcu-Run"), None);
        assert_eq!(Source::ALL.len(), Source::ALL.iter().map(|s| s.id()).collect::<std::collections::HashSet<_>>().len());
    }

    #[test]
    fn what_may_be_changed_where() {
        for s in Source::ALL {
            assert!(!s.unusual() || !s.switchable() && !s.deletable(), "{s:?}");
            assert!(!s.policy() || !s.switchable() && !s.deletable(), "{s:?}");
            assert!(!s.once() || !s.switchable() && s.deletable(), "{s:?}");
        }
        assert!(!Service.deletable() && !Package.deletable());
        assert_eq!(HklmRunOnce32.run_key().as_deref(), Some(r"HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce"));
        assert_eq!((UserFolder.run_key(), Task.run_key()), (None, None));
    }
}

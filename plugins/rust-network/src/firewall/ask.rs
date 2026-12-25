//! Asks Windows (UAC) to run this exe once more as administrator for one firewall action, and says how it went.
use super::rules::{self, Action};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, HWND},
    System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    UI::{
        Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_HIDE,
    },
};
use winrust_common::t;
use winrust_gui::gui::w;

pub enum Outcome {
    Done,
    /// "No" in the UAC prompt: the user knows, nothing to report.
    Cancelled,
    Failed(String),
}

/// Waits for the prompt and for the elevated copy: never call it on the window's own thread.
pub fn run(owner: HWND, action: &Action) -> Outcome {
    super::init_thread(); // ShellExecuteEx wants COM
    let exe = match std::env::current_exe() {
        Ok(e) => w(&e.to_string_lossy()),
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    let (verb, args) = (w("runas"), w(&action.command_line()));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    sei.hwnd = owner;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = exe.as_ptr();
    sei.lpParameters = args.as_ptr();
    sei.nShow = SW_HIDE;
    if unsafe { ShellExecuteExW(&mut sei) } == 0 {
        return match unsafe { GetLastError() } {
            ERROR_CANCELLED => Outcome::Cancelled,
            e => Outcome::Failed(system_text(e as i32)),
        };
    }
    if sei.hProcess.is_null() {
        return Outcome::Failed(reason(rules::NOT_DONE));
    }
    let mut code = 1;
    let read = unsafe {
        WaitForSingleObject(sei.hProcess, INFINITE);
        let read = GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        read
    };
    match code as i32 {
        rules::OK if read != 0 => Outcome::Done,
        code => Outcome::Failed(reason(code)),
    }
}

fn system_text(code: i32) -> String {
    std::io::Error::from_raw_os_error(code).to_string()
}

/// RPC says "no more endpoints" when the firewall service is not running.
const NO_ENDPOINT: i32 = 0x8007_06D9_u32 as i32;

/// What an exit code of the elevated copy means, for the user.
pub fn reason(code: i32) -> String {
    match code {
        rules::BAD_ARGUMENT => t!("Этого файла программы нет, или его путь не подходит для правила брандмауэра.", "This program file does not exist, or its path cannot be used in a firewall rule.", pt: "Este arquivo de programa não existe ou o caminho não serve para uma regra do firewall.", es: "Este archivo de programa no existe o su ruta no sirve para una regla del firewall.", de: "Diese Programmdatei gibt es nicht, oder ihr Pfad eignet sich nicht für eine Firewallregel.", fr: "Ce fichier de programme n’existe pas, ou son chemin ne convient pas à une règle de pare-feu.", tw: "此程式檔案不存在，或其路徑無法用於防火牆規則。", uk: "Цього файлу програми немає, або його шлях не підходить для правила брандмауера.").into(),
        rules::NOT_ADMIN => t!("Нужны права администратора.", "Administrator rights are needed.", pt: "São necessários direitos de administrador.", es: "Se necesitan derechos de administrador.", de: "Administratorrechte sind erforderlich.", fr: "Les droits d’administrateur sont nécessaires.", tw: "需要系統管理員權限。", uk: "Потрібні права адміністратора.").into(),
        rules::PART_OF_WINDOWS => t!("Это часть Windows.", "This is a part of Windows.", pt: "Isto é uma parte do Windows.", es: "Esto es una parte de Windows.", de: "Das ist ein Teil von Windows.", fr: "Ceci fait partie de Windows.", tw: "這是 Windows 的一部分。", uk: "Це частина Windows.").into(),
        rules::NOT_DONE => t!("Брандмауэр Windows не принял изменение.", "Windows Firewall did not take the change.", pt: "O Firewall do Windows não aceitou a alteração.", es: "El Firewall de Windows no aceptó el cambio.", de: "Die Windows-Firewall hat die Änderung nicht übernommen.", fr: "Le Pare-feu Windows n’a pas accepté la modification.", tw: "Windows 防火牆未接受此變更。", uk: "Брандмауер Windows не прийняв зміну.").into(),
        NO_ENDPOINT => t!("Служба брандмауэра Windows не запущена.", "The Windows Firewall service is not running.", pt: "O serviço do Firewall do Windows não está em execução.", es: "El servicio Firewall de Windows no se está ejecutando.", de: "Der Dienst der Windows-Firewall läuft nicht.", fr: "Le service Pare-feu Windows n’est pas démarré.", tw: "Windows 防火牆服務未執行。", uk: "Служба брандмауера Windows не запущена.").into(),
        code => system_text(code),
    }
}

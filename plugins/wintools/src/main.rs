#![windows_subsystem = "windows"]
// wintools <notepad|calc|regedit|events|devices|disks|player|notify|paint|awake|env|health|windows> [args]
// Small replacements of the Windows accessories, one exe. Nothing of Windows is replaced or hooked.
mod awake;
mod calc;
mod devices;
mod disks;
mod env;
mod events;
mod guard;
mod health;
mod notepad;
mod notify;
mod paint;
mod player;
mod redirect;
mod regedit;
mod regperm;
mod regsearch;
#[cfg(all(test, windows))]
mod testing;
mod winmgr;
use winrust_gui::{anim, draw, gui, look_order, richedit, theme};

/// (tool, Russian name, English name); the position + 1 is the icon resource id (app.rc).
const TOOLS: [(&str, &str, &str); 13] = [
    ("notepad", "Блокнот WinRust", "WinRust Notepad"),
    ("calc", "Калькулятор WinRust", "WinRust Calculator"),
    ("regedit", "Редактор реестра WinRust", "WinRust Registry Editor"),
    ("events", "Просмотр событий WinRust", "WinRust Event Viewer"),
    ("devices", "Диспетчер устройств WinRust", "WinRust Device Manager"),
    ("disks", "Управление дисками WinRust", "WinRust Disk Management"),
    ("player", "Плеер WinRust", "WinRust Player"),
    ("notify", "Уведомления WinRust", "WinRust Notifications"),
    ("paint", "Рисование WinRust", "WinRust Paint"),
    ("awake", "Не засыпать WinRust", "WinRust Keep Awake"),
    ("env", "Переменные и hosts WinRust", "WinRust Environment and Hosts"),
    ("health", "Здоровье дисков WinRust", "WinRust Drive Health"),
    ("windows", "Управление окнами WinRust", "WinRust Window Tools"),
];

fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    let guarded = args.next_if(|a| a == guard::INNER).is_some();
    let tool = args.next().and_then(|a| a.into_string().ok()).unwrap_or_default();
    let rest: Vec<std::ffi::OsString> = args.collect();
    if tool == redirect::WINDOWS {
        return guard::windows_own(&rest);
    }
    let mut file = rest.first().map(std::path::PathBuf::from);
    // started by Windows in place of one of its own programs (IFEO): the first argument is that program
    let stands_in = tool.to_lowercase().ends_with(".exe");
    let tool = if stands_in {
        let args: Vec<String> = rest.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        match redirect::route(&tool, &args) {
            redirect::To::Tool(t, f) => {
                file = f.map(Into::into);
                t.to_string()
            }
            redirect::To::Windows => redirect::pass_through(&tool, &redirect::own_tail()),
            redirect::To::Exit => return,
        }
    } else {
        tool
    };
    if guarded {
        winrust_common::crash::log_panics("wintools");
        #[cfg(debug_assertions)] // to try the way back by hand
        if std::env::var_os("WINRUST_TEST_FAULT").is_some() {
            unsafe { std::ptr::null_mut::<u32>().write_volatile(1) };
        }
    } else {
        guard::stand_by(&tool, stands_in); // comes back only for a tool that Windows has no other for
    }
    if let Some(i) = TOOLS.iter().position(|t| t.0 == tool) {
        let _ = gui::PROGRAMS.set(&TOOLS);
        gui::ICON.store(i + 1, std::sync::atomic::Ordering::Relaxed);
        // separate taskbar buttons, each with its own icon
        unsafe { windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(gui::w(&format!("WinRust.{tool}")).as_ptr()) };
    }
    match tool.as_str() {
        "notepad" => notepad::run(file),
        "calc" => calc::run(),
        "regedit" => regedit::run(),
        "events" => events::run(),
        "devices" => devices::run(),
        "disks" => disks::run(),
        "player" => player::run(file),
        "paint" => paint::run(file),
        "health" if rest.first().is_some_and(|a| a == "--check") => health::check(),
        "health" => health::run(),
        "windows" => winmgr::run(&rest.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()),
        "env" => env::run(&rest.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()),
        "awake" => awake::run(&rest.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()),
        "notify" => notify::run(&rest.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()),
        _ => gui::info(std::ptr::null_mut(), winrust_common::t!("wintools notepad | calc | regedit | events | devices | disks | player | notify <title> <text> | paint [file] | awake [minutes|off] | env | health | windows", "wintools notepad | calc | regedit | events | devices | disks | player | notify <title> <text> | paint [file] | awake [minutes|off] | env | health | windows", tw: "用法：wintools notepad | calc | regedit | events | devices | disks | player | notify <標題> <內容> | paint [檔案] | awake [分鐘|off] | env | health | windows", uk: "wintools notepad | calc | regedit | events | devices | disks | player | notify <заголовок> <текст> | paint [файл] | awake [хвилини|off] | env | health | windows", es: "wintools notepad | calc | regedit | events | devices | disks | player | notify <título> <texto> | paint [archivo] | awake [minutos|off] | env | health | windows")),
    }
}

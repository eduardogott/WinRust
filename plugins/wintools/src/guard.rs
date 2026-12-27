//! Looks after a tool that stands in for a program of Windows. The process Windows or the shortcut starts only waits: the tool
//! runs in a second one, and when that dies of a fault (or cannot start at all) Windows' own program opens the same thing.
//! From outside nothing of a crash can be missed, a full stack or a missing DLL included.
use crate::{gui::*, redirect};
use std::ptr::null;
use windows_sys::Win32::System::Threading::*;
use winrust_common::{fallback, tf};

/// First word of the second process's command line.
pub const INNER: &str = "--inner";

/// Windows' own program for a tool: a path under %SystemRoot%, or under %ProgramFiles% with `true`, and its argument.
fn original(tool: &str) -> Option<(&'static str, bool, &'static str)> {
    Some(match tool {
        "notepad" => (r"System32\notepad.exe", false, ""),
        "calc" => (r"System32\calc.exe", false, ""),
        "regedit" => ("regedit.exe", false, ""),
        "events" => (r"System32\mmc.exe", false, "eventvwr.msc"),
        "devices" => (r"System32\mmc.exe", false, "devmgmt.msc"),
        "disks" => (r"System32\mmc.exe", false, "diskmgmt.msc"),
        "player" => (r"Windows Media Player\wmplayer.exe", true, ""),
        _ => return None,
    })
}

/// The program and its whole command line for `tool`, started from its shortcut with the text `rest` behind the tool's name.
fn original_line(tool: &str, rest: &str, root: &str, programs: &str) -> Option<(String, String)> {
    let (path, in_programs, arg) = original(tool)?;
    let exe = format!(r"{}\{path}", if in_programs { programs } else { root });
    let line = [arg, rest].iter().filter(|s| !s.is_empty()).fold(format!("\"{exe}\""), |l, s| format!("{l} {s}"));
    Some((exe, line))
}

fn start(tail: &str) -> Option<HANDLE> {
    let me = std::env::current_exe().ok()?;
    let mut line = w(&format!("\"{}\" {INNER} {tail}", me.display()));
    unsafe {
        // how the window should open (`start /max`, a shortcut's "Run: minimized") is said to us, not to the tool
        let mut si: STARTUPINFOW = std::mem::zeroed();
        GetStartupInfoW(&mut si);
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        (si.cbReserved2, si.lpReserved2) = (0, std::ptr::null_mut());
        if CreateProcessW(w(&me.to_string_lossy()).as_ptr(), line.as_mut_ptr(), null(), null(), 0, CREATE_SUSPENDED, null(), null(), &si, &mut pi) == 0 {
            return None;
        }
        AllowSetForegroundWindow(pi.dwProcessId); // the right to come to the front was given to us
        ResumeThread(pi.hThread);
        CloseHandle(pi.hThread);
        Some(pi.hProcess)
    }
}

/// Waits with a message queue: who started us may wait until we take input, and show the busy pointer until then.
fn wait(process: HANDLE) -> u32 {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE);
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); // nothing here is needed until the end
        while MsgWaitForMultipleObjects(1, &process, 0, INFINITE, QS_ALLINPUT) == WAIT_OBJECT_0 + 1 {
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
            }
        }
        let mut code = 0;
        GetExitCodeProcess(process, &mut code);
        CloseHandle(process);
        code
    }
}

/// `stands_in`: Windows started us in place of its program, whose name and arguments are our command line.
/// Returns only for a tool without a program of Windows behind it.
pub fn stand_by(tool: &str, stands_in: bool) {
    let tail = redirect::own_tail();
    let rest = redirect::tail(&tail);
    let var = |k: &str, or: &str| std::env::var(k).unwrap_or_else(|_| or.into());
    let Some((mut exe, mut line)) = original_line(tool, rest, &var("SystemRoot", r"C:\Windows"), &var("ProgramFiles", r"C:\Program Files")) else { return };
    if stands_in {
        // typed as a bare name ("notepad x.txt") there is no path in it: ours is the full one
        exe = std::env::args().nth(1).filter(|p| std::path::Path::new(p).is_absolute()).unwrap_or(exe);
        line = tail.clone();
        // from its own shortcut the tool can always be tried again
        if fallback::paused(tool) {
            redirect::pass_through(&exe, &line);
        }
    }
    let code = match start(&tail) {
        Some(p) => wait(p),
        None => 0xC000_0142, // as if it had failed while loading
    };
    // Windows is closing: a program that is started now or loses its session fails with the same codes
    if !fallback::is_crash(code) || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 {
        std::process::exit(code as i32);
    }
    let paused = fallback::crashed(tool);
    tell(tool, paused);
    redirect::pass_through(&exe, &line)
}

/// `wintools --windows <program> [arguments]`: our own elevated start, see `pass_through`.
pub fn windows_own(rest: &[std::ffi::OsString]) {
    if let Some(program) = rest.first() {
        redirect::pass_through(&program.to_string_lossy(), redirect::tail(&redirect::own_tail()));
    }
}

/// A card in the corner, from a process of its own.
fn tell(tool: &str, paused: bool) {
    let name = crate::TOOLS.iter().find(|t| t.0 == tool).map_or("WinRust", |t| winrust_common::tables::extra(t.2, winrust_common::t!(t.1, t.2)));
    let title = tf!("Сбой: {name}", "{name} crashed", ja: "{name} が異常終了しました", pt: "{name} travou", zh: "{name} 已崩溃", es: "{name} falló", de: "{name} ist abgestürzt", fr: "{name} a planté", tr: "{name} çöktü", tw: "{name} 已當機", uk: "Збій: {name}", ko: "{name}이(가) 중단되었습니다");
    let text = if paused {
        winrust_common::t!("Это уже третий сбой за день, поэтому до завтра открывается программа Windows. Наша по-прежнему есть в «Пуске».", "That was the third crash in a day, so the Windows program opens until tomorrow. Ours is still in Start.", ja: "1 日に 3 回目のため、明日までは Windows のプログラムを開きます。WinRust 版はスタートから開けます。", pt: "Foi a terceira falha em um dia, então o programa do Windows será aberto até amanhã. O nosso continua no Iniciar.", zh: "这是一天内的第三次崩溃，因此明天之前将打开 Windows 自带的程序。我们的程序仍可从“开始”菜单打开。", es: "Es el tercer fallo en un día, así que hasta mañana se abrirá el programa de Windows. El nuestro sigue en Inicio.", de: "Das war der dritte Absturz an einem Tag, daher öffnet sich bis morgen das Programm von Windows. Unseres steht weiter im Startmenü.", fr: "C’est le troisième plantage en un jour : le programme de Windows s’ouvrira jusqu’à demain. Le nôtre reste dans Démarrer.", tr: "Bu, bir gün içindeki üçüncü çökme; yarına kadar Windows’un programı açılacak. Bizimki Başlat menüsünde duruyor.", tw: "這是一天內第三次當機，因此明天之前會開啟 Windows 內建的程式。我們的程式仍可從「開始」功能表開啟。", uk: "Це вже третій збій за день, тому до завтра відкривається програма Windows. Наша й далі є в «Пуску».", ko: "하루에 세 번째 중단이므로 내일까지 Windows 프로그램이 열립니다. WinRust 프로그램은 시작 메뉴에 그대로 있습니다.")
    } else {
        winrust_common::t!("Вместо неё открыта программа Windows.", "The Windows program was opened instead.", ja: "代わりに Windows のプログラムを開きました。", pt: "O programa do Windows foi aberto no lugar.", zh: "已改为打开 Windows 自带的程序。", es: "Se abrió en su lugar el programa de Windows.", de: "Stattdessen wurde das Programm von Windows geöffnet.", fr: "Le programme de Windows a été ouvert à la place.", tr: "Yerine Windows’un programı açıldı.", tw: "已改為開啟 Windows 內建的程式。", uk: "Замість неї відкрито програму Windows.", ko: "대신 Windows 프로그램을 열었습니다.")
    };
    if let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me).args(["notify", &title, text]).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_start_becomes_the_windows_program_with_the_same_file() {
        let line = |tool: &str, rest: &str| original_line(tool, rest, r"C:\Windows", r"C:\Program Files").map(|l| l.1);
        assert_eq!(line("notepad", r#""C:\a b\x.txt""#).as_deref(), Some(r#""C:\Windows\System32\notepad.exe" "C:\a b\x.txt""#));
        assert_eq!(line("calc", "").as_deref(), Some(r#""C:\Windows\System32\calc.exe""#));
        assert_eq!(line("disks", "").as_deref(), Some(r#""C:\Windows\System32\mmc.exe" diskmgmt.msc"#));
        assert_eq!(line("player", "a.mp3").as_deref(), Some(r#""C:\Program Files\Windows Media Player\wmplayer.exe" a.mp3"#));
        assert_eq!(line("paint", ""), None);
    }

    #[test]
    fn everything_windows_is_replaced_for_has_a_way_back() {
        for p in winrust_common::assoc::WT_REPLACES {
            let args: Vec<String> = if p == "mmc.exe" { vec!["devmgmt.msc".into()] } else { vec![] };
            let redirect::To::Tool(t, _) = redirect::route(p, &args) else { panic!("{p}") };
            assert!(original(t).unwrap().0.to_lowercase().ends_with(&p.to_lowercase()), "{p}");
        }
    }
}

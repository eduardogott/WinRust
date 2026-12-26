use super::*;
use winrust_common::guard::{Places, Refusal};

const PF: &str = r"c:\program files";
const LOCAL: &str = r"c:\users\me\appdata\local";

fn world() -> World {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    World {
        guard: Places { windows: v(&[r"C:\Windows"]), programs: v(&[r"C:\Program Files", r"C:\Program Files (x86)", r"C:\ProgramData"]), profile: v(&[r"C:\Users\Me", r"C:\Users\Me\AppData\Local"]) },
        machine: v(&[PF, r"c:\program files (x86)", r"c:\programdata"]),
        user: v(&[r"c:\users\me\appdata\roaming", LOCAL, r"c:\users\me\appdata\locallow"]),
        links: v(&[r"c:\users\me\appdata\roaming\microsoft\windows\start menu\programs", r"c:\users\me\desktop"]),
        shared_links: v(&[r"c:\programdata\microsoft\windows\start menu\programs", r"c:\users\public\desktop"]),
        personal: v(&[r"c:\users\me\documents", r"c:\users\me\desktop", r"c:\users\me\downloads"]),
        others: vec![
            Other { label: "Foo Editor".into(), entry: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\FooEditor".into(), names: Names::new("Foo Editor 2", "Foo Ltd"), folders: v(&[r"c:\program files\foo\editor"]) },
            Other { label: "Zed Insiders".into(), names: Names::new("Zed Code Insiders", "Zed Industries"), folders: v(&[r"d:\games\zed"]), ..Other::default() },
        ],
    }
}

#[test]
fn a_leftover_folder_goes() {
    let w = world();
    for ok in [r"C:\Program Files\Bar App", r"C:\ProgramData\Bar\Data", r"C:\Users\Me\AppData\Roaming\Bar App", r"C:\Users\Me\AppData\Local\Programs\Bar App", r"D:\Games\Bar",
        r"C:\Program Files\Foo\Player", r"C:\Program Files\Common Files\Bar App", r"C:\Users\Me\AppData\Local\Packages\Bar.App_8wekyb3d8bbwe", r"C:\Program Files\Microsoft Office Bar"] {
        assert_eq!(w.folder(ok, false), Ok(true), "{ok}");
    }
    assert_eq!(w.folder(r"C:\Program Files\Zed Code", false), Ok(false), "Zed Code Insiders may use it");
}

#[test]
fn what_others_and_windows_use_stays() {
    let w = world();
    let used = |s: &str| Err(No::Used(s.into()));
    for (path, no) in [
        (r"C:\Program Files\Foo", used("Foo Editor")), (r"C:\Program Files\Foo\Editor\bin", used("Foo Editor")), (r"C:\Users\Me\AppData\Roaming\Foo Editor", used("Foo Editor")),
        (r"C:\Users\Me\AppData\Roaming\Foo\Editor", used("Foo Editor")), (r"C:\ProgramData\Foo Editor\x", used("Foo Editor")), (r"D:\Games", used("Zed Insiders")), (r"D:\Games\Zed\Mods", used("Zed Insiders")),
        (r"C:\Program Files", Err(No::Guard(Refusal::Programs))), (r"C:\Windows\Bar", Err(No::Guard(Refusal::Windows))), (r"C:\", Err(No::Guard(Refusal::Drive))), (r"C:\Users\Me", Err(No::Guard(Refusal::Profile))),
        (r"C:\ProgramData\Microsoft\Windows\Bar", Err(No::Guard(Refusal::System))), (r"C:\Program Files\Bar\..\Foo", Err(No::Guard(Refusal::Name))), (r"C:\Program Files\Bar:x", Err(No::Guard(Refusal::Name))),
        (r"\\server\c$\Bar", Err(No::Guard(Refusal::Name))), (r"\\?\C:\Program Files\Bar", Err(No::Guard(Refusal::Name))), (r"C:/Program Files/Bar", Err(No::Guard(Refusal::Name))), ("", Err(No::Guard(Refusal::Name))),
        (r"C:\Program Files\Common Files\Microsoft Shared", Ok(true)), // nobody's name matches it: see the scan
        (r"C:\Program Files\WinRust", Err(No::Shared)), (r"C:\Program Files\WinRust\x", Err(No::Shared)), (r"C:\Program Files\Windows Defender\x", Err(No::Shared)), (r"C:\ProgramData\Package Cache\{A}", Err(No::Shared)),
        (r"C:\Users\Me\AppData\Local\Microsoft\Edge", Err(No::Shared)), (r"C:\Users\Me\AppData\Local\Temp", Err(No::Shared)), (r"C:\Users\Me\AppData\Local\Programs", Err(No::Shared)),
        (r"C:\Users\Me\AppData\Local\Packages", Err(No::Shared)), (r"C:\Users\Me\AppData\Local\Packages\x", Err(No::Shared)), (r"C:\Users\Me\AppData\Local\Packages\a_b\LocalState", Err(No::Shared)),
        (r"C:\Users\Me\Documents", Err(No::Personal)), (r"C:\Users\Me\Documents\Bar", Err(No::Personal)), (r"C:\Users\Me\Downloads\Bar", Err(No::Personal)),
        (r"C:\Users\Me\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Bar", Err(No::Shared)),
    ] {
        assert_eq!(w.folder(path, false), no, "{path}");
    }
}

#[test]
fn the_administrator_copy_works_only_in_the_machines_folders() {
    let w = world();
    assert_eq!(w.folder(r"C:\Program Files\Bar App", true), Ok(true));
    for out in [r"C:\Users\Me\AppData\Roaming\Bar App", r"D:\Games\Bar", r"C:\Bar"] {
        assert_eq!(w.folder(out, true), Err(No::Outside), "{out}");
    }
    assert_eq!(w.key(r"HKCU\Software\Bar App", true), Err(No::Outside));
    assert_eq!(w.value(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "x", true), Err(No::Outside));
    assert_eq!(w.link(r"C:\Users\Me\Desktop\Bar.lnk", false, true), Err(No::Outside));
    assert_eq!(w.link(r"C:\Users\Public\Desktop\Bar.lnk", false, true), Ok(()));
}

#[test]
fn only_a_programs_own_keys_go() {
    let w = world();
    for ok in [r"HKCU\Software\Bar App", r"HKLM\SOFTWARE\WOW6432Node\Bar App", r"HKCU\Software\Google\Bar", r"HKLM\SOFTWARE\Foo\Player", r"HKLM\SYSTEM\CurrentControlSet\Services\BarSvc",
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Bar", r"HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths\bar.exe"] {
        assert_eq!(w.key(ok, false), Ok(true), "{ok}");
    }
    let used = Err(No::Used("Foo Editor".into()));
    for (k, no) in [
        (r"HKLM\SOFTWARE\Foo", Err(No::Shared)), (r"HKLM\SOFTWARE\Foo Editor", used.clone()), (r"HKCU\Software\Foo\Editor", used.clone()), (r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\fooeditor", used),
        (r"HKLM\SOFTWARE", Err(No::Shared)), (r"HKLM\SOFTWARE\Microsoft", Err(No::Shared)), (r"HKLM\SOFTWARE\Microsoft\Windows", Err(No::Shared)), (r"HKLM\SOFTWARE\Classes\Bar", Err(No::Shared)),
        (r"HKLM\SOFTWARE\WOW6432Node", Err(No::Shared)), (r"HKLM\SOFTWARE\Google", Err(No::Shared)), (r"HKLM\SOFTWARE\Git", Err(No::Shared)), (r"HKLM\SOFTWARE\a\b\c", Err(No::Shared)), (r"HKLM\SOFTWARE\Policies\Bar", Err(No::Shared)),
        (r"HKLM\SYSTEM\CurrentControlSet\Services\Bar\Parameters", Err(No::Shared)), (r"HKLM\SYSTEM\Setup\Bar", Err(No::Shared)), (r"HKLM\SAM\Bar", Err(No::Shared)), (r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", Err(No::Shared)),
        (r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\bar", Err(No::Shared)), (r"HKLM\SOFTWARE\Bar App\", Err(No::Shared)), ("", Err(No::Shared)),
    ] {
        assert_eq!(w.key(k, false), no, "{k}");
    }
    let run = r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    assert_eq!(w.value(run, "Bar", true), Ok(()));
    for (k, n) in [(run, ""), (r"HKLM\SOFTWARE\Bar App", "x"), (r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion", "x"), (r"HKLM\SYSTEM\CurrentControlSet\Services\Microsoft\Windows\CurrentVersion\Run", "x")] {
        assert_eq!(w.value(k, n, true), Err(No::Shared), "{k}");
    }
}

#[test]
fn shortcuts_go_only_from_the_menu_and_the_desktop() {
    let w = world();
    let menu = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs";
    assert_eq!(w.link(&format!(r"{menu}\Bar App\Bar.lnk"), false, true), Ok(()));
    assert_eq!(w.link(&format!(r"{menu}\Bar App"), true, false), Ok(()));
    assert_eq!(w.link(&format!(r"{menu}\Foo Editor"), true, false), Err(No::Used("Foo Editor".into())));
    for (p, folder) in [(menu.to_string(), true), (format!(r"{menu}\Accessories"), true), (format!(r"{menu}\Windows PowerShell"), true), (format!(r"{menu}\a\Bar App"), true), (format!(r"{menu}\Bar.exe"), false),
        (r"C:\Users\Me\Desktop\Bar App".into(), false), (r"C:\Users\Me\Desktop\Bar App".into(), true)] {
        assert_eq!(w.link(&p, folder, false), Err(No::Shared), "{p}");
    }
    assert_eq!(w.link(r"C:\Users\Me\x.lnk", false, false), Err(No::Outside));
    assert!(w.link(&format!(r"{menu}\..\x.lnk"), false, true).is_err());
}

#[test]
fn what_points_at_another_program_stays() {
    let w = world();
    assert_eq!(w.points(r"C:\Program Files\Bar\bar.exe"), Ok(()));
    assert_eq!(w.points(r"C:\Program Files\Foo\Editor\e.exe"), Err(No::Used("Foo Editor".into())));
    for t in [r"C:\Windows\System32\svchost.exe", "bar.exe", "", r"\\s\x\bar.exe", r"C:\Program Files\Bar\..\Foo\x.exe", "é"] {
        assert_eq!(w.points(t), Err(No::Shared), "{t}");
    }
}

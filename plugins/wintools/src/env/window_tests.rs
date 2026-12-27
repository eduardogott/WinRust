//! The real window over a key and a file of its own: editing, saving, restoring, and pictures.
use super::*;
use super::hosts::Entry;
use crate::testing::{alone, pump, shot};

#[test]
fn edit_save_restore_and_pictures() {
    let _one = alone();
    let s = super::apply::tests::sources("window");
    let original = b"# hosts\r\n127.0.0.1 localhost\r\n#10.0.0.9 old.box # gone\r\n# >>> WinRust DNS block >>>\r\n0.0.0.0 ads.example\r\n# <<< WinRust DNS block <<<\r\n";
    std::fs::write(&s.hosts, original).unwrap();
    store::write_vars(&s.user, &vars::diff(&[], &[Var::new("Path", r"C:\Windows;C:\nowhere;c:\windows\;%TEMP%", true), Var::new("EDITOR", "notepad", false)])).unwrap();
    store::write_vars(&s.system, &vars::diff(&[], &[Var::new("OS", "Windows_NT", false)])).unwrap();
    let root = s.hosts.with_file_name("backups");
    let _ = std::fs::remove_dir_all(&root);
    let h = make(App::new(s.clone(), Some(root.clone())));
    unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    pump(|| true);
    assert_eq!(with(|a| a.rows.len()), Some(3));
    shot(h, "env-vars.bmp");

    put_var(h, false, Some("editor"), Some(Var::new("EDITOR", "code", false)));
    put_var(h, true, None, Some(Var::new("NEW", "1", false)));
    send(h, WM_COMMAND, TAB_HOSTS, 0);
    assert_eq!(with(|a| a.lines.len()), Some(3));
    select(item(h, LIST_HOSTS), 1);
    send(h, WM_COMMAND, TOGGLE, 0);
    assert!(with(|a| a.hosts_dirty).unwrap() && text(h).starts_with('*'), "{}", text(h));
    pump(|| true);
    shot(h, "env-hosts.bmp");
    send(h, WM_COMMAND, SAVE, 0);
    assert_eq!(with(|a| a.dirty()), Some(false));
    assert_eq!(store::read_vars(&s.user)[0].text().unwrap(), "code");
    assert_eq!(store::read_vars(&s.system)[0].name, "NEW");
    assert!(std::fs::read(&s.hosts).unwrap().windows(11).any(|w| w == b"\r\n10.0.0.9 "));

    let saved = backup::list(&root);
    assert_eq!(saved.len(), 1);
    save::put_back(h, &root, &saved[0], false);
    assert_eq!(with(|a| a.changes()), Some(3));
    send(h, WM_COMMAND, SAVE, 0);
    assert_eq!(std::fs::read(&s.hosts).unwrap(), original);
    assert_eq!(store::read_vars(&s.user)[0].text().unwrap(), "notepad");
    assert_eq!(store::read_vars(&s.system).len(), 1);

    for key in [&s.user, &s.system] {
        store::write_vars(key, &vars::diff(&store::read_vars(key), &[])).unwrap();
    }
    unsafe { DestroyWindow(h) };
    pump(|| true);
}

#[test]
fn a_huge_hosts_file_fills_the_list() {
    let _one = alone();
    let s = super::apply::tests::sources("huge");
    std::fs::write(&s.hosts, "0.0.0.0 ads.example.com\r\n".repeat(120_000)).unwrap();
    let start = std::time::Instant::now();
    let h = make(App::new(s, None));
    send(h, WM_COMMAND, TAB_HOSTS, 0);
    assert_eq!(send(item(h, LIST_HOSTS), LVM_GETITEMCOUNT, 0, 0), 120_000);
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    unsafe { DestroyWindow(h) };
    pump(|| true);
}

#[test]
fn the_boxes_look_right() {
    let _one = alone();
    // each box is closed by the timer after its picture is taken
    unsafe extern "system" fn close(h: HWND, _: u32, id: usize, _: u32) {
        unsafe {
            KillTimer(h, id);
            let d = FindWindowW(w("wintools-env-dialog").as_ptr(), std::ptr::null());
            shot(d, if id == 1 { "env-path.bmp" } else { "env-host.bmp" });
            send(d, WM_CLOSE, 0, 0);
            PostMessageW(d, WM_NULL, 0, 0);
        }
    }
    let h = make(App::new(super::apply::tests::sources("boxes"), None));
    unsafe {
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(h, 1, 300, Some(close));
    }
    assert_eq!(paths::edit(h, "Path", r"C:\Windows;C:\nowhere;c:\windows\;"), None);
    unsafe { SetTimer(h, 2, 300, Some(close)) };
    let e = Entry { on: true, address: "127.0.0.1".into(), names: vec!["a.local".into()], comment: "test".into() };
    assert!(!editors::host(h, "hosts", &e, |_| Ok(())));
    unsafe { DestroyWindow(h) };
    pump(|| true);
}

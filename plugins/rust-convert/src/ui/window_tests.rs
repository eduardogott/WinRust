//! The whole window without FFmpeg: needs a display.
use super::*;

#[test]
fn options_go_to_the_chosen_files() {
    let h = make();
    let dir = std::env::temp_dir().join(format!("convert-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for n in ["b.mp4", "a.mp4", "c.txt"] {
        std::fs::write(dir.join(n), "x").unwrap();
    }
    files::add(vec![dir.clone()]);
    files::add(vec![dir.join("a.mp4")]);
    let names = || STATE.with_borrow(|s| s.items.iter().map(|i| i.path.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>());
    assert_eq!(names(), ["a.mp4", "b.mp4"], "folders are searched, nothing comes twice");
    let film = Info { length: 60.0, format: "mov,mp4".into(), video: Some(convert_core::probe::Pictures { codec: "h264".into(), w: 1920, h: 1080, fps: 25.0, ..Default::default() }), ..Info::default() };
    let ids: Vec<u32> = STATE.with_borrow(|s| s.items.iter().map(|i| i.id).collect());
    ids.iter().for_each(|id| files::probed(*id, Some(film.clone())));

    // every page can be opened, and every control is inside the window
    for (i, (page, key)) in PAGES.iter().enumerate() {
        send(h, WM_COMMAND, PAGE + i, 0);
        let f = form::fields();
        assert!(f.iter().all(|f| f.1.page == *page && !item(CONTROL + f.0).is_null()), "{key}");
    }
    send(h, WM_COMMAND, PAGE, 0);
    // for all: a preset
    send(item(PRESET), CB_SETCURSEL, 4 + 1, 0);
    send(h, WM_COMMAND, PRESET | (CBN_SELCHANGE as usize) << 16, 0);
    STATE.with_borrow(|s| assert!(s.items.iter().all(|i| i.opts.get("size") == "10")));
    assert!(text(item(COMMAND)).contains(" && "), "two passes");
    // for one: its start
    let it = windows_sys::Win32::UI::Controls::LVITEMW { stateMask: 2, state: 2, ..unsafe { std::mem::zeroed() } };
    send(item(LIST), windows_sys::Win32::UI::Controls::LVM_SETITEMSTATE, 1, &it as *const _ as isize);
    assert_eq!(files::selected(), [1]);
    let start = convert_core::opts::FIELDS.iter().position(|f| f.key == "start").unwrap();
    set_text(item(CONTROL + start), "0:30");
    STATE.with_borrow(|s| assert_eq!((s.items[0].opts.get("start"), s.items[1].opts.get("start")), ("", "0:30")));
    set_text(item(CONTROL + start), "0:90");
    assert_eq!(text(item(STATUS)), files::problem(convert_core::opts::Problem::Field("start")));
    files::remove();
    assert_eq!(names(), ["a.mp4"]);
    std::fs::remove_dir_all(dir).unwrap();
    unsafe { DestroyWindow(h) };
}

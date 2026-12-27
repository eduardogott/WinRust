//! The whole window without FFmpeg: needs a display.
use super::*;

#[test]
fn options_go_to_the_chosen_files() {
    let h = make();
    let dir = std::env::temp_dir().join(format!("convert-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir); // of a run that failed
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

fn wait(what: &str, until: impl Fn() -> bool) {
    let begun = std::time::Instant::now();
    while !until() {
        assert!(begun.elapsed().as_secs() < 60, "{what}");
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// With WINRUST_FFMPEG=C:\...\ffmpeg.exe: from the button to the finished files, and a stop in the middle.
#[test]
fn converts_with_a_real_ffmpeg() {
    let Some(exe) = std::env::var_os("WINRUST_FFMPEG").map(PathBuf::from) else { return eprintln!("WINRUST_FFMPEG is not set: nothing is checked") };
    let tools = Tools::at(&exe).expect("ffmpeg.exe and ffprobe.exe");
    let caps = tools.caps().expect("a list of encoders");
    let dir = std::env::temp_dir().join(format!("convert-ä {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir); // of a run that failed
    std::fs::create_dir_all(&dir).unwrap();
    let film = dir.join("ein Film 100%.mkv");
    let a = format!("-v error -f lavfi -i testsrc2=s=640x360:r=25:d=6 -f lavfi -i sine=d=6 -c:v mpeg4 -q:v 2 {}", "OUT");
    let a: Vec<String> = a.split(' ').map(|s| if s == "OUT" { film.to_string_lossy().into_owned() } else { s.into() }).collect();
    assert!(tools.run(&a, false).status().unwrap().success());
    let h = make();
    need::found(Some((tools, caps)));
    files::add(vec![dir.clone()]);
    wait("probing", || STATE.with_borrow(|s| s.items[0].stage == Stage::Ready));
    assert!(text(item(COMMAND)).contains("-c:v libx264"));
    let names = || {
        let mut v: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    };
    let idle = || STATE.with_borrow(|s| s.run.is_none());
    for expected in ["ein Film 100%.mp4", "ein Film 100% (2).mp4"] {
        send(h, WM_COMMAND, START, 0);
        assert!(!idle());
        wait("converting", idle);
        STATE.with_borrow(|s| assert!(matches!(&s.items[0].stage, Stage::Done(p, n) if p.file_name().unwrap() == expected && *n > 1000), "{:?}", s.items[0].stage));
        commands::again(&[]);
    }
    STATE.with_borrow_mut(|s| s.items[0].opts = Opts::default().with(&[("vcodec", "hevc"), ("speed", "7"), ("split", "2")]));
    let before = names();
    send(h, WM_COMMAND, START, 0);
    wait("the first news", || STATE.with_borrow(|s| matches!(s.items[0].stage, Stage::Running(..))));
    send(h, WM_COMMAND, START, 0);
    wait("stopping", idle);
    STATE.with_borrow(|s| assert_eq!(s.items[0].stage, Stage::Stopped));
    assert_eq!(names(), before, "nothing is left behind");
    // what FFmpeg says comes back
    STATE.with_borrow_mut(|s| s.items[0].opts = Opts::default().with(&[("outargs", "-no_such_thing 1")]));
    send(h, WM_COMMAND, START, 0);
    wait("failing", idle);
    STATE.with_borrow(|s| assert!(matches!(&s.items[0].stage, Stage::Failed(e) if e.contains("no_such_thing")), "{:?}", s.items[0].stage));
    std::fs::remove_dir_all(&dir).unwrap();
    unsafe { DestroyWindow(h) };
}

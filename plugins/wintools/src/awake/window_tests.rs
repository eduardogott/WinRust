//! The real window: what the buttons begin and end, and a picture of it.
use super::plan::{Command, Mode};
use super::*;
use crate::testing::{alone, pump, shot};

fn label(h: HWND, id: usize) -> String {
    text(ui::item(h, id))
}

#[test]
fn start_extend_stop_and_the_picture() {
    let _one = alone();
    // the choices file of the person who runs the tests is left alone
    unsafe { std::env::set_var("APPDATA", std::env::temp_dir().join(format!("winrust-awake-{}", std::process::id()))) };
    let h = make();
    unsafe { ShowWindow(h, SW_SHOW) };
    refresh(h);
    pump(|| true);
    shot(h, "awake-idle.bmp");
    assert_eq!(label(h, ui::STATUS), "");

    send(h, WM_COMMAND, START, 0);
    assert!(STATE.with_borrow(|s| s.hold.as_ref().is_some_and(|x| x.secs_left().is_some_and(|l| l > 1790 && l <= 1800))));
    assert!(label(h, ui::STATUS).contains("0:30"), "{}", label(h, ui::STATUS));
    send(h, WM_COMMAND, MORE, 0);
    assert!(label(h, ui::STATUS).contains("1:00"), "{}", label(h, ui::STATUS));
    pump(|| true);
    shot(h, "awake-on.bmp");
    assert!(load().mode == Mode::Half);

    // closing while it runs keeps the program
    send(h, WM_CLOSE, 0, 0);
    assert!(STATE.with_borrow(|s| s.hold.is_some()));
    obey(h, Command::Show);
    assert!(visible(h));
    send(h, WM_COMMAND, START, 0);
    assert!(STATE.with_borrow(|s| s.hold.is_none()));
    obey(h, Command::Start(90));
    assert!(label(h, ui::STATUS).contains("1:30"));
    obey(h, Command::Off);
    assert!(STATE.with_borrow(|s| s.hold.is_none()));
    send(h, WM_CLOSE, 0, 0);
    assert_eq!(unsafe { IsWindow(h) }, 0);
    pump(|| true);
}

#[test]
fn the_adapters_can_be_counted() {
    let a = hold::received();
    assert!(hold::received() >= a);
}

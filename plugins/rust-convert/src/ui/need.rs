//! FFmpeg: looking for it, and getting it when it is not there.
use super::*;
use crate::{install, post};

/// Looks for FFmpeg away from this thread, then asks the graphics card.
pub fn look() {
    let (h, chosen) = (main_window() as isize, STATE.with_borrow(|s| s.kept.ffmpeg.clone()));
    std::thread::spawn(move || {
        let found = Tools::find(&chosen).and_then(|t| Some((t.clone(), t.caps()?)));
        let next = found.clone();
        post(h, TOOLS, 0, found);
        if let Some((t, mut caps)) = next {
            t.try_hardware(&mut caps);
            post(h, CAPS, 0, caps);
        }
    });
}

pub fn found(f: Option<(Tools, Caps)>) {
    STATE.with_borrow_mut(|s| {
        s.looked = true;
        s.sure = false;
        if let Some((t, c)) = f {
            (s.tools, s.caps) = (Some(t), c);
        }
    });
    files::read_all();
    layout::layout(main_window());
    commands::refresh();
}

pub fn sure(c: Caps) {
    STATE.with_borrow_mut(|s| (s.caps, s.sure) = (c, true));
    commands::refresh();
}

pub fn get(h: HWND) {
    let Some(winget) = install::winget() else {
        info(h, say("need.web"));
        winrust_common::launch::web_page(install::PAGE);
        return;
    };
    if !confirm(h, say("need.ask")) {
        return;
    }
    enable(NEED_INSTALL, false);
    set_text(item(STATUS), say("need.running"));
    let h = h as isize;
    std::thread::spawn(move || post(h, INSTALLED, 0, install::install(&winget)));
}

pub fn installed(h: HWND, r: Result<(), String>) {
    enable(NEED_INSTALL, true);
    if let Err(e) = r {
        info(h, &format!("{} {e}", say("need.failed")));
    }
    look();
}

pub fn choose(h: HWND) {
    let Some(p) = open_file(h, "ffmpeg.exe|ffmpeg.exe||") else { return };
    match Tools::at(&p).and_then(|t| Some((t.clone(), t.caps()?))) {
        Some(_) => {
            STATE.with_borrow_mut(|s| s.kept.ffmpeg = p.to_string_lossy().into_owned());
            commands::remember();
            look();
        }
        None => info(h, say("need.wrong")),
    }
}

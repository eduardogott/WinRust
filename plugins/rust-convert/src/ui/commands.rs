//! Buttons, and everything that hangs on the state: the words, what is grey, the command line.
use super::*;
use crate::keep;

pub fn command(h: HWND, id: usize, code: u32) {
    if form::command(h, id, code) {
        return;
    }
    match id {
        PRESET if code == CBN_SELCHANGE => presets::chosen(),
        _ if code != BN_CLICKED => {}
        ADD => files::add(dialogs::choose_files(h)),
        FOLDER => files::add(dialogs::choose_folder(h).into_iter().collect()),
        REMOVE => files::remove(),
        JOIN => progress::start(h, true),
        START if STATE.with_borrow(|s| s.run.is_some()) => progress::stop(),
        START => progress::start(h, false),
        PRESET_SAVE => presets::save(h),
        PRESET_DELETE => presets::delete(),
        WHERE_CHOOSE => {
            if let Some(p) = dialogs::choose_folder(h) {
                folder(p.to_string_lossy().into_owned());
            }
        }
        WHERE_RESET => folder(String::new()),
        COPY => dialogs::copy(h, &text(item(COMMAND))),
        NEED_INSTALL => need::get(h),
        NEED_CHOOSE => need::choose(h),
        PAGE..KEY_ALL => {
            if let Some(p) = PAGES.get(id - PAGE) {
                form::open_page(p.0);
            }
        }
        _ => {}
    }
}

fn folder(p: String) {
    STATE.with_borrow_mut(|s| s.kept.folder = p);
    show_where();
    remember();
    refresh();
}

pub fn show_where() {
    let f = STATE.with_borrow(|s| s.kept.folder.clone());
    set_text(item(WHERE), if f.is_empty() { say("where.same") } else { &f });
    enable(WHERE_RESET, !f.is_empty());
}

pub fn remember() {
    let k = STATE.with_borrow_mut(|s| {
        s.kept.opts = s.opts.clone();
        s.kept.clone()
    });
    keep::save(&k);
}

/// The options of these files changed: what was done can be done again.
pub fn again(at: &[usize]) {
    STATE.with_borrow_mut(|s| {
        for (_, i) in s.items.iter_mut().enumerate().filter(|(n, _)| at.is_empty() || at.contains(n)) {
            if matches!(i.stage, Stage::Done(..) | Stage::Failed(_) | Stage::Stopped) {
                i.stage = Stage::Ready;
            }
        }
    });
    files::rows();
}

/// Other rows are chosen: the form shows the options of the first.
pub fn selection() {
    let at = files::selected();
    STATE.with_borrow_mut(|s| {
        // with nothing chosen: those of the first file, which "all files" then starts from
        if let Some(o) = s.items.get(at.first().copied().unwrap_or(0)).filter(|_| !at.is_empty() || s.items.len() == 1).map(|i| i.opts.clone()) {
            s.opts = o;
        }
    });
    form::fill();
    presets::follow();
    refresh();
}

pub fn refresh() {
    let at = files::selected();
    STATE.with_borrow(|s| {
        let (busy, n) = (s.run.is_some(), s.items.len());
        let need = s.looked && s.tools.is_none();
        visible(NEED_INSTALL, need);
        visible(NEED_CHOOSE, need);
        set_text(item(START), say(if busy { "stop" } else { "start" }));
        enable(START, busy || (s.tools.is_some() && s.items.iter().any(|i| i.info.is_some())));
        enable(JOIN, !busy && n > 1 && s.tools.is_some());
        enable(REMOVE, !busy && !at.is_empty());
        let whom = match (n, at.len()) {
            (0, _) => say("for.none").to_string(),
            (_, 0) => say("for.all").to_string(),
            (_, k) => format!("{} {k}", say("for.some")),
        };
        set_text(item(FOR), &whom);
        let command = s.items.get(at.first().copied().unwrap_or(0)).filter(|i| i.info.is_some()).map(|i| files::command_of(s, i));
        let count = |f: fn(&Stage) -> bool| s.items.iter().filter(|i| f(&i.stage)).count();
        let (done, failed) = (count(|s| matches!(s, Stage::Done(..))), count(|s| matches!(s, Stage::Failed(_))));
        let status = match &command {
            _ if need => say("need").to_string(),
            Some(Err(p)) => files::problem(*p),
            _ if done + failed > 0 && !busy => format!("{} {done}{}", say("summary.done"), if failed > 0 { format!(", {} {failed}", say("summary.failed")) } else { String::new() }),
            Some(Ok((_, Some((w, h))))) => format!("{} {w}×{h}.", say("smaller")),
            _ if s.tools.is_some() && !s.sure && s.opts.get("device") != "cpu" => say("state.checking").to_string(),
            _ if n > 1 && at.len() != 1 => say("join.note").to_string(),
            _ => String::new(),
        };
        set_text(item(STATUS), &status);
        set_text(item(COMMAND), &command.and_then(Result::ok).map_or(String::new(), |c| c.0));
    });
}

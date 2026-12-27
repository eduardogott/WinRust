//! Starting, stopping, and what the converting thread reports.
use super::*;
use crate::work::{self, News, Task};
use crate::post;

/// Converts what is ready; `join`: all of it into one file.
pub fn start(h: HWND, join: bool) {
    let at = files::selected();
    // with files selected only those are converted, unless they are all done or cannot be
    let run = STATE.with_borrow_mut(|s| {
        let tools = s.tools.clone()?;
        let able = |i: &Item| i.info.is_some() && !matches!(i.stage, Stage::Unknown | Stage::Reading);
        let wanted = |n: &usize, i: &Item| able(i) && (at.is_empty() || at.contains(n)) && (join || !matches!(i.stage, Stage::Done(..)));
        let mut tasks: Vec<Task> = s.items.iter().enumerate().filter(|(n, i)| wanted(n, i))
            .map(|(_, i)| Task { id: i.id, path: i.path.clone(), info: i.info.clone().unwrap_or_default(), opts: i.opts.clone(), more: vec![] }).collect();
        if tasks.is_empty() || (join && tasks.len() < 2) {
            return None;
        }
        if join {
            let rest = tasks.split_off(1);
            tasks[0].opts = s.opts.clone();
            tasks[0].more = rest.into_iter().map(|t| (t.path, t.info)).collect();
        }
        for i in &mut s.items {
            if tasks.iter().any(|t| t.id == i.id) {
                i.stage = Stage::Waiting;
            }
        }
        let stop = Stop::default();
        s.run = Some(stop.clone());
        let folder = (!s.kept.folder.is_empty()).then(|| PathBuf::from(&s.kept.folder));
        Some((tools, s.caps.clone(), tasks, folder, stop))
    });
    let Some((tools, caps, tasks, folder, stop)) = run else {
        if join {
            info(h, &files::problem(convert_core::opts::Problem::Join));
        }
        return;
    };
    commands::remember();
    files::rows();
    commands::refresh();
    let h = h as isize;
    work::run(tools, caps, tasks, folder, stop, move |n| post(h, NEWS, 0, n));
}

pub fn stop() {
    if let Some(r) = STATE.with_borrow(|s| s.run.clone()) {
        r.now();
    }
}

pub fn news(n: News) {
    let (id, stage) = match n {
        News::Started(id) => (id, Stage::Running(0.0, None)),
        News::Part(id, p, left) => (id, Stage::Running(p, left)),
        News::Ended(id, Ok((p, bytes))) => (id, Stage::Done(p, bytes)),
        News::Ended(id, Err(f)) => (id, files::failure(f)),
        News::AllDone => {
            STATE.with_borrow_mut(|s| s.run = None);
            commands::refresh();
            unsafe { FlashWindow(main_window(), 1) };
            return;
        }
    };
    STATE.with_borrow_mut(|s| s.items.iter_mut().filter(|i| i.id == id).for_each(|i| i.stage = stage.clone()));
    files::row(id);
    if !matches!(stage, Stage::Running(..)) {
        commands::refresh();
    }
}

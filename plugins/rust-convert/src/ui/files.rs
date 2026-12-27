//! The list of files: adding, removing, choosing, and what each row says.
use super::*;
use crate::{post, work::Failure};
use convert_core::{names, opts::Problem, probe::Media};
use std::path::Path;
use windows_sys::Win32::UI::Controls::*;

const KNOWN: &[&str] = &[
    "mp4", "mkv", "mov", "webm", "avi", "ts", "m2ts", "mts", "wmv", "flv", "mpg", "mpeg", "vob", "3gp", "m4v", "ogv", "mxf", "gif", "mp3", "m4a", "aac", "opus", "ogg", "oga", "flac", "wav",
    "wma", "ac3", "dts", "aiff", "aif", "amr", "ape", "jpg", "jpeg", "png", "webp", "avif", "heic", "bmp", "tif", "tiff", "jxl", "jp2", "tga", "m4b", "mka",
];
const MOST: usize = 2000;

pub fn make(h: HWND) {
    let list = ctl(h, "SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_SHOWSELALWAYS, WS_EX_CLIENTEDGE, LIST);
    send(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
    for (i, (key, width)) in [("col.file", 320), ("col.kind", 270), ("col.result", 150), ("col.state", 300)].into_iter().enumerate() {
        let mut t = w(say(key));
        let c = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH, cx: px(width), pszText: t.as_mut_ptr(), ..unsafe { std::mem::zeroed() } };
        send(list, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
    }
}

pub fn bytes(n: u64) -> String {
    let n = n as f64;
    match n {
        n if n >= 1e9 => format!("{:.2} GB", n / 1e9),
        n if n >= 1e7 => format!("{:.0} MB", n / 1e6),
        n if n >= 1e6 => format!("{:.1} MB", n / 1e6),
        n => format!("{:.0} KB", (n / 1e3).ceil()),
    }
}

pub fn problem(p: Problem) -> String {
    let key = match p {
        Problem::Field(k) => return format!("{} {}", say("problem.field"), say(k)),
        Problem::Codec => "codec",
        Problem::Copy => "copy",
        Problem::Small => "small",
        Problem::Length => "length",
        Problem::NoSound => "nosound",
        Problem::NoVideo => "novideo",
        Problem::Range => "range",
        Problem::NoSubs => "nosubs",
        Problem::Join => "join",
        Problem::Encoder => "encoder",
    };
    say(&format!("problem.{key}")).to_string()
}

pub fn failure(f: Failure) -> Stage {
    match f {
        Failure::Stopped => Stage::Stopped,
        Failure::Problem(p) => Stage::Failed(problem(p)),
        Failure::Said(s) => Stage::Failed(s),
    }
}

fn cells(i: &Item) -> [String; 4] {
    let state = match &i.stage {
        Stage::Reading => say("state.reading").into(),
        Stage::Ready => say("state.ready").into(),
        Stage::Unknown => say("state.unknown").into(),
        Stage::Waiting => say("state.waiting").into(),
        Stage::Stopped => say("state.stopped").into(),
        Stage::Failed(why) => format!("{}: {why}", say("state.failed")),
        Stage::Running(p, left) => {
            let bar = (p * 10.0) as usize;
            let left = left.map_or(String::new(), |l| format!(" · {} {}", convert_core::time::text(l, false), say("state.left")));
            format!("{}{} {:.0} %{left}", "█".repeat(bar), "░".repeat(10 - bar.min(10)), p * 100.0)
        }
        Stage::Done(_, n) => {
            let before = i.info.as_ref().map_or(0, |i| i.bytes);
            let less = if *n > 0 && *n < before { format!(" · {:.0} % {}", 100.0 - *n as f64 * 100.0 / before as f64, say("state.saved")) } else { String::new() };
            format!("{} · {}{less}", say("state.done"), bytes(*n))
        }
    };
    let kind = i.info.as_ref().map_or(String::new(), |n| {
        let long = if n.media() == Some(Media::Image) || n.length <= 0.0 { String::new() } else { format!(" · {}", convert_core::time::text(n.length, false)) };
        format!("{} · {}{long}", n.summary(), bytes(n.bytes))
    });
    let result = match &i.stage {
        Stage::Done(p, _) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        _ => i.opts.get("out").to_uppercase(),
    };
    [i.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), kind, result, state]
}

fn write_row(at: usize, cells: &[String; 4], new: bool) {
    let list = item(LIST);
    for (col, c) in cells.iter().enumerate() {
        let mut t = w(c);
        let it = LVITEMW { mask: LVIF_TEXT, iItem: at as i32, iSubItem: col as i32, pszText: t.as_mut_ptr(), ..unsafe { std::mem::zeroed() } };
        send(list, if new && col == 0 { LVM_INSERTITEMW } else { LVM_SETITEMW }, 0, &it as *const _ as isize);
    }
}

/// The row of the file `id` again.
pub fn row(id: u32) {
    let found = STATE.with_borrow(|s| s.items.iter().position(|i| i.id == id).map(|at| (at, cells(&s.items[at]))));
    if let Some((at, c)) = found {
        filling(|| write_row(at, &c, false));
    }
}

pub fn rows() {
    let ids: Vec<u32> = STATE.with_borrow(|s| s.items.iter().map(|i| i.id).collect());
    ids.into_iter().for_each(row);
}

/// The places of the selected rows.
pub fn selected() -> Vec<usize> {
    let (list, mut at, mut v) = (item(LIST), usize::MAX, vec![]);
    loop {
        let next = send(list, LVM_GETNEXTITEM, at, LVNI_SELECTED as isize);
        if next < 0 {
            return v;
        }
        at = next as usize;
        v.push(at);
    }
}

fn select(on: bool) {
    let it = LVITEMW { stateMask: LVIS_SELECTED, state: if on { LVIS_SELECTED } else { 0 }, ..unsafe { std::mem::zeroed() } };
    filling(|| send(item(LIST), LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize));
    commands::selection();
}

pub fn select_all() {
    select(true);
}

pub fn select_none() {
    select(false);
}

/// Everything in the folders that looks like media, sorted by name.
fn expand(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    fn walk(dir: &Path, deep: u32, v: &mut Vec<PathBuf>) {
        let mut inside: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.filter_map(|f| Some(f.ok()?.path())).collect()).unwrap_or_default();
        inside.sort_by_key(|p| winrust_common::files::name_key(&p.to_string_lossy()));
        for p in inside {
            let link = std::fs::symlink_metadata(&p).map_or(true, |m| m.file_type().is_symlink());
            if v.len() >= MOST || link {
                continue;
            }
            if p.is_dir() {
                if deep > 0 {
                    walk(&p, deep - 1, v);
                }
            } else if !p.to_string_lossy().contains(".unfinished.") && p.extension().is_some_and(|e| KNOWN.contains(&e.to_string_lossy().to_lowercase().as_str())) {
                v.push(p);
            }
        }
    }
    let mut v = vec![];
    for p in paths {
        if p.is_dir() { walk(&p, 8, &mut v) } else { v.push(p) }
    }
    v.truncate(MOST);
    v
}

pub fn add(paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let new: Vec<PathBuf> = expand(paths).into_iter().filter_map(|p| std::path::absolute(p).ok()).collect();
    for p in new {
        let made = STATE.with_borrow_mut(|s| {
            if s.items.iter().any(|i| i.path == p) {
                return None;
            }
            let opts = convert_core::presets::apply(&Opts::default(), &s.opts);
            s.items.push(Item { id: s.next, path: p, info: None, opts, stage: Stage::Reading });
            s.next += 1;
            s.items.last().map(|i| (s.items.len() - 1, cells(i)))
        });
        if let Some((at, c)) = made {
            filling(|| write_row(at, &c, true));
        }
    }
    read_all();
    commands::refresh();
}

/// Asks ffprobe about every file that is still unknown, away from this thread.
pub fn read_all() {
    let Some(tools) = STATE.with_borrow(|s| s.tools.clone()) else { return };
    let todo: Vec<(u32, PathBuf)> = STATE.with_borrow(|s| s.items.iter().filter(|i| i.stage == Stage::Reading).map(|i| (i.id, i.path.clone())).collect());
    let h = main_window() as isize;
    if !todo.is_empty() {
        std::thread::spawn(move || todo.into_iter().for_each(|(id, p)| post(h, PROBED, id as usize, tools.probe(&p).ok())));
    }
}

pub fn probed(id: u32, info: Option<Info>) {
    STATE.with_borrow_mut(|s| {
        if let Some(i) = s.items.iter_mut().find(|i| i.id == id && i.stage == Stage::Reading) {
            // the first options were for a film: a picture becomes a picture, a song a song
            let media = info.as_ref().and_then(|i| i.media());
            i.stage = if media.is_some() { Stage::Ready } else { Stage::Unknown };
            let film = |out: &str| ["mp4", "mkv", "mov", "webm", "avi", "ts", "gif"].contains(&out);
            match media {
                Some(Media::Image) if !convert_core::args::is_picture(i.opts.get("out")) => i.opts.set("out", "jpg"),
                Some(Media::Audio) if film(i.opts.get("out")) || convert_core::args::is_picture(i.opts.get("out")) => i.opts.set("out", "mp3"),
                _ => {}
            }
            convert_core::shown::settle(&mut i.opts);
            i.info = info;
        }
    });
    row(id);
    commands::selection();
}

pub fn remove() {
    let gone = selected();
    let (list, busy) = (item(LIST), STATE.with_borrow(|s| s.run.is_some()));
    if busy {
        return;
    }
    for at in gone.into_iter().rev() {
        STATE.with_borrow_mut(|s| s.items.remove(at));
        filling(|| send(list, LVM_DELETEITEM, at, 0));
    }
    commands::selection();
}

/// Double click: the result, or the file itself.
fn open(at: usize) {
    let p = STATE.with_borrow(|s| s.items.get(at).map(|i| if let Stage::Done(p, _) = &i.stage { p.clone() } else { i.path.clone() }));
    if let Some(p) = p {
        winrust_common::launch::program(&p.to_string_lossy());
    }
}

pub fn notified(_: HWND, lp: LPARAM) {
    let n = unsafe { &*(lp as *const NMHDR) };
    if n.idFrom != LIST || FILLING.get() {
        return;
    }
    match n.code {
        LVN_ITEMCHANGED => {
            let c = unsafe { &*(lp as *const NMLISTVIEW) };
            if c.uChanged & LVIF_STATE != 0 && (c.uNewState ^ c.uOldState) & LVIS_SELECTED != 0 {
                commands::selection();
            }
        }
        NM_DBLCLK => {
            let a = unsafe { &*(lp as *const NMITEMACTIVATE) };
            if a.iItem >= 0 {
                open(a.iItem as usize);
            }
        }
        LVN_KEYDOWN => {
            let k = unsafe { &*(lp as *const NMLVKEYDOWN) };
            if k.wVKey == windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_DELETE {
                remove();
            }
        }
        _ => {}
    }
}

/// The command for the first of the chosen files, as FFmpeg gets it.
pub fn command_of(s: &State, i: &Item) -> Result<(String, Option<(u32, u32)>), Problem> {
    use convert_core::args::{Job, many, plan};
    let info = i.info.as_ref().ok_or(Problem::NoVideo)?;
    let stem = i.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let folder = if s.kept.folder.is_empty() { i.path.parent().unwrap_or(Path::new("")).to_path_buf() } else { PathBuf::from(&s.kept.folder) };
    let out = if info.media().is_some_and(|m| many(&i.opts, m)) { folder.join(&stem) } else { folder.join(format!("{stem}.{}", i.opts.get("out"))) };
    let p = plan(&Job { input: &i.path, info, opts: &i.opts, caps: &s.caps, out: &out, stem: &stem, notes: Path::new("ffmpeg2pass"), charset: "" })?;
    let exe = s.tools.as_ref().map_or("ffmpeg".into(), |t| t.ffmpeg.to_string_lossy().into_owned());
    Ok((p.passes.iter().map(|a| names::command_line(&exe, a)).collect::<Vec<_>>().join(" && "), p.smaller))
}

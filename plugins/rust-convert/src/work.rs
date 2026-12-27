//! Converting, one file after another, away from the window's thread.
use crate::tools::{Tools, last_line};
use convert_core::args::{self, Job};
use convert_core::{caps::Caps, names, opts::{Opts, Problem}, probe::Info, progress::Progress};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}};
use std::time::Instant;
use windows_sys::Win32::System::{JobObjects::*, Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState}};

pub struct Task {
    pub id: u32,
    pub path: PathBuf,
    pub info: Info,
    pub opts: Opts,
    /// Other files that come after it in the same result.
    pub more: Vec<(PathBuf, Info)>,
}

pub enum Failure {
    Problem(Problem),
    /// What FFmpeg or Windows said.
    Said(String),
    Stopped,
}

pub enum News {
    Started(u32),
    /// Part done (0..=1) and seconds to go.
    Part(u32, f64, Option<f64>),
    Ended(u32, Result<(PathBuf, u64), Failure>),
    AllDone,
}

/// Stops a run from the window's thread.
#[derive(Clone, Default)]
pub struct Stop {
    asked: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Stop {
    pub fn now(&self) {
        self.asked.store(true, Relaxed);
        if let Some(c) = self.child.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = c.kill();
        }
    }
}

/// FFmpeg ends together with this program, also when that crashes.
fn bind(child: &Child) {
    static JOB: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut l: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, &l as *const _ as *const _, size_of_val(&l) as u32);
        job as isize
    });
    unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle()) };
}

/// The code page of a subtitle file for FFmpeg; empty when it is Unicode.
pub fn charset(file: &str) -> String {
    let mut b = vec![];
    let read = std::fs::File::open(file).and_then(|f| f.take(4 << 20).read_to_end(&mut b));
    let unicode = b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) || match std::str::from_utf8(&b) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(), // only the 4 MB ended inside a letter
    };
    if file.is_empty() || read.is_err() || unicode { String::new() } else { format!("CP{}", unsafe { windows_sys::Win32::Globalization::GetACP() }) }
}

fn taken(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

fn size(p: &Path) -> u64 {
    match std::fs::read_dir(p) {
        Ok(d) => d.filter_map(|f| f.ok()?.metadata().ok()).map(|m| m.len()).sum(),
        Err(_) => std::fs::metadata(p).map_or(0, |m| m.len()),
    }
}

/// One pass. `at`: which one of how many.
fn pass(tools: &Tools, a: &[String], low: bool, length: f64, at: (usize, usize), begun: Instant, stop: &Stop, part: &dyn Fn(f64, Option<f64>)) -> Result<(), Failure> {
    let said = |e: std::io::Error| Failure::Said(e.to_string());
    let mut child = tools.run(a, low).spawn().map_err(said)?;
    bind(&child);
    let (out, err) = (child.stdout.take(), child.stderr.take());
    {
        let mut slot = stop.child.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some(child);
        if stop.asked.load(Relaxed) {
            slot.iter_mut().for_each(|c| _ = c.kill());
        }
    }
    // read at the same time, or a talkative file would fill the pipe and stand still
    let errors = std::thread::spawn(move || {
        let mut keep = std::collections::VecDeque::new();
        for l in err.into_iter().flat_map(|e| BufReader::new(e).split(b'\n')).map_while(Result::ok) {
            keep.push_back(String::from_utf8_lossy(&l[..l.len().min(2000)]).into_owned());
            if keep.len() > 40 {
                keep.pop_front();
            }
        }
        Vec::from(keep).join("\n")
    });
    let mut p = Progress::default();
    for l in out.into_iter().flat_map(|o| BufReader::new(o).split(b'\n')).map_while(Result::ok) {
        if p.line(&String::from_utf8_lossy(&l)) {
            let done = p.part(length, at.0, at.1);
            part(done, Progress::left(done, begun.elapsed().as_secs_f64()));
        }
    }
    let errors = errors.join().unwrap_or_default();
    let mut child = stop.child.lock().unwrap_or_else(|e| e.into_inner()).take();
    let ok = child.as_mut().and_then(|c| c.wait().ok()).is_some_and(|s| s.success());
    match (stop.asked.load(Relaxed), ok) {
        (true, _) => Err(Failure::Stopped),
        (_, true) => Ok(()),
        _ => Err(Failure::Said(last_line(&errors))),
    }
}

/// Deletes what an unfinished run wrote: only names that this run found free.
fn clean(p: &Path) {
    if p.is_dir() {
        let _ = std::fs::remove_dir_all(p);
    } else {
        let _ = std::fs::remove_file(p);
    }
}

pub fn convert(tools: &Tools, caps: &Caps, t: &Task, folder: Option<&Path>, stop: &Stop, part: &dyn Fn(f64, Option<f64>)) -> Result<(PathBuf, u64), Failure> {
    let o = &t.opts;
    let folder = folder.or(t.path.parent()).unwrap_or(Path::new("."));
    let stem = t.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let several = t.more.is_empty() && t.info.media().is_some_and(|m| args::many(o, m));
    let ext = if several { "" } else { o.get("out") };
    let wanted = names::free(folder, &stem, ext, taken);
    let unfinished = names::unfinished(&wanted);
    let temp = names::free(folder, &unfinished.with_extension("").file_name().unwrap_or_default().to_string_lossy(), ext, taken);
    let temp = if several { names::free(folder, &unfinished.file_name().unwrap_or_default().to_string_lossy(), "", taken) } else { temp };
    let notes = std::env::temp_dir().join(format!("winrust-convert-{}-{}", std::process::id(), t.id));
    let plan = if t.more.is_empty() {
        args::plan(&Job { input: &t.path, info: &t.info, opts: o, caps, out: &temp, stem: &stem, notes: &notes, charset: &charset(o.get("subfile")) })
    } else {
        let files: Vec<(&Path, &Info)> = std::iter::once((t.path.as_path(), &t.info)).chain(t.more.iter().map(|m| (m.0.as_path(), &m.1))).collect();
        args::join(&files, o, caps, &temp)
    }
    .map_err(Failure::Problem)?;
    if several {
        std::fs::create_dir(&temp).map_err(|e| Failure::Said(e.to_string()))?;
    }
    let begun = Instant::now();
    let low = o.get("priority") == "low";
    let mut r = Ok(());
    for (n, a) in plan.passes.iter().enumerate() {
        r = pass(tools, a, low, plan.length, (n, plan.passes.len()), begun, stop, part);
        if r.is_err() {
            break;
        }
    }
    for end in ["-0.log", "-0.log.mbtree", ".log", ".log.cutree"] {
        let _ = std::fs::remove_file(format!("{}{end}", notes.display()));
    }
    if r.is_ok() && size(&temp) == 0 {
        r = Err(Failure::Said("0 B".into()));
    }
    let done = r.and_then(|_| {
        // free again: another program may have taken the name in the meantime
        let to = names::free(folder, &stem, ext, taken);
        std::fs::rename(&temp, &to).map_err(|e| Failure::Said(e.to_string())).map(|_| (size(&to), to))
    });
    match done {
        Ok((bytes, to)) => Ok((to, bytes)),
        Err(e) => {
            clean(&temp);
            Err(e)
        }
    }
}

pub fn run(tools: Tools, caps: Caps, tasks: Vec<Task>, folder: Option<PathBuf>, stop: Stop, tell: impl Fn(News) + Send + 'static) {
    std::thread::spawn(move || {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) }; // until this thread ends
        for t in &tasks {
            if stop.asked.load(Relaxed) {
                tell(News::Ended(t.id, Err(Failure::Stopped)));
                continue;
            }
            tell(News::Started(t.id));
            let r = convert(&tools, &caps, t, folder.as_deref(), &stop, &|p, left| tell(News::Part(t.id, p, left)));
            tell(News::Ended(t.id, r));
        }
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        tell(News::AllDone);
    });
}

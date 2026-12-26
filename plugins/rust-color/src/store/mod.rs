//! %APPDATA%\WinRust\colors.txt (the history) and color-picker.txt (the choices). The window never waits for the disk:
//! one thread does the work in order and says when it is done; the list shown is changed at once.
pub mod history;

use crate::{colour::{Format, Rgb}, pick::lens::ZOOMS};
use history::Entry;
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
    thread::JoinHandle,
};
use winrust_common::{records, style::write_atomic_bytes, tf};

const HISTORY: &str = "colors.txt";
const SETTINGS: &str = "color-picker.txt";
/// The row of `records` for the history: Settings > "Stored on this PC" can turn it off, limit and clear it.
const RECORD: &str = "colors";
const READ_MAX: u64 = 256 * 1024; // nobody's 30 colours get near this

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// What a picked colour is copied as.
    pub format: Format,
    /// Index into `ZOOMS`.
    pub zoom: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { format: Format::Hex, zoom: 3 }
    }
}

impl Settings {
    fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for l in text.lines() {
            match l.split_once('=').map(|(k, v)| (k.trim().trim_start_matches('\u{FEFF}'), v.trim())) {
                Some(("format", v)) => s.format = Format::from_id(v).unwrap_or(s.format),
                Some(("zoom", v)) => s.zoom = v.parse().ok().filter(|z| *z < ZOOMS.len()).unwrap_or(s.zoom),
                _ => {}
            }
        }
        s
    }
    fn format(self) -> String {
        format!("format = {}\nzoom = {}\n", self.format.id(), self.zoom)
    }
}

#[derive(Clone, Copy)]
enum Job {
    Add(Rgb, u64),
    Remove(Rgb),
    Clear,
    Settings(Settings),
}

/// What is in the file now (None: nothing was read, or it is not kept), and what went wrong.
type Reply = (Option<Vec<Entry>>, Option<String>);

pub struct Store {
    jobs: Option<Sender<Job>>,
    replies: Receiver<Reply>,
    thread: Option<JoinHandle<()>>,
    waiting: usize,
    pub list: Vec<Entry>,
    pub settings: Settings,
}

fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).map(|p| p.join("WinRust"))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Empty when missing; an error for a file that is not ours to overwrite (another encoding, no access).
fn read(file: &Path) -> io::Result<String> {
    let mut s = String::new();
    match std::fs::File::open(file) {
        Ok(f) => f.take(READ_MAX).read_to_string(&mut s).map(|_| s),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(s),
        Err(e) => Err(e),
    }
}

/// One job on the files in `dir`. The history is read again first: Settings may have cleared or shortened it meanwhile.
fn work(dir: &Path, job: Job, keep: bool) -> io::Result<Option<Vec<Entry>>> {
    if let Job::Settings(s) = job {
        return write_atomic_bytes(&dir.join(SETTINGS), s.format().as_bytes()).map(|_| None);
    }
    if !keep && matches!(job, Job::Add(..)) {
        return Ok(None);
    }
    let file = dir.join(HISTORY);
    let mut list = history::parse(&read(&file)?);
    let before = list.clone();
    match job {
        Job::Add(c, at) => history::add(&mut list, c, at),
        Job::Remove(c) => history::remove(&mut list, c),
        _ => list.clear(),
    }
    if list != before {
        write_atomic_bytes(&file, history::format(&list).as_bytes())?;
    }
    Ok(keep.then_some(list))
}

impl Store {
    /// `done` runs on the worker's thread after each job: it tells the window to call `take`.
    pub fn open(done: impl Fn() + Send + 'static) -> Self {
        let dir = dir();
        let text = |name| dir.as_ref().and_then(|d| read(&d.join(name)).ok()).unwrap_or_default();
        let settings = Settings::parse(&text(SETTINGS));
        let list = if records::remember(RECORD) { history::parse(&text(HISTORY)) } else { vec![] };
        let (jobs, todo) = channel::<Job>();
        let (say, replies) = channel::<Reply>();
        let thread = std::thread::spawn(move || {
            for job in todo {
                let r = match &dir {
                    Some(d) => work(d, job, matches!(job, Job::Settings(_)) || records::remember(RECORD)),
                    None => Err(io::Error::new(io::ErrorKind::NotFound, "APPDATA")),
                };
                let _ = say.send(match r {
                    Ok(list) => (list, None),
                    Err(e) => (None, Some(failed(&e))),
                });
                done();
            }
        });
        Store { jobs: Some(jobs), replies, thread: Some(thread), waiting: 0, list, settings }
    }

    fn send(&mut self, job: Job) {
        if self.jobs.as_ref().is_some_and(|j| j.send(job).is_ok()) {
            self.waiting += 1;
        }
    }

    pub fn add(&mut self, c: Rgb) {
        let at = now();
        history::add(&mut self.list, c, at);
        self.send(Job::Add(c, at));
    }

    pub fn remove(&mut self, c: Rgb) {
        history::remove(&mut self.list, c);
        self.send(Job::Remove(c));
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.send(Job::Clear);
    }

    pub fn set(&mut self, s: Settings) {
        if s != self.settings {
            self.settings = s;
            self.send(Job::Settings(s));
        }
    }

    /// The answers that came. The file's list replaces the shown one only when no newer change is on its way.
    pub fn take(&mut self) -> Option<String> {
        let mut error = None;
        while let Ok((list, e)) = self.replies.try_recv() {
            self.waiting = self.waiting.saturating_sub(1);
            error = e.or(error);
            if let (0, Some(list)) = (self.waiting, list) {
                self.list = list;
            }
        }
        error
    }

    /// Waits for what is still to be written.
    pub fn close(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn failed(e: &io::Error) -> String {
    tf!("Не удалось сохранить: {e}", "Could not save: {e}", ja: "保存できませんでした: {e}", pt: "Não foi possível salvar: {e}", zh: "无法保存：{e}", cs: "Uložení se nezdařilo: {e}", es: "No se pudo guardar: {e}", de: "Speichern fehlgeschlagen: {e}", fr: "Enregistrement impossible : {e}", tr: "Kaydedilemedi: {e}", tw: "無法儲存：{e}", ko: "저장하지 못했습니다: {e}", uk: "Не вдалося зберегти: {e}")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let d = std::env::temp_dir().join(format!("winrust-color-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Temp(d)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const A: Rgb = Rgb::from_hex(0x112233);
    const B: Rgb = Rgb::from_hex(0x445566);

    #[test]
    fn jobs_change_the_file_and_the_folder_is_made() {
        let t = Temp::new("jobs");
        assert_eq!(work(&t.0, Job::Add(A, 1), true).unwrap().unwrap().len(), 1);
        assert_eq!(work(&t.0, Job::Add(B, 2), true).unwrap().unwrap()[0].rgb, B);
        assert_eq!(std::fs::read_to_string(t.0.join(HISTORY)).unwrap(), "2\t#445566\n1\t#112233\n");
        assert_eq!(work(&t.0, Job::Remove(B), true).unwrap().unwrap()[0].rgb, A);
        // cleared by Settings meanwhile: it stays cleared
        std::fs::remove_file(t.0.join(HISTORY)).unwrap();
        assert_eq!(work(&t.0, Job::Add(B, 3), true).unwrap().unwrap(), [Entry { at: 3, rgb: B }]);
        assert_eq!(work(&t.0, Job::Clear, true).unwrap().unwrap(), []);
        assert_eq!(std::fs::read_dir(&t.0).unwrap().count(), 1, "no temporary files left");
    }

    #[test]
    fn a_history_that_is_off_is_not_written() {
        let t = Temp::new("off");
        assert_eq!(work(&t.0, Job::Add(A, 1), false).unwrap(), None);
        assert!(!t.0.join(HISTORY).exists());
    }

    #[test]
    fn a_file_in_another_encoding_is_left_alone() {
        let t = Temp::new("utf16");
        std::fs::create_dir_all(&t.0).unwrap();
        let other = b"\xff\xfe#\x001\x00";
        std::fs::write(t.0.join(HISTORY), other).unwrap();
        assert!(work(&t.0, Job::Add(A, 1), true).is_err());
        assert_eq!(std::fs::read(t.0.join(HISTORY)).unwrap(), other);
    }

    #[test]
    fn settings_come_back_and_junk_means_the_default() {
        let s = Settings { format: Format::Oklch, zoom: 5 };
        assert_eq!(Settings::parse(&s.format()), s);
        assert_eq!(Settings::parse("format = x\nzoom = 999\nzoom\n= 3\n"), Settings::default());
        let t = Temp::new("settings");
        assert_eq!(work(&t.0, Job::Settings(s), false).unwrap(), None);
        assert_eq!(Settings::parse(&read(&t.0.join(SETTINGS)).unwrap()), s);
    }

    #[test]
    fn an_older_answer_does_not_undo_a_newer_change() {
        let (say, replies) = channel();
        let (jobs, _todo) = channel();
        let mut s = Store { jobs: Some(jobs), replies, thread: None, waiting: 0, list: vec![], settings: Settings::default() };
        s.add(A);
        s.add(B);
        say.send((Some(vec![Entry { at: 1, rgb: A }]), None)).unwrap();
        assert_eq!(s.take(), None);
        assert_eq!(s.list[0].rgb, B);
        say.send((Some(vec![Entry { at: 2, rgb: B }]), Some("full".into()))).unwrap();
        assert_eq!(s.take().as_deref(), Some("full"));
        assert_eq!(s.list, [Entry { at: 2, rgb: B }]);
    }
}

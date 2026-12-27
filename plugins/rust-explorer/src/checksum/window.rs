//! The window of "Checksums…" and of "Verify checksums": the files, their values, and what was expected. It has a thread of
//! its own and no owner, so the folder window keeps working.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{algo::{self, ALL, Algo}, save, texts, report::{find, report, state_text}, work::{self, Shared, State, Task}};
use crate::*;
use crate::form::{self, Form, Look, Page, area};
use std::{cell::Cell, os::windows::io::AsRawHandle, sync::Arc, thread::JoinHandle};
use windows_sys::Win32::{Graphics::Gdi::*, System::IO::CancelSynchronousIo};

const FILES: usize = 101;
const SUMS: usize = 102;
const EXPECTED: usize = 103;
const STATUS: usize = 104;
const COPY: usize = 110;
const COPY_ALL: usize = 111;
const SAVE: usize = 112;
const STOP: usize = 113;
const LVIS_BOTH: u32 = 3; // focused and selected

struct View {
    verify: bool,
    paths: Vec<PathBuf>, // the selection, or the checksum file
    clip: String, // a checksum found on the clipboard at the start
    shared: Arc<Shared>,
    worker: RefCell<Option<JoinHandle<()>>>,
    seen: Cell<u64>,
    done: Cell<bool>,
    file: Cell<usize>, // whose values are shown
    verdict: RefCell<(String, bool)>,
    bar: Cell<RECT>,
    percent: Cell<u64>,
}

impl View {
    fn put_text(dc_list: HWND, it: &mut LVITEMW, text: &str) {
        if it.mask & LVIF_TEXT == 0 || it.cchTextMax < 1 || dc_list.is_null() { return; }
        let wide: Vec<u16> = text.encode_utf16().take(it.cchTextMax as usize - 1).chain([0]).collect();
        unsafe { ptr::copy_nonoverlapping(wide.as_ptr(), it.pszText, wide.len()) };
    }

    fn cell(&self, list: HWND, id: usize, it: &mut LVITEMW) {
        let row = it.iItem as usize;
        let entries = self.shared.lock();
        let text = if id == FILES {
            match entries.get(row) { Some(e) if it.iSubItem == 0 => e.name.clone(), Some(e) => state_text(e), None => return }
        } else {
            let Some(a) = ALL.get(row) else { return };
            match (it.iSubItem, entries.get(self.file.get()).map(|e| &e.state)) {
                (0, _) => a.name().into(),
                (_, Some(State::Done(s))) => s[*a as usize].clone().unwrap_or_default(),
                _ => "…".into(),
            }
        };
        Self::put_text(list, it, &text);
    }

    /// Compares the typed value with what is known.
    unsafe fn judge(&self, win: HWND) {
        let typed = form::text_of(GetDlgItem(win, EXPECTED as i32));
        let finished = self.shared.finished.load(Relaxed);
        let verdict = if typed.trim().is_empty() { (String::new(), true) } else {
            match algo::expected(&typed) {
                None => (texts::not_a_sum().into(), false),
                Some((a, sum)) => {
                    let entries = self.shared.lock();
                    match find(&entries, a, &sum, finished) {
                        Ok(i) => (texts::matches(a.name(), &entries[i].name), true),
                        Err(true) => (texts::waiting().into(), true),
                        Err(false) => (texts::no_match().into(), false),
                    }
                }
            }
        };
        if *self.verdict.borrow() != verdict {
            *self.verdict.borrow_mut() = verdict;
            InvalidateRect(win, ptr::null(), 0);
        }
    }

    fn status_line(&self) -> String {
        let s = &self.shared;
        if let Some(e) = s.error.lock().unwrap_or_else(|e| e.into_inner()).clone() { return e; }
        if !s.listed.load(Relaxed) { return texts::listing().into(); }
        let entries = s.lock();
        let count = |f: fn(&State) -> bool| entries.iter().filter(|e| f(&e.state)).count() as u64;
        let (all, waiting) = (entries.len() as u64, count(|s| matches!(s, State::Waiting)));
        let mut line = if !s.finished.load(Relaxed) {
            texts::reading(all - waiting, all, &size_text(s.done.load(Relaxed)), &size_text(s.total.load(Relaxed)))
        } else {
            let head = if self.verify {
                let (ok, changed, missing) = (count(|s| matches!(s, State::Matches)), count(|s| matches!(s, State::Changed)), count(|s| matches!(s, State::Missing)));
                texts::verified(ok, changed, missing, all - ok - changed - missing)
            } else { texts::made(all - waiting) };
            if waiting > 0 { format!("{}. {head}", texts::stopped()) } else { head }
        };
        if s.cut.load(Relaxed) { line += &format!(" · {}", texts::cut()); }
        let bad = s.bad_lines.load(Relaxed);
        if bad > 0 { line += &format!(" · {}", texts::bad_lines(bad)); }
        line
    }

    unsafe fn refresh(&self, win: HWND) {
        let s = &self.shared;
        let finished = s.finished.load(Relaxed);
        let percent = if finished { 100 } else { (s.done.load(Relaxed) * 100 / s.total.load(Relaxed).max(1)).min(100) };
        if self.percent.replace(percent) != percent { InvalidateRect(win, &self.bar.get(), 0); }
        form::set_text(GetDlgItem(win, STATUS as i32), &self.status_line());
        let changed = s.changed.load(Relaxed);
        if self.seen.replace(changed) == changed { return; }
        let list = GetDlgItem(win, FILES as i32);
        let n = s.lock().len();
        let before = SendMessageW(list, LVM_GETITEMCOUNT, 0, 0);
        SendMessageW(list, LVM_SETITEMCOUNT, n, LVSICF_NOSCROLL as isize);
        if before == 0 && n > 0 { select(list, 0); }
        InvalidateRect(list, ptr::null(), 0);
        if !self.verify { InvalidateRect(GetDlgItem(win, SUMS as i32), ptr::null(), 0); self.judge(win); }
        if finished && !self.done.replace(true) {
            let stop = GetDlgItem(win, STOP as i32);
            if windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == stop { SetFocus(list); }
            ShowWindow(stop, SW_HIDE);
            let save = GetDlgItem(win, SAVE as i32);
            if !save.is_null() { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(save, 1); }
        }
    }

    fn halt(&self) {
        self.shared.cancel.store(true, Relaxed);
        // do not wait for a slow drive to give the piece that is being read
        if let Some(t) = self.worker.borrow().as_ref() { if !t.is_finished() { unsafe { CancelSynchronousIo(t.as_raw_handle() as _) }; } }
    }

    /// The kind chosen in the list of values.
    unsafe fn chosen(win: HWND) -> Algo {
        let row = SendMessageW(GetDlgItem(win, SUMS as i32), LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
        ALL.get(row as usize).copied().unwrap_or(Algo::Sha256)
    }

    unsafe fn copy(&self, win: HWND, all: bool) {
        let text = {
            let entries = self.shared.lock();
            if all { report(&entries) } else {
                let Some(e) = entries.get(self.file.get()) else { return };
                match &e.state { State::Done(s) => s[Self::chosen(win) as usize].clone().unwrap_or_default(), _ if self.verify => format!("{}: {}", e.name, state_text(e)), _ => return }
            }
        };
        if let Err(e) = sh::clip_text(win, &text) { warn(win, &e.message()); }
    }
}

unsafe fn select(list: HWND, row: usize) {
    let mut it: LVITEMW = std::mem::zeroed();
    (it.stateMask, it.state) = (LVIS_BOTH, LVIS_BOTH);
    SendMessageW(list, LVM_SETITEMSTATE, row, &it as *const _ as isize);
}

impl Page for View {
    fn build(&self, f: &Form, w: i32, h: i32) -> HWND {
        let sc = ui::sc;
        let scroll = unsafe { GetSystemMetrics(SM_CXVSCROLL) };
        f.label(RECT { left: sc(24), top: sc(12), right: w - sc(24), bottom: sc(32) }, "", STATUS);
        self.bar.set(RECT { left: sc(24), top: sc(36), right: w - sc(24), bottom: sc(40) });
        let bottom = h - sc(16);
        let files = RECT { left: sc(24), top: sc(50), right: w - sc(24), bottom: if self.verify { bottom - sc(44) } else { sc(196) } };
        let wide = files.right - files.left - scroll;
        let list = f.list(files, FILES, &[wide * 2 / 3, wide / 3]);
        if !self.verify {
            let sums = RECT { left: sc(24), top: sc(204), right: w - sc(24), bottom: sc(336) };
            let sums = f.list(sums, SUMS, &[sc(90), wide - sc(90) + scroll / 2]);
            unsafe { SendMessageW(sums, LVM_SETITEMCOUNT, ALL.len(), 0); select(sums, 0); }
            f.label(area(24, 344, 600, 20), texts::expected(), 0);
            let edit = f.edit(RECT { left: sc(24), top: sc(366), right: w - sc(24), bottom: sc(398) }, EXPECTED, &self.clip, "", 0);
            unsafe { SendMessageW(edit, EM_SETSEL, 0, -1) };
        }
        let mut x = sc(24);
        let mut next = |wd: i32| { let r = RECT { left: x, top: bottom - sc(32), right: x + sc(wd), bottom }; x = r.right + sc(8); r };
        f.button(next(110), COPY, texts::copy());
        f.button(next(150), COPY_ALL, texts::copy_all());
        if !self.verify {
            let save = f.button(next(150), SAVE, texts::save());
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(save, 0) };
        }
        f.button(RECT { left: w - sc(264), top: bottom - sc(32), right: w - sc(148), bottom }, STOP, texts::stop());
        f.button(RECT { left: w - sc(140), top: bottom - sc(32), right: w - sc(24), bottom }, form::OK, texts::close());
        unsafe {
            SetTimer(f.win, 1, 100, None);
            self.refresh(f.win);
        }
        list
    }

    fn command(&self, f: &Form, id: usize, code: u32) {
        unsafe {
            match id {
                EXPECTED if code == EN_CHANGE => self.judge(f.win),
                COPY if code == BN_CLICKED => self.copy(f.win, false),
                COPY_ALL if code == BN_CLICKED => self.copy(f.win, true),
                STOP if code == BN_CLICKED => self.halt(),
                SAVE if code == BN_CLICKED => {
                    let entries = self.shared.lock().clone();
                    save::save(f.win, &self.paths, &entries, Self::chosen(f.win));
                }
                form::OK => f.close(form::OK),
                _ => {}
            }
        }
    }

    fn look(&self, id: usize) -> Look { if id == form::OK { Look::Main } else { Look::Plain } }

    fn paint(&self, _f: &Form, dc: HDC) {
        unsafe {
            let bar = self.bar.get();
            ui::fill(dc, bar, ui::pill(), ui::sc(4));
            let done = (bar.right - bar.left) as i64 * self.percent.get() as i64 / 100;
            ui::fill(dc, RECT { right: bar.left + done as i32, ..bar }, ui::pal().accent, ui::sc(4));
            let verdict = self.verdict.borrow();
            let color = if verdict.1 { ui::pal().text } else { winrust_common::style::mix(newfile::dialog::ERROR_RED, ui::pal().text, 0.25) };
            let r = RECT { left: ui::sc(24), top: ui::sc(402), right: bar.right, bottom: ui::sc(426) };
            ui::text(dc, &verdict.0, r, color, DT_LEFT);
        }
    }

    fn message(&self, f: &Form, msg: u32, _: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        unsafe {
            if msg == WM_TIMER { self.refresh(f.win); return Some(0); }
            if msg != WM_NOTIFY { return None; }
            let hdr = &*(lp as *const NMHDR);
            let id = hdr.idFrom;
            if id != FILES && id != SUMS { return None; }
            match hdr.code {
                LVN_GETDISPINFOW => { self.cell(hdr.hwndFrom, id, &mut (*(lp as *mut NMLVDISPINFOW)).item); Some(0) }
                LVN_ITEMCHANGED if id == FILES => {
                    let n = &*(lp as *const NMLISTVIEW);
                    if n.uNewState & LVIS_BOTH != 0 && n.iItem >= 0 {
                        self.file.set(n.iItem as usize);
                        InvalidateRect(GetDlgItem(f.win, SUMS as i32), ptr::null(), 0);
                    }
                    Some(0)
                }
                LVN_KEYDOWN if (*(lp as *const NMLVKEYDOWN)).wVKey == u16::from(b'C') && GetKeyState(0x11) < 0 => { self.copy(f.win, false); Some(1) }
                NM_CUSTOMDRAW if id == FILES => {
                    let cd = &mut *(lp as *mut NMLVCUSTOMDRAW);
                    Some(match cd.nmcd.dwDrawStage {
                        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as isize,
                        CDDS_ITEMPREPAINT => {
                            if self.shared.lock().get(cd.nmcd.dwItemSpec).is_some_and(|e| matches!(e.state, State::Changed | State::Missing | State::BadName | State::Failed(_))) {
                                cd.clrText = winrust_common::style::mix(newfile::dialog::ERROR_RED, ui::pal().text, 0.25);
                            }
                            CDRF_DODEFAULT as isize
                        }
                        _ => CDRF_DODEFAULT as isize,
                    })
                }
                _ => None,
            }
        }
    }
}

/// Opens the window on a thread of its own and returns at once. `owner` only tells the screen's scale.
pub(super) fn open(owner: HWND, paths: Vec<PathBuf>, verify: bool) {
    let owner = owner as isize;
    std::thread::spawn(move || {
        sh::init(); // COM for the save dialog
        unsafe { ui::set_dpi(GetDpiForWindow(owner as HWND)) };
        let clip = if verify { None } else { sh::clip_text_get().filter(|t| algo::expected(t).is_some_and(|e| e.0 != Algo::Crc32)) };
        let shared = Arc::new(Shared::default());
        let task = if verify { Task::Verify(paths[0].clone()) } else { Task::Make(paths.clone()) };
        let worker = std::thread::spawn({
            let shared = shared.clone();
            move || work::run(task, &shared, |n, bytes| unsafe {
                MessageBoxW(ptr::null_mut(), w(&texts::online_question(n, &size_text(bytes))).as_ptr(), w("WinRust Explorer").as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND) == IDYES
            })
        });
        let title = if verify { texts::verify_label() } else { texts::label().trim_end_matches('…') };
        let name = match paths.as_slice() { [p] => p.file_name().unwrap_or_default().to_string_lossy().into_owned(), _ => String::new() };
        let title = if name.is_empty() { title.to_string() } else { format!("{name} - {title}") };
        let view = View {
            verify, paths, clip: clip.map(|c| c.trim().to_string()).unwrap_or_default(), shared, worker: RefCell::new(Some(worker)), seen: Cell::new(u64::MAX),
            done: Cell::new(false), file: Cell::new(0), verdict: RefCell::new((String::new(), true)), bar: Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }), percent: Cell::new(0),
        };
        form::run(ptr::null_mut(), &title, 720, if verify { 480 } else { 486 }, &view);
        view.halt();
    });
}

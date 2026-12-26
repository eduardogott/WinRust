//! The comparison: the folders are read on a worker, a row per difference shows what will be done, and "Synchronize…"
//! says in numbers what that is and asks.
#![allow(unsafe_op_in_unsafe_fn)]

use super::{plan::{self, Act, Item, Preset, State}, scan, texts};
use crate::*;
use crate::form::{self, Form, Look, Page};
use crate::jobs::{Sync, has_bin};
use std::{cell::Cell, sync::{Arc, Mutex, atomic::AtomicU64}};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus};

const LIST: usize = 101;
const STATUS: usize = 102;
const MIRROR_R: usize = 110;
const MIRROR_L: usize = 111;
const BOTH: usize = 112;
const NONE: usize = 113;
const TO_R: usize = 120;
const TO_L: usize = 121;
const DEL: usize = 122;
const SKIP: usize = 123;
const SAME: usize = 130;
const BYTES: usize = 131;
const READY: u32 = WM_APP + 1;
const LVIS_BOTH: u32 = 3; // focused and selected

type Found = Result<Vec<Item>, String>;

struct Shared { stop: Arc<AtomicBool>, seen: Arc<AtomicU64>, found: Arc<Mutex<Option<(u64, Found)>>> }

struct View {
    left: PathBuf,
    right: PathBuf,
    items: RefCell<Vec<Item>>,
    shown: RefCell<Vec<usize>>,
    shared: RefCell<Shared>,
    round: Cell<u64>,
    busy: Cell<bool>,
    same: Cell<bool>,
    bytes: Cell<bool>,
    win: Cell<HWND>,
    agreed: RefCell<Option<Sync>>,
}

impl View {
    fn control(&self, id: usize) -> HWND { unsafe { GetDlgItem(self.win.get(), id as i32) } }

    fn stop(&self) { self.shared.borrow().stop.store(true, Relaxed); }

    /// Reads both folders again, away from the window.
    fn scan(&self) {
        self.stop();
        let round = self.round.get() + 1;
        self.round.set(round);
        let (stop, seen, found) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)), self.shared.borrow().found.clone());
        *self.shared.borrow_mut() = Shared { stop: stop.clone(), seen: seen.clone(), found: found.clone() };
        self.busy.set(true);
        self.items.borrow_mut().clear();
        self.show();
        let (left, right, bytes, win) = (self.left.clone(), self.right.clone(), self.bytes.get(), self.win.get() as isize);
        std::thread::spawn(move || {
            let w = scan::Watch { stop: &stop, seen: &seen };
            let result = (|| {
                let (l, r) = (scan::tree(&left, &w)?, scan::tree(&right, &w)?);
                let mut items = plan::compare(&l, &r);
                if bytes { scan::contents(&left, &right, &mut items, &w)?; }
                for i in &mut items { i.act = plan::preset(i, Preset::Both); }
                Ok(items)
            })();
            let result = match result { Ok(v) => Ok(v), Err(e) => match texts::why(e) { Some(text) => Err(text), None => return } };
            *found.lock().unwrap_or_else(|e| e.into_inner()) = Some((round, result));
            unsafe { PostMessageW(win as HWND, READY, 0, 0) };
        });
    }

    fn show(&self) {
        *self.shown.borrow_mut() = self.items.borrow().iter().enumerate().filter(|(_, i)| self.same.get() || i.state != State::Same).map(|(n, _)| n).collect();
        let n = self.shown.borrow().len();
        let list = self.control(LIST);
        unsafe {
            SendMessageW(list, LVM_SETITEMCOUNT, n, 0);
            InvalidateRect(list, ptr::null(), 1);
        }
        self.status();
    }

    fn status(&self) {
        let text = if self.busy.get() {
            tf!("Сравнение… {}", "Comparing… {}", ja: "比較中… {}", pt: "Comparando… {}", zh: "正在比较… {}", es: "Comparando… {}", de: "Vergleiche… {}", fr: "Comparaison… {}", tw: "正在比較… {}", uk: "Порівняння… {}", self.shared.borrow().seen.load(Relaxed))
        } else {
            let items = self.items.borrow();
            let s = plan::summary(&items);
            let differ = items.iter().filter(|i| i.state != State::Same).count();
            tf!("Различий: {}. Копий: {}, замен: {}, удалений: {}", "Differences: {}. Copies: {}, replaced: {}, deleted: {}", ja: "相違: {}。コピー: {}、置換: {}、削除: {}", pt: "Diferenças: {}. Cópias: {}, substituídos: {}, excluídos: {}", zh: "差异：{}。复制：{}，替换：{}，删除：{}", es: "Diferencias: {}. Copias: {}, reemplazos: {}, eliminados: {}", de: "Unterschiede: {}. Kopien: {}, ersetzt: {}, gelöscht: {}", fr: "Différences : {}. Copies : {}, remplacés : {}, supprimés : {}", tw: "差異：{}。複製：{}，取代：{}，刪除：{}", uk: "Відмінностей: {}. Копій: {}, замін: {}, видалень: {}", differ, s.new, s.over, s.delete)
        };
        form::set_text(self.control(STATUS), &text);
    }

    fn selected(&self) -> Vec<usize> {
        let (list, shown, mut out, mut at) = (self.control(LIST), self.shown.borrow(), Vec::new(), usize::MAX);
        loop {
            at = unsafe { SendMessageW(list, LVM_GETNEXTITEM, at, LVNI_SELECTED as isize) } as usize;
            let Some(&i) = shown.get(at) else { return out };
            out.push(i);
        }
    }

    /// Gives the selected rows, and all that is in a selected folder, the action `what` says for each (if it may).
    fn choose(&self, what: impl Fn(&Item) -> Act) {
        let selected = self.selected();
        {
            let mut items = self.items.borrow_mut();
            let folders: Vec<PathBuf> = selected.iter().map(|&i| items[i].rel.clone()).collect();
            for i in items.iter_mut() {
                if folders.iter().any(|f| i.rel.starts_with(f)) {
                    let act = what(i);
                    if plan::allowed(i, act) { i.act = act; }
                }
            }
        }
        unsafe { InvalidateRect(self.control(LIST), ptr::null(), 0) };
        self.status();
    }

    fn all(&self, p: Preset) {
        for i in self.items.borrow_mut().iter_mut() { i.act = plan::preset(i, p); }
        unsafe { InvalidateRect(self.control(LIST), ptr::null(), 0) };
        self.status();
    }

    /// "Synchronize…": says what would happen; true when agreed.
    fn confirm(&self) -> bool {
        if self.busy.get() { return false; }
        let win = self.win.get();
        if jobs::busy() { warn(win, texts::busy()); return false; }
        let items = self.items.borrow().clone();
        let s = plan::summary(&items);
        if s.new + s.over + s.delete == 0 { return false; }
        let (bin_left, bin_right) = (has_bin(&self.left), has_bin(&self.right));
        let gone: Vec<&Path> = [(s.lost_left, bin_left, &self.left), (s.lost_right, bin_right, &self.right)].iter().filter(|(n, bin, _)| *n > 0 && !bin).map(|x| x.2.as_path()).collect();
        let text = texts::question(&s, &size_text(s.bytes), &gone);
        if unsafe { MessageBoxW(win, w(&text).as_ptr(), w("WinRust Explorer").as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) } != IDYES { return false; }
        *self.agreed.borrow_mut() = Some(Sync { left: self.left.clone(), right: self.right.clone(), items, bin_left, bin_right });
        true
    }

    fn cell(&self, it: &mut LVITEMW) {
        if it.mask & LVIF_TEXT == 0 || it.cchTextMax < 1 { return; }
        let items = self.items.borrow();
        let Some(i) = self.shown.borrow().get(it.iItem as usize).and_then(|&n| items.get(n)) else { return };
        let of = |m: Option<plan::Meta>| match m {
            Some(m) if m.dir => "📁".to_string(),
            Some(m) => format!("{}  {}", size_text(m.size), date_text(m.time)),
            None => "—".into(),
        };
        let text = match it.iSubItem {
            0 => i.rel.to_string_lossy().into_owned(),
            1 => of(i.left),
            2 => texts::act(i.act).into(),
            3 => of(i.right),
            _ => texts::state(i.state).into(),
        };
        let wide: Vec<u16> = text.encode_utf16().take(it.cchTextMax as usize - 1).chain([0]).collect();
        unsafe { ptr::copy_nonoverlapping(wide.as_ptr(), it.pszText, wide.len()) };
    }

    fn key(&self, vk: u16) -> bool {
        let ctrl = unsafe { GetKeyState(0x11) } < 0;
        match vk {
            0x20 => {
                // every selected row goes to what the first of them goes to
                let next = self.selected().first().map(|&n| plan::cycle(&self.items.borrow()[n]));
                if let Some(next) = next { self.choose(|_| next); }
            }
            0x2E => self.choose(plan::delete),
            0x27 if ctrl => self.choose(|_| Act::CopyRight),
            0x25 if ctrl => self.choose(|_| Act::CopyLeft),
            0x41 if ctrl => unsafe {
                let mut it: LVITEMW = std::mem::zeroed();
                (it.state, it.stateMask) = (LVIS_SELECTED, LVIS_SELECTED);
                SendMessageW(self.control(LIST), LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize);
            },
            0x74 => self.scan(),
            _ => return false,
        }
        true
    }
}

impl Page for View {
    fn build(&self, f: &Form, w: i32, h: i32) -> HWND {
        let sc = ui::sc;
        self.win.set(f.win);
        let (pad, gap) = (sc(16), sc(8));
        let line = |top: i32, height: i32, l: i32, r: i32| RECT { left: l, top, right: r, bottom: top + height };
        for (row, (name, path)) in [("←", &self.left), ("→", &self.right)].iter().enumerate() {
            f.label(line(sc(10) + sc(20) * row as i32, sc(18), pad, w - pad), &format!("{name}  {}", path.display()), 0);
        }
        // buttons share the width of a row
        let row = |top: i32, labels: &[(usize, &str)], from: i32, to: i32| {
            let each = (to - from - gap * (labels.len() as i32 - 1)) / labels.len() as i32;
            for (n, (id, text)) in labels.iter().enumerate() {
                let l = from + (each + gap) * n as i32;
                f.button(line(top, sc(30), l, l + each), *id, text);
            }
        };
        row(sc(54), &texts::presets().map(|(k, t)| ([MIRROR_R, MIRROR_L, BOTH, NONE][k], t)), pad, w - pad);
        let list = RECT { left: pad, top: sc(92), right: w - pad, bottom: h - sc(128) };
        let inner = list.right - list.left - unsafe { GetSystemMetrics(SM_CXVSCROLL) } - sc(4);
        let (side, act, state) = (inner * 19 / 100, inner * 9 / 100, inner * 16 / 100);
        let c = f.list(list, LIST, &[inner - side * 2 - act - state, side, act, side, state]);
        unsafe {
            let style = GetWindowLongW(c, GWL_STYLE) as u32;
            SetWindowLongW(c, GWL_STYLE, (style & !LVS_SINGLESEL) as i32);
        }
        f.label(line(h - sc(122), sc(20), pad, w - pad), "", STATUS);
        row(h - sc(96), &texts::actions().map(|(k, t)| ([TO_R, TO_L, DEL, SKIP][k], t)), pad, w - pad);
        row(h - sc(46), &texts::bottom().map(|(k, t)| ([SAME, BYTES, form::OK, form::CANCEL][k], t)), pad, w - pad);
        unsafe { SetTimer(f.win, 1, 200, None) };
        self.scan();
        c
    }

    fn command(&self, f: &Form, id: usize, _code: u32) {
        match id {
            MIRROR_R => self.all(Preset::MirrorRight),
            MIRROR_L => self.all(Preset::MirrorLeft),
            BOTH => self.all(Preset::Both),
            NONE => self.all(Preset::Nothing),
            TO_R => self.choose(|_| Act::CopyRight),
            TO_L => self.choose(|_| Act::CopyLeft),
            DEL => self.choose(plan::delete),
            SKIP => self.choose(|_| Act::Nothing),
            SAME => { self.same.set(!self.same.get()); self.show(); }
            BYTES => { self.bytes.set(!self.bytes.get()); self.scan(); }
            form::OK => if self.confirm() { f.close(form::OK) },
            _ => return,
        }
        unsafe {
            InvalidateRect(self.control(id), ptr::null(), 0);
            if matches!(id, SAME | BYTES) { SetFocus(self.control(LIST)); }
        }
    }

    fn look(&self, id: usize) -> Look {
        match id {
            form::OK => Look::Main,
            SAME if self.same.get() => Look::On,
            BYTES if self.bytes.get() => Look::On,
            _ => Look::Plain,
        }
    }

    fn message(&self, _f: &Form, msg: u32, _wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_TIMER => { if self.busy.get() { self.status(); } Some(0) }
            READY => {
                let found = self.shared.borrow().found.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some((_, result)) = found.filter(|f| f.0 == self.round.get()) {
                    self.busy.set(false);
                    match result {
                        Ok(items) => { *self.items.borrow_mut() = items; self.show(); }
                        Err(text) => { self.show(); form::set_text(self.control(STATUS), &text); }
                    }
                    if !self.shown.borrow().is_empty() {
                        let mut it: LVITEMW = unsafe { std::mem::zeroed() };
                        (it.state, it.stateMask) = (LVIS_BOTH, LVIS_BOTH);
                        unsafe { SendMessageW(self.control(LIST), LVM_SETITEMSTATE, 0, &it as *const _ as isize) };
                    }
                }
                Some(0)
            }
            WM_NOTIFY => unsafe {
                let n = &*(lp as *const NMHDR);
                if n.idFrom != LIST { return None; }
                match n.code {
                    LVN_GETDISPINFOW => { self.cell(&mut (*(lp as *mut NMLVDISPINFOW)).item); Some(0) }
                    LVN_KEYDOWN => self.key((*(lp as *const NMLVKEYDOWN)).wVKey).then_some(1),
                    _ => None,
                }
            },
            _ => None,
        }
    }
}

/// Shows the comparison of two folders; what was agreed to be done, if anything.
pub(super) fn run(h: HWND, left: PathBuf, right: PathBuf) -> Option<Sync> {
    let shared = Shared { stop: Arc::default(), seen: Arc::default(), found: Arc::default() };
    let view = View {
        left, right, items: RefCell::default(), shown: RefCell::default(), shared: RefCell::new(shared), round: Cell::new(0), busy: Cell::new(false),
        same: Cell::new(false), bytes: Cell::new(false), win: Cell::new(ptr::null_mut()), agreed: RefCell::default(),
    };
    let closed = form::run(h, texts::label().trim_end_matches('…'), 900, 600, &view);
    view.stop();
    if closed != form::OK { return None; }
    view.agreed.take()
}

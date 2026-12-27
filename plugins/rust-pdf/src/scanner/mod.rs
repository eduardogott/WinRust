//! The scanner window: which one, how, and off it goes. The pages come into the document one after the other.
mod local;
mod net;
mod texts;

use crate::busy::{self, Tell};
use crate::files;
use crate::state::*;
use pdf_core::scan::{Client, Colour, Feed, Found, Paper, Scanned, Trouble, Wanted, compact, look, sweep};
use pdf_core::write::Sheet;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use winrust_gui::{gui::*, theme};

const LIST: usize = 100;
const ADDRESS: usize = 101;
const LOOK: usize = 102;
const FEED: usize = 103; // to 106: feed, colour, resolution, paper
const STRAIGHT: usize = 107;
const SKIP: usize = 108;
const SAID: usize = 109;
const WM_FOUND: u32 = WM_APP + 4;

const DPI: [u32; 5] = [100, 200, 300, 400, 600];
const PAPERS: [(&str, Paper); 5] = [("", Paper::Whole), ("A4", Paper::Mm(210.0, 297.0)), ("A5", Paper::Mm(148.0, 210.0)), ("Letter", Paper::Mm(215.9, 279.4)), ("Legal", Paper::Mm(215.9, 355.6))];
/// Before the id of a scanner with a driver.
const LOCAL: &str = "wia:";

thread_local! {
    static OPEN: Cell<u8> = const { Cell::new(0) }; // 1 open, 2 scan, 3 closed
    static KNOWN: RefCell<Vec<Found>> = const { RefCell::new(Vec::new()) }; // the lines of the list
}

/// What the searching threads send; `End` when one of them is done.
enum News { One(Found), End }

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => match (wp & 0xffff, (wp >> 16) as u32) {
            (i, _) if i == IDOK as usize => OPEN.set(2),
            (i, _) if i == IDCANCEL as usize => OPEN.set(3),
            (LOOK, _) => search(h, true),
            (LIST, LBN_SELCHANGE) => pick(h),
            (LIST, LBN_DBLCLK) => {
                pick(h);
                OPEN.set(2);
            }
            _ => {}
        },
        WM_FOUND => match *unsafe { Box::from_raw(lp as *mut News) } {
            News::One(f) => found(h, f),
            News::End => searched(h),
        },
        WM_CLOSE => OPEN.set(3),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

fn pick(h: HWND) {
    let i = send(item(h, LIST), LB_GETCURSEL, 0, 0);
    if let Some(f) = KNOWN.with_borrow(|k| k.get(i as usize).cloned()) {
        set_text(item(h, ADDRESS), &f.address);
    }
}

fn found(h: HWND, f: Found) {
    let new = KNOWN.with_borrow_mut(|k| {
        let new = !k.iter().any(|o| o.address == f.address);
        if new { k.push(f.clone()) }
        new
    });
    if !new {
        return;
    }
    let l = item(h, LIST);
    let name = if f.name.is_empty() { f.address.clone() } else { f.name.clone() };
    send(l, LB_ADDSTRING, 0, w(&name).as_ptr() as isize);
    if text(item(h, ADDRESS)).trim().is_empty() || text(item(h, ADDRESS)) == f.address {
        send(l, LB_SETCURSEL, (send(l, LB_GETCOUNT, 0, 0) - 1) as usize, 0);
        pick(h);
    }
}

thread_local!(static LOOKING: Cell<u32> = const { Cell::new(0) }); // threads that still search
static STOP: AtomicBool = AtomicBool::new(false);

fn searched(h: HWND) {
    LOOKING.set(LOOKING.get().saturating_sub(1));
    if LOOKING.get() == 0 {
        let none = KNOWN.with_borrow(|k| k.is_empty());
        set_text(item(h, SAID), if none { texts::none() } else { "" });
        unsafe { EnableWindow(item(h, LOOK), 1) };
    }
}

/// Scanners with a driver, and those that tell the network that they are there. `hard`: every address of the network is asked too.
fn search(h: HWND, hard: bool) {
    let to = h as isize;
    let post = move |n: News| {
        let b = Box::into_raw(Box::new(n));
        if unsafe { PostMessageW(to as HWND, WM_FOUND, 0, b as LPARAM) } == 0 {
            drop(unsafe { Box::from_raw(b) });
        }
    };
    let stop = || STOP.load(Relaxed);
    let mut works: Vec<Box<dyn FnOnce() + Send>> = vec![Box::new(move || {
        look(Duration::from_secs(5), &stop, &move |f| post(News::One(f)));
        post(News::End);
    })];
    if hard {
        works.push(Box::new(move || {
            sweep(&net::Device, &stop, &move |f| post(News::One(f)));
            post(News::End);
        }));
    } else {
        works.push(Box::new(move || {
            local::all().into_iter().for_each(|(id, name)| post(News::One(Found { address: format!("{LOCAL}{id}"), name })));
            post(News::End);
        }));
    }
    let n = works.into_iter().filter_map(|f| std::thread::Builder::new().spawn(f).ok()).count() as u32;
    LOOKING.set(LOOKING.get() + n);
    set_text(item(h, SAID), if hard { texts::sweeping() } else { texts::looking() });
    unsafe { EnableWindow(item(h, LOOK), 0) };
}

fn combo(h: HWND, id: usize, names: &[String], at: usize) {
    let c = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id);
    names.iter().for_each(|n| _ = send(c, CB_ADDSTRING, 0, w(n).as_ptr() as isize));
    send(c, CB_SETCURSEL, at.min(names.len() - 1), 0);
}

fn make(h: HWND, o: &crate::options::Options) {
    let label = |s: &str, x: i32, y: i32, cx: i32| place(ctl(h, "STATIC", s, 0, 0, 0), px(x), px(y), px(cx), px(18));
    label(texts::scanners(), 14, 12, 440);
    place(ctl(h, "LISTBOX", "", WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32, WS_EX_CLIENTEDGE, LIST), px(14), px(32), px(452), px(110));
    label(texts::address(), 14, 152, 260);
    place(ctl(h, "EDIT", &o.scanner, WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, ADDRESS), px(14), px(172), px(290), px(26));
    place(ctl(h, "BUTTON", texts::look_hard(), WS_TABSTOP, 0, LOOK), px(312), px(171), px(154), px(28));
    let dpi: Vec<String> = DPI.iter().map(|d| format!("{d} dpi")).collect();
    let papers: Vec<String> = PAPERS.iter().map(|p| if p.0.is_empty() { texts::whole().into() } else { p.0.into() }).collect();
    let all = [(texts::feed(), texts::feeds().map(String::from).to_vec()), (texts::colour(), texts::colours().map(String::from).to_vec()), (texts::resolution(), dpi), (texts::paper(), papers)];
    for (i, (name, names)) in all.iter().enumerate() {
        let (x, y) = (14 + (i as i32 % 2) * 230, 212 + (i as i32 / 2) * 52);
        label(name, x, y, 220);
        combo(h, FEED + i, names, o.scan[i]);
        place(item(h, FEED + i), px(x), px(y + 20), px(222), px(200));
    }
    for (i, (id, name, on)) in [(STRAIGHT, texts::straight(), o.straight), (SKIP, texts::skip_empty(), o.skip_empty)].into_iter().enumerate() {
        let c = ctl(h, "BUTTON", name, WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, id);
        place(c, px(14), px(322 + i as i32 * 26), px(452), px(22));
        send(c, BM_SETCHECK, on as usize, 0);
    }
    place(ctl(h, "STATIC", "", 0, 0, SAID), px(14), px(384), px(240), px(36));
    place(ctl(h, "BUTTON", texts::scan(), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, IDOK as usize), px(262), px(384), px(100), px(30));
    place(ctl(h, "BUTTON", texts::close(), WS_TABSTOP, 0, IDCANCEL as usize), px(370), px(384), px(96), px(30));
}

/// The window; it stays until a scan begins or it is closed.
pub fn show() {
    let Some(o) = with(|a| a.options.clone()) else { return };
    let owner = main_h();
    if OPEN.get() == 1 {
        return;
    }
    let h = window("rust-pdf-scan", texts::title(), 496, 468, proc, WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    make(h, &o);
    theme::attach(h);
    OPEN.set(1);
    LOOKING.set(0);
    STOP.store(false, Relaxed);
    KNOWN.with_borrow_mut(|k| k.clear());
    if !o.scanner.is_empty() {
        found(h, Found { address: o.scanner.clone(), name: o.scanner_name.clone() });
    }
    search(h, false);
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut r);
        SetWindowPos(h, std::ptr::null_mut(), r.left + px(80), r.top + px(80), 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        EnableWindow(owner, 0);
        ShowWindow(h, SW_SHOW);
        SetFocus(item(h, IDOK as usize));
        let mut m: MSG = std::mem::zeroed();
        while OPEN.get() == 1 && winrust_common::msg::next(&mut m) {
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if OPEN.get() == 2 && text(item(h, ADDRESS)).trim().is_empty() {
                OPEN.set(1);
                set_text(item(h, SAID), texts::choose());
            }
        }
        let go = OPEN.replace(0) == 2;
        STOP.store(true, Relaxed);
        let wanted = keep(h);
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
        if go {
            scan(wanted.0, wanted.1);
        }
    }
}

/// Remembers what was chosen; the address and what is wanted.
fn keep(h: HWND) -> (String, Wanted) {
    let address = text(item(h, ADDRESS)).trim().to_string();
    let at = [0, 1, 2, 3].map(|i| send(item(h, FEED + i), CB_GETCURSEL, 0, 0).max(0) as usize);
    let on = |id| send(item(h, id), BM_GETCHECK, 0, 0) == 1;
    let name = KNOWN.with_borrow(|k| k.iter().find(|f| f.address == address).map(|f| f.name.clone())).unwrap_or_default();
    with(|a| {
        let o = &mut a.options;
        (o.scanner, o.scanner_name, o.scan, o.straight, o.skip_empty) = (address.clone(), name, at, on(STRAIGHT), on(SKIP));
        o.save();
    });
    let wanted = Wanted {
        feed: [Feed::Glass, Feed::Feeder, Feed::BothSides][at[0].min(2)],
        colour: if at[1] == 1 { Colour::Grey } else { Colour::Colour },
        dpi: DPI[at[2].min(DPI.len() - 1)],
        paper: PAPERS[at[3].min(PAPERS.len() - 1)].1,
    };
    (address, wanted)
}

enum Page { Said(&'static str), New(Sheet), Empty }

fn scan(address: String, wanted: Wanted) {
    let Some((straight, skip)) = with(|a| (a.options.straight, a.options.skip_empty)) else { return };
    let begun = Cell::new(false);
    let empty = std::rc::Rc::new(Cell::new(0));
    let count = empty.clone();
    busy::run(texts::scanning(), move |tell: &Tell<Page>| {
        let page = |bytes: Vec<u8>, dpi: u32| {
            let Ok(s) = Scanned::new(compact(bytes), dpi) else { return false };
            if skip && s.empty {
                tell.more(Page::Empty);
                return true;
            }
            let Ok(f) = s.file(straight) else { return false };
            tell.more(Page::New(Sheet::new(Arc::new(f), 0)));
            true
        };
        let stop = || tell.stopped();
        if let Some(id) = address.strip_prefix(LOCAL) {
            return local::scan(id, &wanted, &stop, |b, d| _ = page(b, d));
        }
        let run = || -> Result<(), Trouble> {
            let (client, able) = Client::connect(Arc::new(net::Device), &address)?;
            let job = client.start(&wanted, &able, &stop, &|| tell.more(Page::Said(texts::waking())))?;
            let mut n = 0;
            let r = loop {
                match client.page(&job, &stop) {
                    Ok(Some(b)) => {
                        page(b, wanted.dpi);
                        n += 1;
                        if wanted.feed == Feed::Glass { break Ok(()) }
                    }
                    Ok(None) => break if n == 0 && wanted.feed != Feed::Glass { Err(Trouble::EmptyFeeder) } else { Ok(()) },
                    Err(e) => break Err(e),
                }
            };
            client.end(&job);
            r
        };
        run().map_err(|t| texts::trouble(&t))
    }, move |p| match p {
        Page::Said(s) => say(s),
        Page::Empty => count.set(count.get() + 1),
        Page::New(s) => {
            if begun.replace(true) {
                with(|a| a.doc.follow(vec![s]));
                changed();
                with(|a| a.go_to(a.pages().len() - 1, 0.0));
                crate::sheet::scroll_bars();
            } else {
                files::put(with(|a| a.pages().len()).unwrap_or(0), vec![s]);
            }
            say(texts::pages(with(|a| a.pages().len()).unwrap_or(0)));
        }
    }, move |r| {
        if let Err(e) = r {
            if !e.is_empty() { msg_box(main_h(), &e, MB_ICONWARNING); }
        }
        say(if empty.get() > 0 { texts::skipped(empty.get()) } else { String::new() });
    });
}

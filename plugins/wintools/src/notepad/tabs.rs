use super::codec::{Enc, MAX, decode, encode, nul_preview, write_atomic};
use super::conflict::{Choice, compare_view, external_choice, read_only_view, reload};
use super::session::{clear_session, enabled as session_enabled, persist_session, schedule_save};
use super::one_window::tab_of;
use super::state::*;
use crate::{gui::*, richedit::*};
use std::path::PathBuf;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_common::{t, tf};

pub(super) fn switch(i: usize) {
    CUR.set(i);
    for (k, d) in DOCS.with_borrow(Clone::clone).iter().enumerate() {
        unsafe {
            ShowWindow(d.edit as HWND, if k == i { SW_SHOW } else { SW_HIDE });
            SetPropW(d.tab as HWND, w("wr-active").as_ptr(), (k == i) as usize as HANDLE);
            InvalidateRect(d.tab as HWND, std::ptr::null(), 0);
        }
    }
    titles();
    layout();
    super::look::soon(edit());
    super::find::forget();
    unsafe { SetFocus(edit()) };
    schedule_save();
}

pub(super) fn new_tab() {
    let h = main_h();
    let e = ctl(h, "RICHEDIT50W", "", WS_VSCROLL | WS_HSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_NOHIDESEL | ES_WANTRETURN) as u32, 0, 1);
    send(e, EM_SETTEXTMODE, TM_PLAINTEXT as usize, 0);
    send(e, EM_EXLIMITTEXT, 0, 0x7FFF_FFFE);
    send(e, EM_SETUNDOLIMIT, 1000, 0);
    send(e, EM_SETEVENTMASK, 0, (ENM_CHANGE | ENM_SELCHANGE) as isize);
    send(e, 0xD3 /* EM_SETMARGINS */, 3, (px(14) | px(14) << 16) as isize);
    apply_font(e); // sets the colour too, after the font
    super::view::wrap(e);
    super::look::follow(e);
    super::multi::follow(e);
    add_tab(Doc { edit: e as isize, tab: 0, path: None, enc: Enc::Utf8, lf: false, disk: None, text_id: 0, base_id: 0, big: false });
}

/// A file too large to edit: a tab that shows it from the disk.
pub(super) fn open_big(p: PathBuf) -> bool {
    let (e, enc, lf) = match super::big::open(main_h(), &p) {
        Ok(v) => v,
        Err(e) => {
            info(main_h(), &e.map_or_else(|| no_text(&p.display().to_string()), |e| format!("{}: {e}", p.display())));
            return false;
        }
    };
    add_tab(Doc { edit: e as isize, tab: 0, path: Some(p), enc, lf, disk: None, text_id: 0, base_id: 0, big: true });
    true
}

fn add_tab(d: Doc) {
    crate::theme::style_control(d.edit as HWND);
    let h = main_h();
    pub(super) static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(200);
    let tab = ctl(h, "BUTTON", "", BS_PUSHBUTTON as u32, 0, NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    set_kind(tab, KIND_TAB);
    DOCS.with_borrow_mut(|all| all.push(Doc { tab: tab as isize, ..d }));
    layout();
    switch(DOCS.with_borrow(Vec::len) - 1);
}

/// true = the current text may be thrown away (saved, or the user said so).
pub(super) fn may_discard() -> bool {
    if !modified(edit()) {
        return true;
    }
    let ask = tf!("Сохранить изменения в «{}»?", "Save changes to '{}'?", tw: "要儲存對「{}」所做的變更嗎？", uk: "Зберегти зміни в «{}»?", es: "¿Guardar los cambios en «{}»?", name(&doc()));
    match msg_box(main_h(), &ask, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save(false),
        IDNO => true,
        _ => false,
    }
}

pub(super) fn close_tab() {
    if !may_discard() {
        return;
    }
    if DOCS.with_borrow(Vec::len) == 1 {
        if OWNS_SESSION.get() {
            unsafe { KillTimer(main_h(), SAVE_TIMER) };
            clear_session();
        }
        unsafe { DestroyWindow(main_h()) };
        return;
    }
    let d = DOCS.with_borrow_mut(|d| d.remove(CUR.get()));
    // before the windows go: destroying the focused one sends messages that look the current tab up
    let cur = CUR.get().min(DOCS.with_borrow(Vec::len) - 1);
    CUR.set(cur);
    unsafe {
        DestroyWindow(d.edit as HWND);
        DestroyWindow(d.tab as HWND);
    }
    layout();
    switch(cur);
    unsafe { KillTimer(main_h(), SAVE_TIMER) };
    persist_session();
}

pub(super) fn close_all() {
    if OWNS_SESSION.get() && session_enabled() {
        unsafe { KillTimer(main_h(), SAVE_TIMER) };
        if persist_session() {
            unsafe { DestroyWindow(main_h()) };
            return;
        }
    }
    for i in 0..DOCS.with_borrow(Vec::len) {
        if modified(DOCS.with_borrow(|d| d[i].edit) as HWND) {
            switch(i);
            if !may_discard() {
                return;
            }
        }
    }
    unsafe { DestroyWindow(main_h()) };
}

pub(super) fn save(ask: bool) -> bool {
    let main = main_h();
    let mut d = doc();
    if d.big {
        read_only(); // its control holds no text: nothing may be written from it
        return false;
    }
    let picked = ask || d.path.is_none();
    if picked {
        let initial = d.path.as_ref().map_or(String::new(), |p| p.display().to_string());
        let Some(p) = save_file(main, &initial, "*.txt|*.txt|*.*|*.*|") else { return false };
        d.path = Some(p);
        d.disk = None;
    } else if let Some(p) = d.path.clone() {
        // the file may have changed on disk since it was opened or saved here
        if let Ok(on_disk) = std::fs::read(&p) {
            if d.disk.as_deref() != Some(on_disk.as_slice()) {
                match external_choice(main, &name(&d)) {
                    Choice::Cancel => return false,
                    Choice::Reload => {
                        let ok = reload(&mut d, on_disk);
                        if ok {
                            unsafe { KillTimer(main_h(), SAVE_TIMER) };
                            persist_session();
                        }
                        return ok;
                    }
                    Choice::Compare => {
                        if let Some((old, _)) = decode(&on_disk) {
                            let norm = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
                            compare_view(main, &name(&d), &norm(&old), &norm(&text(d.edit as HWND)));
                        } else {
                            info(main, &no_text(&name(&d)));
                        }
                        return false;
                    }
                    Choice::SaveAs => {
                        let initial = p.display().to_string();
                        let Some(np) = save_file(main, &initial, "*.txt|*.txt|*.*|*.*|") else { return false };
                        d.path = Some(np);
                        d.disk = None;
                    }
                }
            }
        }
    }
    let mut s = text(d.edit as HWND).replace("\r\n", "\n").replace('\r', "\n");
    if !d.lf {
        s = s.replace('\n', "\r\n");
    }
    let bytes = match encode(&s, d.enc) {
        Some(b) => b,
        None => {
            if !confirm(main, t!("Часть символов не помещается в кодировку ANSI. Сохранить в UTF-8?", "Some characters do not fit the ANSI code page. Save as UTF-8?", tw: "部分字元無法以 ANSI 編碼儲存。要改存為 UTF-8 嗎？", uk: "Частина символів не вміщується в кодування ANSI. Зберегти в UTF-8?", es: "Algunos caracteres no caben en la página de códigos ANSI. ¿Guardar como UTF-8?")) {
                return false;
            }
            d.enc = Enc::Utf8;
            s.into_bytes()
        }
    };
    let p = d.path.clone().unwrap();
    if let Err(e) = write_atomic(&p, &bytes) {
        info(main, &format!("{}: {e}", p.display()));
        return false;
    }
    d.disk = Some(bytes.into());
    (d.text_id, d.base_id) = (0, 0);
    let e = d.edit as HWND;
    DOCS.with_borrow_mut(|all| all[CUR.get()] = d);
    send(e, EM_SETMODIFY, 0, 0);
    titles();
    unsafe { KillTimer(main_h(), SAVE_TIMER) };
    super::look::soon(e); // the name may say another format now
    persist_session();
    true
}

fn no_text(name: &str) -> String {
    tf!("{}: это не текстовый файл", "{}: not a text file", tw: "{}: 這不是文字檔案", uk: "{}: це не текстовий файл", es: "{}: no es un archivo de texto", name)
}

/// The current tab is new and empty.
fn untouched() -> bool {
    let d = doc();
    d.path.is_none() && !modified(d.edit as HWND) && unsafe { GetWindowTextLengthW(d.edit as HWND) } == 0
}

/// Into the current tab when it is new and untouched, else into a new one.
pub(super) fn open(p: PathBuf) {
    let main = main_h();
    if let Some(i) = tab_of(&p) {
        return switch(i);
    }
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > MAX) {
        // an untouched new tab makes way
        let spare = untouched().then_some(CUR.get());
        if open_big(p) {
            if let Some(i) = spare {
                let shown = CUR.get();
                CUR.set(i);
                close_tab();
                switch(shown - 1);
            }
            persist_session();
        }
        return;
    }
    let bytes = match std::fs::read(&p) {
        Ok(b) => b,
        Err(e) => return info(main, &format!("{}: {e}", p.display())),
    };
    let Some((s, enc)) = decode(&bytes) else {
        if let Some(preview) = nul_preview(&bytes) {
            let file = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
            let title = tf!("Только чтение (␀ = NUL) - {file}", "Read-only preview (␀ = NUL) - {file}", tw: "唯讀預覽（␀ = NUL） - {file}", uk: "Лише читання (␀ = NUL) - {file}", es: "Vista previa de solo lectura (␀ = NUL) - {file}");
            return read_only_view(main, &title, &preview);
        }
        return info(main, &no_text(&p.display().to_string()));
    };
    if !untouched() {
        new_tab();
    }
    let e = edit();
    let lf = s.contains('\n') && !s.contains("\r\n");
    set_text(e, &s);
    send(e, EM_EMPTYUNDOBUFFER, 0, 0);
    send(e, EM_SETMODIFY, 0, 0);
    unsafe { KillTimer(main_h(), SAVE_TIMER) };
    DOCS.with_borrow_mut(|all| {
        let d = &mut all[CUR.get()];
        (d.path, d.enc, d.lf, d.disk, d.text_id, d.base_id) = (Some(p), enc, lf, Some(bytes.into()), 0, 0);
    });
    super::look::soon(e);
    titles();
    persist_session();
}


//! Mouse and keys of the big-file view, and copying.
use super::draw::scale;
use super::*;
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient};
use windows_sys::Win32::System::{
    DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
    Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
};

/// The most that is copied at once, in bytes of the file.
const COPY: u64 = 64 << 20;
const SCROLL_TIMER: usize = 1; // the mouse is held above or below the text

fn point(lp: LPARAM) -> (i32, i32) {
    (i32::from(lp as i16), i32::from((lp >> 16) as i16))
}

fn down(key: u16) -> bool {
    unsafe { GetKeyState(key.into()) < 0 }
}

impl View {
    pub(super) fn input(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let h = self.h();
        match msg {
            WM_GETDLGCODE => return Some((DLGC_WANTARROWS | DLGC_WANTCHARS) as LRESULT),
            WM_VSCROLL => self.bar(wp),
            WM_HSCROLL => {
                let (cx, step) = (client(h).0, px(40));
                self.side(match (wp & 0xffff) as i32 {
                    SB_LINELEFT => -step,
                    SB_LINERIGHT => step,
                    SB_PAGELEFT => -cx / 2,
                    SB_PAGERIGHT => cx / 2,
                    SB_THUMBTRACK => self.track(SB_HORZ) - self.left.get(),
                    _ => 0,
                });
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let turn = i64::from((wp >> 16) as i16);
                if msg == WM_MOUSEWHEEL && wp & 8 != 0 {
                    // Ctrl
                    super::super::actions::zoom(if turn > 0 { 10 } else { -10 });
                } else if msg == WM_MOUSEHWHEEL || down(VK_SHIFT) {
                    self.side(turn as i32 * if msg == WM_MOUSEHWHEEL { 1 } else { -1 } * px(80) / 120);
                } else {
                    self.by(-(turn * 3 / 120));
                }
            }
            WM_LBUTTONDOWN => {
                let at = self.hit(point(lp).0, point(lp).1);
                let from = self.sel.get().filter(|_| down(VK_SHIFT)).map_or(at, |s| s.0);
                self.sel.set(Some((from, at)));
                self.drag.set(true);
                unsafe {
                    SetFocus(h);
                    SetCapture(h);
                }
                self.moved();
            }
            WM_LBUTTONDBLCLK => {
                let at = self.hit(point(lp).0, point(lp).1);
                if let Some(r) = self.read(at.0, 1).first() {
                    let (a, b) = text::word(&text::units(&r.bytes, self.enc), at.1);
                    self.sel.set(Some(((at.0, a), (at.0, b))));
                    self.moved();
                }
            }
            WM_MOUSEMOVE if self.drag.get() => self.drag_to(point(lp)),
            WM_TIMER if wp == SCROLL_TIMER => {
                let mut p = POINT { x: 0, y: 0 };
                unsafe {
                    GetCursorPos(&mut p);
                    ScreenToClient(h, &mut p);
                }
                self.drag_to((p.x, p.y));
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED if self.drag.replace(false) => unsafe {
                KillTimer(h, SCROLL_TIMER);
                ReleaseCapture();
            },
            WM_KEYDOWN => return self.key(wp as u16).then_some(0),
            WM_COPY => self.copy(),
            _ => return None,
        }
        Some(0)
    }

    fn moved(&self) {
        unsafe { InvalidateRect(self.h(), std::ptr::null(), 0) };
        status_redraw();
    }

    fn drag_to(&self, (x, y): (i32, i32)) {
        if !self.drag.get() {
            return;
        }
        let high = client(self.h()).1;
        if y < 0 || y >= high {
            self.by(if y < 0 { -1 } else { 1 });
            unsafe { SetTimer(self.h(), SCROLL_TIMER, 40, None) };
        } else {
            unsafe { KillTimer(self.h(), SCROLL_TIMER) };
        }
        let at = self.hit(x, y.clamp(0, high - 1));
        if let Some((from, _)) = self.sel.get() {
            self.sel.set(Some((from, at)));
        }
        self.moved();
    }

    fn by(&self, rows: i64) {
        self.scroll_to(self.top.get().saturating_add_signed(rows));
    }

    fn side(&self, dx: i32) {
        let most = (self.wide.get() - client(self.h()).0 / 2).max(0);
        self.left.set((self.left.get() + dx).clamp(0, most));
        self.refresh();
    }

    fn track(&self, bar: i32) -> i32 {
        let mut i: SCROLLINFO = unsafe { std::mem::zeroed() };
        (i.cbSize, i.fMask) = (size_of::<SCROLLINFO>() as u32, SIF_TRACKPOS);
        unsafe { GetScrollInfo(self.h(), bar, &mut i) };
        i.nTrackPos
    }

    fn bar(&self, wp: WPARAM) {
        let page = self.page() as i64;
        match (wp & 0xffff) as i32 {
            SB_LINEUP => self.by(-1),
            SB_LINEDOWN => self.by(1),
            SB_PAGEUP => self.by(-page),
            SB_PAGEDOWN => self.by(page),
            SB_TOP => self.scroll_to(0),
            SB_BOTTOM => self.scroll_to(u64::MAX),
            SB_THUMBTRACK => self.scroll_to(self.track(SB_VERT).max(0) as u64 * scale(self.rows())),
            _ => {}
        }
    }

    fn key(&self, k: u16) -> bool {
        let (page, ctrl) = (self.page() as i64, down(VK_CONTROL));
        match k {
            VK_UP => self.by(-1),
            VK_DOWN => self.by(1),
            VK_PRIOR => self.by(-page),
            VK_NEXT => self.by(page),
            VK_LEFT => self.side(-px(40)),
            VK_RIGHT => self.side(px(40)),
            VK_HOME if ctrl => self.scroll_to(0),
            VK_END if ctrl => self.scroll_to(u64::MAX),
            VK_HOME => self.side(i32::MIN / 2),
            VK_END => self.side(self.wide.get()),
            VK_ESCAPE => {
                if !self.stop_search() {
                    self.sel.set(None);
                }
                self.want.set(None);
                self.moved();
            }
            VK_C | VK_INSERT if ctrl => self.copy(),
            _ => return false,
        }
        true
    }

    /// The selected text, with Windows line ends. Err: it is too much.
    pub(super) fn selected(&self) -> Result<Vec<u16>, ()> {
        let Some((a, b)) = self.sel.get().map(|(a, b)| (a.min(b), a.max(b))).filter(|(a, b)| a != b) else { return Ok(vec![]) };
        let (Some(from), Some(to)) = (self.byte(a), self.byte(b)) else { return Ok(vec![]) };
        if to.saturating_sub(from) > COPY {
            return Err(());
        }
        let mut out = vec![];
        for (n, row) in (a.0..=b.0).zip(self.read(a.0, (b.0 - a.0 + 1) as usize)) {
            if n > a.0 && row.first {
                out.extend([13, 10]);
            }
            let s = text::units(&row.bytes, self.enc);
            let start = if n == a.0 { a.1.min(s.len()) } else { 0 };
            let end = if n == b.0 { b.1.min(s.len()) } else { s.len() };
            out.extend(&s[start..end.max(start)]);
        }
        out.retain(|&c| c != 0);
        Ok(out)
    }

    fn copy(&self) {
        let Ok(mut s) = self.selected() else {
            return info(main_h(), t!("Выделено слишком много: за раз копируется до 64 МБ.", "Too much is selected: up to 64 MB is copied at once.", tw: "選取的內容過多：一次最多可複製 64 MB。", uk: "Виділено забагато: за раз копіюється до 64 МБ.", es: "Hay demasiado seleccionado: se copian hasta 64 MB de una vez."));
        };
        if s.is_empty() {
            return;
        }
        s.push(0);
        unsafe {
            let m = GlobalAlloc(GMEM_MOVEABLE, s.len() * 2);
            let to = GlobalLock(m).cast::<u16>();
            if to.is_null() {
                return;
            }
            std::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len());
            GlobalUnlock(m);
            let mut kept = false;
            if OpenClipboard(self.h()) != 0 {
                EmptyClipboard();
                kept = !SetClipboardData(13 /* CF_UNICODETEXT */, m).is_null();
                CloseClipboard();
            }
            if !kept {
                GlobalFree(m);
            }
        }
    }
}

//! What the program knows and does; the window (`wnd`) shows it.
//! Rule: no borrow of APP across a call that sends messages.
use crate::{
    clipboard,
    colour::{Format, Rgb, Tone},
    pick::{self, End},
    resident,
    store::{Settings, Store},
    toast, wnd,
};
use std::cell::{Cell, RefCell};
use winrust_common::{shortcuts as sc, t, tf};
use winrust_gui::gui::*;
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute};

/// The store's thread has answers (`Store::take`).
pub const WM_STORED: u32 = WM_APP + 1;
/// From a second start: wparam 0 shows the window, 1 picks.
pub const WM_START: u32 = WM_APP + 2;

pub struct App {
    pub colour: Rgb,
    /// The last colour that was picked, copied or chosen, and the one before it.
    done: Rgb,
    pub before: Rgb,
    pub tone: Tone,
    pub store: Store,
    /// The line at the bottom, and whether it is an error.
    pub status: (String, bool),
    pub stay: bool,
}

thread_local! {
    pub static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static MAIN: Cell<isize> = const { Cell::new(0) };
    static PICKING: Cell<bool> = const { Cell::new(false) };
}

pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with_borrow_mut(|a| a.as_mut().map(f))
}

pub fn main_h() -> HWND {
    MAIN.get() as HWND
}

pub fn start(h: HWND) {
    MAIN.set(h as isize);
    let to = h as isize;
    let store = Store::open(move || unsafe {
        PostMessageW(to as HWND, WM_STORED, 0, 0);
    });
    let colour = store.list.first().map_or(Rgb::from_hex(0x3366CC), |e| e.rgb);
    let before = store.list.get(1).map_or(crate::colour::WHITE, |e| e.rgb);
    APP.set(Some(App { colour, done: colour, before, tone: Tone::new(colour), store, status: (String::new(), false), stay: resident::on() }));
}

pub fn say(text: String, error: bool) {
    with(|a| a.status = (text, error));
    wnd::show_status();
}

/// Another colour, from anywhere. It joins the history only when the user does something with it (`keep`).
pub fn set(c: Rgb) {
    let changed = with(|a| {
        a.tone.follow(c);
        std::mem::replace(&mut a.colour, c) != c
    });
    if changed == Some(true) {
        wnd::show_colour();
    }
}

/// The colour now shown was used: it is the newest of the history.
pub fn keep() {
    let changed = with(|a| {
        let c = a.colour;
        if a.done != c {
            a.before = std::mem::replace(&mut a.done, c);
        }
        let newest = a.store.list.first().is_some_and(|e| e.rgb == c);
        if !newest {
            a.store.add(c);
        }
        !newest
    });
    if changed == Some(true) {
        wnd::show_history();
    }
    wnd::show_colour();
}

fn copied(text: &str) -> String {
    tf!("Скопировано: {text}", "Copied: {text}", ja: "コピーしました: {text}", pt: "Copiado: {text}", zh: "已复制：{text}", cs: "Zkopírováno: {text}", es: "Copiado: {text}", de: "Kopiert: {text}", fr: "Copié : {text}", tr: "Kopyalandı: {text}", tw: "已複製：{text}", ko: "복사됨: {text}", uk: "Скопійовано: {text}")
}

fn not_copied() -> String {
    t!("Не удалось скопировать: буфер обмена занят другой программой", "Could not copy: another program is using the clipboard", ja: "コピーできませんでした: 別のプログラムがクリップボードを使用中です", pt: "Não foi possível copiar: outro programa está usando a área de transferência", zh: "无法复制：剪贴板正被其他程序占用", es: "No se pudo copiar: otro programa está usando el portapapeles", de: "Kopieren fehlgeschlagen: Ein anderes Programm verwendet die Zwischenablage", fr: "Copie impossible : un autre programme utilise le presse-papiers", tr: "Kopyalanamadı: panoyu başka bir program kullanıyor", tw: "無法複製：剪貼簿正由其他程式使用", uk: "Не вдалося скопіювати: буфер обміну зайнятий іншою програмою").into()
}

/// Copies the shown colour in one format.
pub fn copy(f: Format) -> bool {
    let Some(text) = with(|a| f.text(a.colour)) else { return false };
    let ok = clipboard::set(main_h(), &text);
    keep();
    say(if ok { copied(&text) } else { not_copied() }, !ok);
    ok
}

pub fn format() -> Format {
    with(|a| a.store.settings.format).unwrap_or(Format::Hex)
}

/// A colour from the screen.
fn take(c: Rgb) -> bool {
    set(c);
    copy(format())
}

pub fn pick() {
    if PICKING.replace(true) {
        return; // the hotkey once more
    }
    let h = main_h();
    toast::close();
    let (shown, focus, front) = unsafe { (IsWindowVisible(h) != 0 && IsIconic(h) == 0, GetFocus(), GetForegroundWindow()) };
    if shown {
        // hidden at once: a fading window would be in the picture
        unsafe {
            let off = 1i32;
            DwmSetWindowAttribute(h, 3 /* DWMWA_TRANSITIONS_FORCEDISABLED */, (&off as *const i32).cast(), 4);
            ShowWindow(h, SW_HIDE);
            DwmFlush();
            DwmFlush();
        }
    }
    let Some(old) = with(|a| a.store.settings) else { return PICKING.set(false) };
    let mut zoom = old.zoom;
    let end = pick::run(&mut zoom, old.format, take);
    with(|a| a.store.set(Settings { zoom, ..a.store.settings }));
    PICKING.set(false);
    if let End::Failed = end {
        say(t!("Не удалось прочитать экран", "The screen could not be read", ja: "画面を読み取れませんでした", pt: "Não foi possível ler a tela", zh: "无法读取屏幕", es: "No se pudo leer la pantalla", de: "Der Bildschirm konnte nicht gelesen werden", fr: "Impossible de lire l’écran", tr: "Ekran okunamadı", tw: "無法讀取螢幕", uk: "Не вдалося прочитати екран").into(), true);
    }
    if shown {
        unsafe {
            ShowWindow(h, SW_SHOW);
            let on = 0i32; // minimising and closing animate again
            DwmSetWindowAttribute(h, 3, (&on as *const i32).cast(), 4);
            SetForegroundWindow(h);
            SetFocus(focus);
        }
        return;
    }
    unsafe { SetForegroundWindow(front) };
    let told = match end {
        End::Done(_, None) => false, // cancelled
        End::Done(at, colour) => note(colour, at),
        End::Failed => {
            let mut p = POINT { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut p) };
            note(None, (p.x, p.y))
        }
    };
    if !told {
        leave_if_done();
    }
}

/// The status line as a note on the screen.
fn note(colour: Option<Rgb>, at: (i32, i32)) -> bool {
    let (text, error) = with(|a| a.status.clone()).unwrap_or_default();
    toast::show(&text, colour.filter(|_| !error), at)
}

/// Shows the window, or brings it to the front.
pub fn show() {
    let h = main_h();
    if PICKING.get() {
        return;
    }
    unsafe {
        if IsWindowVisible(h) == 0 {
            winrust_gui::anim::open(h);
        }
        ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(h);
    }
}

/// Ends the program when nobody sees it and it need not wait for the hotkey.
pub fn leave_if_done() {
    let h = main_h();
    let stay = with(|a| a.stay).unwrap_or(false);
    if !stay && !PICKING.get() && !toast::open() && unsafe { IsWindowVisible(h) } == 0 {
        unsafe { DestroyWindow(h) };
    }
}

/// Registers the shared shortcut as it is now, and says when that does not work.
pub fn hotkey() {
    if !resident::register(main_h()) {
        let key = resident::shortcut().display();
        say(tf!("{key} уже занято другой программой: выберите другое сочетание", "{key} is taken by another program: choose another shortcut", ja: "{key} は別のプログラムが使用中です。別のショートカットを選んでください", pt: "{key} já é usado por outro programa: escolha outro atalho", zh: "{key} 已被其他程序占用，请选择其他快捷键", es: "{key} ya lo usa otro programa: elige otro atajo", de: "{key} wird von einem anderen Programm verwendet: Wählen Sie eine andere Tastenkombination", fr: "{key} est déjà utilisé par un autre programme : choisissez un autre raccourci", tr: "{key} başka bir program tarafından kullanılıyor: başka bir kısayol seçin", tw: "{key} 已由其他程式使用，請選擇其他快速鍵", uk: "{key} уже зайняте іншою програмою: виберіть інше сполучення"), true);
    }
}

pub fn set_stay(on: bool) {
    let ok = resident::set(on);
    with(|a| a.stay = resident::on());
    if !ok {
        say(t!("Не удалось изменить автозапуск", "The start with Windows could not be changed", ja: "自動起動の設定を変更できませんでした", pt: "Não foi possível alterar a inicialização com o Windows", zh: "无法更改开机启动设置", es: "No se pudo cambiar el inicio con Windows", de: "Der Start mit Windows konnte nicht geändert werden", fr: "Impossible de modifier le démarrage avec Windows", tr: "Windows ile başlatma değiştirilemedi", tw: "無法變更隨 Windows 啟動的設定", uk: "Не вдалося змінити запуск разом із Windows").into(), true);
    }
}

/// The shortcuts file changed.
pub fn shortcuts_changed() {
    sc::reload();
    hotkey();
    wnd::show_stay();
}

pub fn end() {
    resident::release(main_h());
    toast::close();
    if let Some(mut a) = APP.take() {
        a.store.close();
    }
}

//! The controls of the bar: two fields, the switches and the buttons; where they stand and which keys they take.
use super::engine::Opts;
use super::{Then, job};
use super::super::state::*;
use crate::{gui::*, richedit::*};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use winrust_common::t;

// far above the ids of the tabs, which count up from 200
const FIND: usize = 0xE000;
const CASE: usize = 0xE001;
const WORD: usize = 0xE002;
const REGEX: usize = 0xE003;
const PREV: usize = 0xE004;
const NEXT: usize = 0xE005;
const CLOSE: usize = 0xE006;
const WITH: usize = 0xE007;
const ONE: usize = 0xE008;
const ALL: usize = 0xE009;
const NOTE: usize = 0xE00A;
/// In the order Tab goes through them.
const ORDER: [usize; 10] = [FIND, WITH, CASE, WORD, REGEX, PREV, NEXT, ONE, ALL, CLOSE];
const HIGH: i32 = 36;
// styles of a STATIC
const SS_NOPREFIX: u32 = 0x80;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_ENDELLIPSIS: u32 = 0x4000;

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static REPLACING: Cell<bool> = const { Cell::new(false) };
    static OPTS: Cell<Opts> = const { Cell::new(Opts { case: false, word: false, regex: false }) };
}

fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(main_h(), id as i32) }
}

pub(in super::super) fn is_open() -> bool {
    OPEN.get()
}

pub(super) fn opts() -> Opts {
    OPTS.get()
}

pub(super) fn pattern() -> String {
    if item(FIND).is_null() { String::new() } else { text(item(FIND)) }
}

pub(super) fn replacement() -> String {
    if item(WITH).is_null() { String::new() } else { text(item(WITH)) }
}

/// false: there is no bar to say it in.
pub(super) fn note(s: &str) -> bool {
    if OPEN.get() && text(item(NOTE)) != s {
        set_text(item(NOTE), s);
    }
    OPEN.get()
}

fn make() {
    if !item(FIND).is_null() {
        return;
    }
    let h = main_h();
    let field = |id: usize| {
        let e = ctl(h, "EDIT", "", WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32, 0, id);
        send(e, EM_SETLIMITTEXT, 0x4000, 0);
        e
    };
    let button = |id: usize, label: &str| ctl(h, "BUTTON", label, WS_TABSTOP | BS_PUSHBUTTON as u32, 0, id);
    let cue = |e: HWND, s: &str| {
        send(e, EM_SETCUEBANNER, 1, w(s).as_ptr() as isize);
    };
    cue(field(FIND), t!("Найти", "Find", tw: "尋找", uk: "Знайти", es: "Buscar", ja: "検索", pt: "Localizar", zh: "查找", de: "Suchen", fr: "Rechercher", tr: "Bul", ko: "찾기"));
    cue(field(WITH), t!("Заменить на", "Replace with", tw: "取代為", uk: "Замінити на", es: "Reemplazar por", ja: "置換後の文字列", pt: "Substituir por", zh: "替换为", de: "Ersetzen durch", fr: "Remplacer par", tr: "Şununla değiştir", ko: "바꿀 내용"));
    let tips = [
        (button(CASE, "Aa"), t!("Учитывать регистр (Alt+C)", "Match case (Alt+C)", tw: "大小寫須相符 (Alt+C)", uk: "Враховувати регістр (Alt+C)", es: "Coincidir mayúsculas (Alt+C)", ja: "大文字と小文字を区別 (Alt+C)", pt: "Diferenciar maiúsculas (Alt+C)", zh: "区分大小写 (Alt+C)", de: "Groß-/Kleinschreibung (Alt+C)", fr: "Respecter la casse (Alt+C)", tr: "Büyük/küçük harf duyarlı (Alt+C)", ko: "대/소문자 구분 (Alt+C)")),
        (button(WORD, "“ab”"), t!("Только слово целиком (Alt+W)", "Whole word (Alt+W)", tw: "全字拼寫須相符 (Alt+W)", uk: "Лише ціле слово (Alt+W)", es: "Solo palabra completa (Alt+W)", ja: "単語単位 (Alt+W)", pt: "Palavra inteira (Alt+W)", zh: "全字匹配 (Alt+W)", de: "Nur ganzes Wort (Alt+W)", fr: "Mot entier (Alt+W)", tr: "Tam sözcük (Alt+W)", ko: "단어 단위로 (Alt+W)")),
        (button(REGEX, ".* Regex"), t!("Регулярное выражение (Alt+R). В замене: $1, ${имя}, \\n, \\t", "Regular expression (Alt+R). In the replacement: $1, ${name}, \\n, \\t", tw: "規則運算式 (Alt+R)。取代內容可用：$1、${name}、\\n、\\t", uk: "Регулярний вираз (Alt+R). У заміні: $1, ${name}, \\n, \\t", es: "Expresión regular (Alt+R). En el reemplazo: $1, ${name}, \\n, \\t", ja: "正規表現 (Alt+R)。置換では $1、${name}、\\n、\\t", pt: "Expressão regular (Alt+R). Na substituição: $1, ${name}, \\n, \\t", zh: "正则表达式 (Alt+R)。替换中可用：$1、${name}、\\n、\\t", de: "Regulärer Ausdruck (Alt+R). Im Ersatz: $1, ${name}, \\n, \\t", fr: "Expression régulière (Alt+R). Dans le remplacement : $1, ${name}, \\n, \\t", tr: "Düzenli ifade (Alt+R). Değiştirmede: $1, ${name}, \\n, \\t", ko: "정규식 (Alt+R). 바꿀 내용에서: $1, ${name}, \\n, \\t")),
        (button(PREV, "↑"), t!("Предыдущее (Shift+Enter)", "Previous (Shift+Enter)", tw: "上一個 (Shift+Enter)", uk: "Попереднє (Shift+Enter)", es: "Anterior (Shift+Enter)", ja: "前へ (Shift+Enter)", pt: "Anterior (Shift+Enter)", zh: "上一个 (Shift+Enter)", de: "Vorheriger (Umschalt+Enter)", fr: "Précédent (Maj+Entrée)", tr: "Önceki (Shift+Enter)", ko: "이전 (Shift+Enter)")),
        (button(NEXT, "↓"), t!("Следующее (Enter)", "Next (Enter)", tw: "下一個 (Enter)", uk: "Наступне (Enter)", es: "Siguiente (Enter)", ja: "次へ (Enter)", pt: "Próximo (Enter)", zh: "下一个 (Enter)", de: "Nächster (Enter)", fr: "Suivant (Entrée)", tr: "Sonraki (Enter)", ko: "다음 (Enter)")),
        (button(CLOSE, "×"), t!("Закрыть (Esc)", "Close (Esc)", tw: "關閉 (Esc)", uk: "Закрити (Esc)", es: "Cerrar (Esc)", ja: "閉じる (Esc)", pt: "Fechar (Esc)", zh: "关闭 (Esc)", de: "Schließen (Esc)", fr: "Fermer (Échap)", tr: "Kapat (Esc)", ko: "닫기 (Esc)")),
    ];
    button(ONE, t!("Заменить", "Replace", tw: "取代", uk: "Замінити", es: "Reemplazar", ja: "置換", pt: "Substituir", zh: "替换", de: "Ersetzen", fr: "Remplacer", tr: "Değiştir", ko: "바꾸기"));
    button(ALL, t!("Заменить все", "Replace all", tw: "全部取代", uk: "Замінити все", es: "Reemplazar todo", ja: "すべて置換", pt: "Substituir tudo", zh: "全部替换", de: "Alle ersetzen", fr: "Tout remplacer", tr: "Tümünü değiştir", ko: "모두 바꾸기"));
    ctl(h, "STATIC", "", SS_ENDELLIPSIS | SS_CENTERIMAGE | SS_NOPREFIX, 0, NOTE);
    for id in ORDER {
        unsafe { SetWindowSubclass(item(id), Some(keys), 6, id) };
    }
    tooltips(&tips);
    crate::theme::attach(h); // the new controls take the style
}

fn tooltips(tips: &[(HWND, &str)]) {
    let h = main_h();
    let tip = unsafe { CreateWindowExW(WS_EX_TOPMOST, w("tooltips_class32").as_ptr(), std::ptr::null(), WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0, 0, 0, h, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
    for (control, s) in tips {
        let mut s = w(s);
        let mut i: TTTOOLINFOW = unsafe { std::mem::zeroed() };
        i.cbSize = std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32;
        (i.uFlags, i.hwnd, i.uId, i.lpszText) = (TTF_IDISHWND | TTF_SUBCLASS, h, *control as usize, s.as_mut_ptr());
        send(tip, TTM_ADDTOOLW, 0, &i as *const _ as isize); // the text is copied
    }
}

/// Places the bar at `y` in a window `cx` wide; says how high it is.
pub(in super::super) fn arrange(y: i32, cx: i32) -> i32 {
    if item(FIND).is_null() {
        return 0;
    }
    let big = doc().big;
    let (shown, replacing) = (OPEN.get(), REPLACING.get() && !big);
    for id in ORDER.into_iter().chain([NOTE]) {
        let second = matches!(id, WITH | ONE | ALL);
        unsafe { ShowWindow(item(id), if shown && (!second || replacing) { SW_SHOWNA } else { SW_HIDE }) };
    }
    if !shown {
        return 0;
    }
    let (gap, high, top) = (px(4), px(26), y + px(5));
    let buttons = [(CASE, 34), (WORD, 40), (REGEX, 70), (PREV, 28), (NEXT, 28), (CLOSE, 28)];
    let taken: i32 = buttons.iter().map(|b| px(b.1) + gap).sum::<i32>() + px(8 + 8);
    let field = (cx - taken - px(150)).clamp(px(90), px(320));
    let mut x = px(8);
    place(item(FIND), x, top, field, high);
    x += field + gap;
    for (id, wide) in buttons {
        place(item(id), x, top, px(wide), high);
        x += px(wide) + gap;
    }
    place(item(NOTE), x + gap, top, cx - x - gap - px(8), high);
    if replacing {
        let top = top + px(HIGH - 3);
        place(item(WITH), px(8), top, field, high);
        place(item(ONE), px(8) + field + gap, top, px(108), high);
        place(item(ALL), px(8) + field + gap + px(108) + gap, top, px(130), high);
    }
    px(if replacing { HIGH * 2 - 1 } else { HIGH })
}

fn marks() {
    let o = OPTS.get();
    for (id, on) in [(CASE, o.case), (WORD, o.word), (REGEX, o.regex)] {
        unsafe {
            if on {
                SetPropW(item(id), w("wr-active").as_ptr(), 1 as HANDLE);
            } else {
                RemovePropW(item(id), w("wr-active").as_ptr());
            }
            InvalidateRect(item(id), std::ptr::null(), 0);
        }
    }
}

fn focus(id: usize) {
    unsafe { SetFocus(item(id)) };
    send(item(id), EM_SETSEL, 0, -1);
}

/// Ctrl+F (`replace` false) or Ctrl+H. A selection within one line is what is looked for.
pub(in super::super) fn open(replace: bool) {
    make();
    let e = edit();
    if !doc().big && unsafe { GetFocus() } == e {
        let (a, b) = super::selection(e);
        if b > a && b - a <= 200 {
            let mut s = vec![0u16; (b - a) as usize + 1];
            let n = send(e, EM_GETSELTEXT, 0, s.as_mut_ptr() as isize).max(0) as usize;
            let s = String::from_utf16_lossy(&s[..n.min(s.len())]);
            if !s.contains(['\r', '\n']) {
                set_text(item(FIND), &if OPTS.get().regex { regex::escape(&s) } else { s });
            }
        }
    }
    OPEN.set(true);
    REPLACING.set(replace && !doc().big);
    marks();
    layout();
    focus(FIND);
    job::typed();
}

pub(in super::super) fn close() {
    OPEN.set(false);
    job::no_recount();
    layout();
    unsafe { SetFocus(edit()) };
}

/// Is the caret in one of the fields (Ctrl+A is theirs then)?
pub(in super::super) fn owns_focus() -> bool {
    let f = unsafe { GetFocus() };
    !f.is_null() && (f == item(FIND) || f == item(WITH))
}

pub(in super::super) fn select_all_in_field() {
    send(unsafe { GetFocus() }, EM_SETSEL, 0, -1);
}

fn switch(id: usize) {
    let mut o = OPTS.get();
    match id {
        CASE => o.case = !o.case,
        WORD => o.word = !o.word,
        _ => o.regex = !o.regex,
    }
    OPTS.set(o);
    marks();
    job::typed();
}

fn press(id: usize) {
    match id {
        CASE | WORD | REGEX => switch(id),
        PREV => super::next(true),
        NEXT => super::next(false),
        CLOSE => close(),
        ONE => job::run(Then::Replace),
        ALL => job::run(Then::ReplaceAll),
        _ => {}
    }
}

/// WM_COMMAND of one of the controls; false: it is none of them.
pub(in super::super) fn notify(id: usize, code: u32) -> bool {
    if !(FIND..=NOTE).contains(&id) {
        return false;
    }
    if id == FIND && code == EN_CHANGE {
        job::typed();
    } else if code == BN_CLICKED && !matches!(id, FIND | WITH | NOTE) {
        press(id);
    }
    true
}

fn down(key: u16) -> bool {
    unsafe { GetKeyState(key.into()) < 0 }
}

/// Tab to the next control that is shown.
fn walk(from: usize, back: bool) {
    let n = ORDER.len();
    let mut i = ORDER.iter().position(|&x| x == from).unwrap_or(0);
    for _ in 0..n {
        i = (i + if back { n - 1 } else { 1 }) % n;
        if unsafe { IsWindowVisible(item(ORDER[i])) } != 0 {
            break;
        }
    }
    focus(ORDER[i]);
}

unsafe extern "system" fn keys(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, id: usize) -> LRESULT {
    let letter = |w: WPARAM| match (w as u8).to_ascii_lowercase() {
        b'c' => Some(CASE),
        b'w' => Some(WORD),
        b'r' => Some(REGEX),
        _ => None,
    };
    match msg {
        WM_KEYDOWN if wp as u16 == VK_ESCAPE => close(),
        WM_KEYDOWN if wp as u16 == VK_TAB => walk(id, down(VK_SHIFT)),
        WM_KEYDOWN if wp as u16 == VK_RETURN => {
            if down(VK_CONTROL) && down(VK_MENU) {
                press(ALL);
            } else if id == FIND {
                press(if down(VK_SHIFT) { PREV } else { NEXT });
            } else {
                press(if id == WITH { ONE } else { id });
            }
        }
        // Ctrl+Alt+Enter comes as a system key on some layouts
        WM_SYSKEYDOWN if wp as u16 == VK_RETURN && down(VK_CONTROL) => press(ALL),
        WM_SYSKEYDOWN if !down(VK_CONTROL) && letter(wp).is_some() => switch(letter(wp).unwrap_or(REGEX)),
        WM_SYSCHAR if letter(wp).is_some() => {}
        // their letters would beep
        WM_CHAR if matches!(wp, 9 | 10 | 13 | 27) => {}
        WM_GETDLGCODE => return unsafe { DefSubclassProc(h, msg, wp, lp) } | DLGC_WANTALLKEYS as LRESULT,
        _ => return unsafe { DefSubclassProc(h, msg, wp, lp) },
    }
    0
}

//! What the overlay shows of the codes: an outline on each, a number when there are several, and a card about one.
use super::*;
use super::content::{Content, shown};

pub(super) struct Card {
    pub(super) bar: Rect,
    pub(super) buttons: Vec<(Do, Rect)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Do {
    Open,
    Copy,
    Password,
    Name,
    Close,
}

struct Line {
    text: String,
    dim: bool,
    rows: usize, // at most
}

fn line(text: impl Into<String>, dim: bool, rows: usize) -> Line {
    Line { text: text.into(), dim, rows }
}

fn copy_word() -> &'static str {
    t!("Копир.", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", cs: "Kopírovat", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", ko: "복사", uk: "Копіювати")
}

/// What a button says after it copied; the buttons are wide enough for it from the start.
pub(super) fn copied_word() -> &'static str {
    t!("Скопировано", "Copied", ja: "コピー済み", pt: "Copiado", zh: "已复制", cs: "Zkopírováno", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано")
}

fn label(what: Do) -> &'static str {
    match what {
        Do::Open => t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开", cs: "Otevřít", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити"),
        Do::Copy => copy_word(),
        Do::Password => t!("Копир. пароль", "Copy password", ja: "パスワードをコピー", pt: "Copiar senha", zh: "复制密码", cs: "Kopírovat heslo", es: "Copiar clave", de: "Passwort kopieren", fr: "Copier le mot de passe", tr: "Parolayı kopyala", tw: "複製密碼", ko: "암호 복사", uk: "Копіювати пароль"),
        Do::Name => t!("Копир. имя", "Copy name", ja: "名前をコピー", pt: "Copiar nome", zh: "复制名称", cs: "Kopírovat název", es: "Copiar nombre", de: "Name kopieren", fr: "Copier le nom", tr: "Adı kopyala", tw: "複製名稱", ko: "이름 복사", uk: "Копіювати назву"),
        Do::Close => "\u{00D7}",
    }
}

/// The address as it is sent to the name servers, when the host has letters that may pass for others.
unsafe fn punycode(host: &str) -> Option<String> {
    if host.is_ascii() { return None; }
    let wide: Vec<u16> = host.encode_utf16().collect();
    let mut out = [0u16; 512];
    let n = windows_sys::Win32::Globalization::IdnToAscii(0, wide.as_ptr(), wide.len() as i32, out.as_mut_ptr(), out.len() as i32);
    (n > 0).then(|| String::from_utf16_lossy(&out[..n as usize]))
}

unsafe fn about(code: &Code) -> (&'static str, Vec<Line>, Vec<Do>) {
    match &code.content {
        Content::Link { url, host } => {
            let title = t!("QR · Ссылка", "QR · Link", ja: "QR · リンク", pt: "QR · Link", zh: "二维码 · 链接", cs: "QR · Odkaz", es: "QR · Enlace", de: "QR · Link", fr: "QR · Lien", tr: "QR · Bağlantı", tw: "QR · 連結", ko: "QR · 링크", uk: "QR · Посилання");
            // the whole host, however long: the end of it is what says whose it is
            let mut lines = vec![line(shown(host, 253), false, 6)];
            if let Some(ascii) = punycode(host) {
                lines.push(line(tf!("Буквы других алфавитов: {ascii}", "Letters of other alphabets: {ascii}", ja: "他の文字体系を含みます: {ascii}", pt: "Letras de outros alfabetos: {ascii}", zh: "含其他文字的字母：{ascii}", cs: "Písmena jiných abeced: {ascii}", es: "Letras de otros alfabetos: {ascii}", de: "Buchstaben anderer Alphabete: {ascii}", fr: "Lettres d’autres alphabets : {ascii}", tr: "Başka alfabelerden harfler: {ascii}", tw: "含其他文字的字母：{ascii}", ko: "다른 문자 체계의 글자: {ascii}", uk: "Літери інших абеток: {ascii}"), false, 4));
            }
            lines.push(line(shown(url, 300), true, 3));
            (title, lines, vec![Do::Open, Do::Copy])
        }
        Content::Wifi { name, password, security } => {
            let secured = if security.is_empty() && password.is_empty() {
                t!("Без пароля", "No password", ja: "パスワードなし", pt: "Sem senha", zh: "无密码", cs: "Bez hesla", es: "Sin contraseña", de: "Ohne Passwort", fr: "Sans mot de passe", tr: "Parolasız", tw: "無密碼", ko: "암호 없음", uk: "Без пароля").to_string()
            } else {
                shown(security, 24)
            };
            let mut does = if password.is_empty() { vec![] } else { vec![Do::Password] };
            does.push(Do::Name);
            ("QR · Wi-Fi", vec![line(shown(name, 64), false, 3), line(secured, true, 1)], does)
        }
        Content::Contact { name, phone, email } => {
            let title = t!("QR · Контакт", "QR · Contact", ja: "QR · 連絡先", pt: "QR · Contato", zh: "二维码 · 联系人", cs: "QR · Kontakt", es: "QR · Contacto", de: "QR · Kontakt", fr: "QR · Contact", tr: "QR · Kişi", tw: "QR · 聯絡人", ko: "QR · 연락처", uk: "QR · Контакт");
            let lines = [(name, false), (phone, true), (email, true)].into_iter().filter(|p| !p.0.is_empty()).map(|(v, dim)| line(shown(v, 120), dim, 2)).collect();
            (title, lines, vec![Do::Copy])
        }
        Content::Plain { odd_link } => {
            let title = t!("QR · Текст", "QR · Text", ja: "QR · テキスト", pt: "QR · Texto", zh: "二维码 · 文本", cs: "QR · Text", es: "QR · Texto", de: "QR · Text", fr: "QR · Texte", tr: "QR · Metin", tw: "QR · 文字", ko: "QR · 텍스트", uk: "QR · Текст");
            let mut lines = vec![line(shown(&code.text, 300), false, 6)];
            if *odd_link {
                lines.push(line(t!("Необычный адрес: открыть не предлагаем", "Unusual address: not offered to open", ja: "通常と異なるアドレスのため開きません", pt: "Endereço incomum: não será aberto", zh: "地址异常：不提供打开", cs: "Neobvyklá adresa: nenabízíme otevření", es: "Dirección rara: no se ofrece abrirla", de: "Ungewöhnliche Adresse: kein Öffnen", fr: "Adresse inhabituelle : ouverture non proposée", tr: "Olağandışı adres: açılmıyor", tw: "網址異常：不提供開啟", ko: "특이한 주소: 열지 않음", uk: "Незвична адреса: відкриття не пропонується"), true, 2));
            }
            (title, lines, vec![Do::Copy])
        }
    }
}

unsafe fn width_of(dc: HDC, s: &[u16]) -> i32 {
    let mut size: SIZE = zeroed();
    GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut size);
    size.cx
}

/// Breaks after characters, at a blank when there is one: an address has none, and none of it may run off the card.
fn wrap(text: &str, rows: usize, mut fits: impl FnMut(&[char]) -> bool) -> Vec<String> {
    let mut rest: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    while !rest.is_empty() && out.len() < rows {
        let mut n = 1;
        while n < rest.len() && fits(&rest[..n + 1]) { n += 1; }
        if n < rest.len() {
            if out.len() + 1 == rows {
                n = n.saturating_sub(1).max(1);
                out.push(rest[..n].iter().chain(['…'].iter()).collect());
                break;
            }
            if let Some(blank) = rest[..n].iter().rposition(|&c| c == ' ').filter(|&b| b >= n / 2) { n = blank + 1; }
        }
        out.push(rest.drain(..n).collect());
    }
    out
}

/// Right of the code, left of it, below, above; inside `screen` and off the bars. Else over the code.
fn place(code: Rect, size: (i32, i32), screen: Rect, avoid: &[Rect], gap: i32) -> Rect {
    let (w, h) = size;
    let at = |x: i32, y: i32| Rect { left: x, top: y, right: x + w, bottom: y + h }.moved_into(screen);
    let tries = [at(code.right + gap, code.top), at(code.left - gap - w, code.top), at(code.left, code.bottom + gap), at(code.left, code.top - gap - h)];
    tries.into_iter()
        .find(|r| !r.intersects(code) && !avoid.iter().any(|a| r.intersects(*a)))
        .or_else(|| tries.into_iter().find(|r| !avoid.iter().any(|a| r.intersects(*a))))
        .unwrap_or_else(|| at(code.left, code.bottom - h))
}

/// Moved inside, not cut.
trait Moved {
    fn moved_into(self, screen: Rect) -> Rect;
}

impl Moved for Rect {
    fn moved_into(self, s: Rect) -> Rect {
        let x = self.left.min(s.right - self.w()).max(s.left);
        let y = self.top.min(s.bottom - self.h()).max(s.top);
        self.offset(x - self.left, y - self.top)
    }
}

unsafe fn monitor(s: &St, code: Rect) -> Rect {
    let pt = POINT { x: (code.left + code.right) / 2 + s.vx, y: (code.top + code.bottom) / 2 + s.vy };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
        return Rect { left: 0, top: 0, right: s.w, bottom: s.h };
    }
    let r = info.rcMonitor;
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }.offset(-s.vx, -s.vy)
}

unsafe fn outline(dc: HDC, corners: [(i32, i32); 4], accent: u32, scale: f32) {
    let pts: Vec<POINT> = corners.iter().chain([&corners[0]]).map(|&(x, y)| POINT { x, y }).collect();
    // dark under the accent: seen on any picture
    for (width, colour) in [(6.0, rgb(0, 0, 0)), (3.0, accent)] {
        let pen = CreatePen(PS_SOLID, (width * scale).round() as i32, colour);
        let old = SelectObject(dc, pen);
        Polyline(dc, pts.as_ptr(), pts.len() as i32);
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}

unsafe fn text_at(dc: HDC, s: &str, mut r: RECT, colour: u32, format: u32) {
    SetTextColor(dc, colour);
    DrawTextW(dc, crate::wide(s).as_ptr(), -1, &mut r, format | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
}

unsafe fn draw_card(dc: HDC, s: &St, v: &View, bars: &[Rect]) -> Option<Card> {
    let code = v.codes.get(v.current)?;
    let px = |d: f32| (d * s.scale).round() as i32;
    let p = pal();
    let (title, lines, does) = about(code);
    let (pad, row, bh, gap) = (px(12.0), px(19.0), px(30.0), px(6.0));
    let old = SelectObject(dc, s.f_ui);
    let wide = |t: &str| width_of(dc, &t.encode_utf16().collect::<Vec<_>>());
    let buttons: Vec<(Do, i32)> = does.into_iter().map(|d| (d, wide(label(d)).max(if d == Do::Open { 0 } else { wide(copied_word()) }) + px(28.0))).collect();
    let row_of_buttons = buttons.iter().map(|b| b.1 + gap).sum::<i32>() - gap;
    let width = px(340.0).max(row_of_buttons + 2 * pad);
    let rows: Vec<(String, bool)> = lines.iter().flat_map(|l| {
        SelectObject(dc, if l.dim { s.f_dim } else { s.f_ui });
        wrap(&l.text, l.rows, |c| width_of(dc, &c.iter().collect::<String>().encode_utf16().collect::<Vec<_>>()) <= width - 2 * pad)
            .into_iter().map(move |t| (t, l.dim))
    }).collect();
    let height = pad + px(26.0) + rows.len() as i32 * row + gap + bh + pad;
    let bounds = code.bounds();
    let bar = place(bounds, (width, height), monitor(s, bounds), bars, px(14.0));
    draw_rrect(dc, bar, p.bg, Some(p.line), px(12.0));
    SetBkMode(dc, TRANSPARENT as i32);

    let head = RECT { left: bar.left + pad, top: bar.top + px(8.0), right: bar.right - pad, bottom: bar.top + px(8.0) + px(24.0) };
    SelectObject(dc, s.f_dim);
    let count = if v.codes.len() > 1 { format!("{title}   {} / {} · Tab", v.current + 1, v.codes.len()) } else { title.to_string() };
    text_at(dc, &count, head, p.accent, DT_LEFT);

    let mut y = head.bottom + px(2.0);
    for (t, dim) in &rows {
        SelectObject(dc, if *dim { s.f_dim } else { s.f_ui });
        text_at(dc, t, RECT { left: bar.left + pad, top: y, right: bar.right - pad, bottom: y + row }, if *dim { p.dim } else { p.text }, DT_LEFT);
        y += row;
    }
    y += gap;

    SelectObject(dc, s.f_ui);
    let mut x = bar.left + pad;
    let mut hits = Vec::new();
    for (i, (what, w)) in buttons.into_iter().enumerate() {
        let r = Rect { left: x, top: y, right: x + w, bottom: y + bh };
        let main = i == 0;
        let fill = if main { p.accent } else if v.hover == Some(i) { p.hover } else { p.active };
        draw_rrect(dc, r, fill, (v.hover == Some(i)).then_some(p.text), px(8.0));
        let word = v.said.filter(|said| said.0 == i).map_or(label(what), |said| said.1);
        text_at(dc, word, to_win_rect(r), if main { on_accent() } else { p.text }, DT_CENTER | DT_END_ELLIPSIS);
        hits.push((what, r));
        x = r.right + gap;
    }
    let close = Rect { left: bar.right - pad - px(22.0), top: head.top, right: bar.right - pad + px(2.0), bottom: head.bottom };
    text_at(dc, label(Do::Close), to_win_rect(close), p.dim, DT_CENTER);
    hits.push((Do::Close, close));
    SelectObject(dc, old);
    Some(Card { bar, buttons: hits })
}

/// Called from the overlay's paint, over the dimmed picture.
pub(in crate::clip) unsafe fn paint(dc: HDC, s: &St) {
    VIEW.with_borrow_mut(|v| {
        v.card = None;
        v.badges.clear();
        if s.video || s.drag.is_some() || s.active_stroke.is_some() || v.codes.is_empty() { return; }
        let p = pal();
        let px = |d: f32| (d * s.scale).round() as i32;
        for code in &v.codes {
            outline(dc, code.found.corners, p.accent, s.scale);
        }
        if v.codes.len() > 1 {
            SetBkMode(dc, TRANSPARENT as i32);
            let old = SelectObject(dc, s.f_ui);
            for (i, code) in v.codes.iter().enumerate() {
                let (x, y) = code.found.corners[0];
                let r = Rect { left: x - px(13.0), top: y - px(13.0), right: x + px(13.0), bottom: y + px(13.0) }
                    .moved_into(Rect { left: 0, top: 0, right: s.w, bottom: s.h });
                draw_rrect(dc, r, if i == v.current { p.accent } else { p.bg }, Some(p.accent), px(26.0));
                text_at(dc, &(i + 1).to_string(), to_win_rect(r), if i == v.current { on_accent() } else { p.text }, DT_CENTER);
                v.badges.push(r);
            }
            SelectObject(dc, old);
        }
        if v.closed { return; }
        let top = current_top_bar(s).bar;
        let bounds = Rect { left: 0, top: 0, right: s.w, bottom: s.h };
        let mut bars = vec![top];
        if let Some(sel) = s.sel.filter(|r| r.w() >= 12 && r.h() >= 12) {
            bars.push(ui::selection_layout(sel, bounds, top, s.video, !s.strokes.is_empty(), s.scale, &s.toolbar).bar);
        }
        v.card = draw_card(dc, s, v, &bars);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_wrap_and_the_last_row_says_there_is_more() {
        let fits = |c: &[char]| c.len() <= 4;
        assert_eq!(wrap("abcdefghij", 5, fits), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("ab cdef", 5, fits), ["ab ", "cdef"]);
        assert_eq!(wrap("abcdefghij", 2, fits), ["abcd", "efg…"]);
        assert!(wrap("", 3, fits).is_empty());
        assert_eq!(wrap("ab", 3, |_| false), ["a", "b"]);
    }

    #[test]
    fn the_card_stays_on_the_screen_and_off_the_code() {
        let screen = Rect { left: 0, top: 0, right: 1000, bottom: 600 };
        for code in [Rect { left: 10, top: 10, right: 210, bottom: 210 }, Rect { left: 780, top: 380, right: 990, bottom: 590 }, Rect { left: 400, top: 0, right: 600, bottom: 200 }] {
            let r = place(code, (340, 160), screen, &[], 14);
            assert!(!r.intersects(code), "{code:?}");
            assert_eq!(r.clamp_to(screen), r);
        }
        let all = place(screen, (340, 160), screen, &[], 14);
        assert_eq!(all.clamp_to(screen), all);
    }
}

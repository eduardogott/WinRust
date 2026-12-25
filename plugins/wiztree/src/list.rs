//! The "file types" view: a table of types and, one level in, the biggest files of the chosen one. The row under the pointer
//! is the chosen one, as a cell of the map is.
use crate::{dups, layout::{App, View, color}, paint::{Canvas, ONE}, texts::footer_text, types::{BIGGEST, Type, shown}};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
use winrust_common::{mft::{ROOT, human, path_of}, shortcuts::{Action, Shortcut, get}, style::pal, t, tf};

/// The views with a tab.
pub(crate) const TABS: [View; 4] = [View::Map, View::Types, View::Dups, View::Grew];

impl App {
    /// The tab of the view on screen.
    pub(crate) fn tab(&self) -> View { if self.view == View::Files { View::Types } else { self.view } }

    pub(crate) fn k(&self) -> f64 { self.dpi as f64 / 96.0 }

    /// The tabs at the right of the path bar (`TABS`). In a narrow window they leave some of it to the path.
    pub(crate) fn tabs(&self, w: i32) -> [RECT; TABS.len()] {
        let (k, top) = (self.k(), self.bars().0);
        let (wide, pad) = (((120.0 * k) as i32).min(w * 3 / 4 / TABS.len() as i32), (8.0 * k) as i32);
        std::array::from_fn(|n| (TABS.len() - n) as i32).map(|n| RECT { left: w - pad - n * wide, top: pad, right: w - pad - (n - 1) * wide, bottom: top - pad })
    }

    pub(crate) fn chosen(&self) -> Option<&Type> {
        self.tree.as_ref()?.types.iter().find(|t| t.ext == self.ext)
    }

    pub(crate) fn rows(&self) -> usize {
        match self.view {
            View::Map => 0,
            View::Types => self.tree.as_ref().map_or(0, |t| t.types.len()),
            View::Files => self.chosen().map_or(0, |t| t.files.len()),
            View::Dups => if dups::busy(self) { 0 } else { self.dups.lines.len() }, // only the progress is on screen
            View::Grew => self.grew.rows.len(),
        }
    }

    /// (y of the first row, height of a row, how many fit) for a window `h` high. The column titles take one row more, the
    /// buttons of a view another one.
    pub(crate) fn grid(&self, h: i32) -> (i32, i32, usize) {
        let (row, (top, bot)) = ((26.0 * self.k()) as i32, self.bars());
        let first = top + if matches!(self.view, View::Dups | View::Grew) { 2 * row } else { row };
        (first, row, ((h - first - bot) / row.max(1)).max(1) as usize)
    }

    pub(crate) fn row_at(&self, y: i32, h: i32) -> Option<usize> {
        let (first, row, fit) = self.grid(h);
        let n = usize::try_from((y - first).div_euclid(row.max(1))).ok().filter(|&n| n < fit)? + self.top;
        (n < self.rows()).then_some(n)
    }

    /// Scrolls so that the first row on screen is `top` (in range).
    pub(crate) fn scroll(&mut self, top: i64, h: i32) {
        self.top = top.clamp(0, self.rows().saturating_sub(self.grid(h).2) as i64) as usize;
    }

    /// Chooses the row `by` rows further, in range, and scrolls it into view.
    pub(crate) fn go(&mut self, by: i64, h: i32) {
        let last = self.rows() as i64 - 1;
        let row = (self.row as i64).saturating_add(by).clamp(0, last.max(0));
        self.row = row as usize;
        let fit = self.grid(h).2 as i64;
        self.scroll((self.top as i64).clamp(row - fit + 1, row), h);
    }

    pub(crate) fn show(&mut self, view: View) {
        if view == View::Files {
            let Some(ext) = self.tree.as_ref().and_then(|t| t.types.get(self.row)).map(|t| t.ext.clone()) else { return };
            (self.ext, self.back_to) = (ext, (self.row, self.top));
        }
        if let (View::Grew, Some(t)) = (view, &self.tree) { self.grew.renew(t); }
        let back = view == View::Types && self.view == View::Files;
        (self.row, self.top) = if back { self.back_to } else { (0, 0) };
        (self.view, self.hot) = (view, None);
    }

    /// The scroll bar's (track, thumb) in a window of w x h; None when every row fits.
    pub(crate) fn bar(&self, w: i32, h: i32) -> Option<(RECT, RECT)> {
        let ((first, row, fit), rows) = (self.grid(h), self.rows());
        if rows <= fit { return None; }
        let (len, wide) = (row * fit as i32, (10.0 * self.k()) as i32);
        let thumb = ((len as i64 * fit as i64 / rows as i64) as i32).max(row);
        let at = first + ((len - thumb) as i64 * self.top as i64 / (rows - fit) as i64) as i32;
        let track = RECT { left: w - wide, top: first, right: w, bottom: first + len };
        Some((track, RECT { top: at, bottom: at + thumb, ..track }))
    }

    /// The pointer at `y` drags the middle of the scroll bar.
    pub(crate) fn drag_to(&mut self, y: i32, w: i32, h: i32) {
        let Some((track, thumb)) = self.bar(w, h) else { return };
        let (room, half) = ((track.bottom - track.top - (thumb.bottom - thumb.top)).max(1), (thumb.bottom - thumb.top) / 2);
        let hidden = self.rows() - self.grid(h).2;
        self.scroll((y - half - track.top).clamp(0, room) as i64 * hidden as i64 / room as i64, h);
    }
}

/// `part` of `whole` as "12.3%".
fn percent(part: u64, whole: u64) -> String { format!("{:.1}%", if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 }) }

/// Left edges of the columns: extension, name, share, size, count; the last is where the count ends. Narrow windows lose the name first, then the bar.
fn columns(w: i32, k: f64) -> [i32; 6] {
    let at = |v: f64| (v * k) as i32;
    let (ext, right) = (at(36.0), w - at(20.0));
    let share = (right - at(390.0)).max(ext + at(90.0));
    let size = (right - at(190.0)).max(share);
    let count = (right - at(90.0)).max(size);
    [ext, (ext + at(150.0)).min(share), share, size, count, right.max(count)]
}

pub(crate) fn size_title() -> &'static str {
    t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір")
}

/// Draws the list in view. Returns the texts above and below it.
pub(crate) fn draw(a: &mut App, c: &Canvas) -> (String, String) {
    a.scroll(a.top as i64, c.h); // the window may have grown
    let Some(t) = &a.tree else { return Default::default() };
    let (k, p, (first, row, fit)) = (a.k(), pal(), a.grid(c.h));
    let (whole, gap, pad) = (t.size(ROOT), (8.0 * k) as i32, (12.0 * k) as i32);
    let col = columns(c.w, k);
    let line = |n: usize| (first + row * n as i32, first + row * (n as i32 + 1));
    let cell = |n: usize, x0: i32, x1: i32| RECT { left: x0, top: line(n).0, right: (x1 - gap).max(x0), bottom: line(n).1 };
    let title = |s: &str, x0: i32, x1: i32, fmt: u32| c.text(s, RECT { left: x0, top: first - row, right: (x1 - gap).max(x0), bottom: first }, p.dim, fmt);
    let right = (ONE & !DT_LEFT) | DT_RIGHT;
    let mark = |n: usize, name: &str| {
        let (y0, y1) = line(n);
        let s = (12.0 * k) as i32;
        c.fill(&RECT { left: pad, top: (y0 + y1 - s) / 2, right: pad + s, bottom: (y0 + y1 + s) / 2 }, color(name, false)); // as on the map
    };
    let back = |n: usize| if a.top + n == a.row { c.fill(&RECT { left: 0, top: line(n).0, right: c.w, bottom: line(n).1 }, p.hover) };
    let texts = if a.view == View::Types {
        title(t!("Тип", "Type", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", fr: "Type", tr: "Tür", tw: "類型", ko: "형식", uk: "Тип"), col[0], col[2], ONE);
        title(t!("Доля", "Share", ja: "割合", pt: "Parte", zh: "占比", es: "Parte", de: "Anteil", fr: "Part", tr: "Pay", tw: "佔比", ko: "비율", uk: "Частка"), col[2], col[3], ONE);
        title(size_title(), col[3], col[4], right);
        title(t!("Файлов", "Files", ja: "ファイル数", pt: "Arquivos", zh: "文件数", es: "Archivos", de: "Dateien", fr: "Fichiers", tr: "Dosya", tw: "檔案數", ko: "파일 수", uk: "Файлів"), col[4], col[5] + gap, right);
        let most = t.types.first().map_or(1, |t| t.bytes.max(1));
        for (n, ty) in t.types.iter().skip(a.top).take(fit).enumerate() {
            back(n);
            mark(n, &format!("x.{}", ty.ext));
            c.text(&shown(&ty.ext), cell(n, col[0], col[1]), p.text, ONE);
            c.text(&ty.label, cell(n, col[1], col[2]), p.dim, ONE);
            // the bar is relative to the biggest type, the number is the real share
            let (y0, y1, num) = (line(n).0, line(n).1, (60.0 * k) as i32);
            let len = (col[3] - gap - col[2] - num).max(0);
            let full = RECT { left: col[2], top: y0 + (row * 2) / 5, right: col[2] + len, bottom: y1 - (row * 2) / 5 };
            c.fill(&full, p.line);
            c.fill(&RECT { right: full.left + (len as f64 * ty.bytes as f64 / most as f64) as i32, ..full }, p.accent);
            c.text(&percent(ty.bytes, whole), cell(n, col[3] - num, col[3]), p.dim, right);
            c.text(&human(ty.bytes), cell(n, col[3], col[4]), p.text, right);
            c.text(&ty.count.to_string(), cell(n, col[4], col[5] + gap), p.dim, right);
        }
        (format!("{}:    {}    {}", a.drive, human(whole), tf!("типов: {}", "types: {}", ja: "種類: {}", pt: "tipos: {}", zh: "类型：{}", es: "tipos: {}", de: "Typen: {}", fr: "types\u{00A0}: {}", tr: "tür: {}", tw: "類型：{}", ko: "형식: {}", uk: "типів: {}", t.types.len())),
            footer_text(&a.status, None, || hint(get(Action::DiskUp), get(Action::DiskTypes))))
    } else {
        let ty = a.chosen();
        title(t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", ko: "파일", uk: "Файл"), col[0], col[4], ONE);
        title(size_title(), col[4], col[5] + gap, right);
        for (n, id) in ty.iter().flat_map(|t| &t.files).skip(a.top).take(fit).enumerate() {
            back(n);
            mark(n, &format!("x.{}", a.ext));
            c.text(&path_of(&t.recs, *id, a.drive).0, cell(n, col[0], col[4]), p.text, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS | DT_NOPREFIX);
            c.text(&human(t.size(*id)), cell(n, col[4], col[5] + gap), p.text, right);
        }
        let (bytes, count, listed) = ty.map_or((0, 0, 0), |t| (t.bytes, t.count, t.files.len()));
        let more = if count > listed { tf!("показаны самые большие: {}", "the biggest ones shown: {}", ja: "大きい順に {} 個を表示", pt: "mostrando os maiores: {}", zh: "显示最大的 {} 个", es: "se muestran los mayores: {}", de: "die größten: {}", fr: "les plus gros affichés\u{00A0}: {}", tr: "en büyükleri gösteriliyor: {}", tw: "顯示最大的 {} 個", ko: "가장 큰 {}개 표시", uk: "показано найбільші: {}", listed.min(BIGGEST)) } else { String::new() };
        let files = tf!("файлов: {}", "files: {}", ja: "ファイル数: {}", pt: "arquivos: {}", zh: "文件数：{}", es: "archivos: {}", de: "Dateien: {}", fr: "fichiers\u{00A0}: {}", tr: "dosya: {}", tw: "檔案數：{}", ko: "파일 수: {}", uk: "файлів: {}", count);
        let full = a.target().map(|id| path_of(&t.recs, id, a.drive).0);
        (format!("{}:    {}    {}    {files}    {more}", a.drive, shown(&a.ext), human(bytes)), footer_text(&a.status, None, || full.unwrap_or_default()))
    };
    if let Some((track, thumb)) = a.bar(c.w, c.h) { c.bar(&track, &thumb, k); }
    texts
}

fn hint(up: Shortcut, types: Shortcut) -> String {
    let mut s = t!("Щелчок или Enter: самые большие файлы этого типа", "Click or Enter: the biggest files of this type", ja: "クリックまたは Enter: この種類の大きいファイル", pt: "Clique ou Enter: os maiores arquivos deste tipo", zh: "单击或 Enter：此类型中最大的文件", es: "Clic o Enter: los archivos más grandes de este tipo", de: "Klick oder Enter: die größten Dateien dieses Typs", fr: "Clic ou Entrée\u{00A0}: les plus gros fichiers de ce type", tr: "Tık veya Enter: bu türün en büyük dosyaları", tw: "按一下或 Enter：此類型中最大的檔案", uk: "Клік або Enter: найбільші файли цього типу").to_string();
    for key in [up, types] {
        if !key.is_none() { s += &tf!("    {}: к карте", "    {}: back to the map", ja: "    {}: マップへ戻る", pt: "    {}: voltar ao mapa", zh: "    {}：返回地图", es: "    {}: volver al mapa", de: "    {}: zurück zur Karte", fr: "    {}\u{00A0}: retour à la carte", tr: "    {}: haritaya dön", tw: "    {}：返回地圖", uk: "    {}: до карти", key.display()); }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::build;
    use winrust_common::mft::Rec;

    fn app(types: u32) -> App {
        let recs = (0..types).map(|i| (100 + i, Rec { parent: ROOT, name: format!("f.e{i}"), dir: false, alloc: u64::from(1000 - i), logical: 0 })).collect();
        App { tree: Some(build(recs)), drive: 'X', cur: ROOT, dpi: 96, ..Default::default() }
    }

    #[test]
    fn rows_scroll_and_stay_in_range() {
        let (mut a, h) = (app(100), 44 + 26 + 10 * 26 + 30); // ten rows fit
        a.show(View::Types);
        assert_eq!((a.rows(), a.grid(h)), (100, (70, 26, 10)));
        assert_eq!((a.row_at(69, h), a.row_at(70, h), a.row_at(329, h), a.row_at(330, h)), (None, Some(0), Some(9), None));
        a.go(9, h);
        assert_eq!((a.row, a.top), (9, 0));
        a.go(1, h);
        assert_eq!((a.row, a.top), (10, 1));
        a.go(i64::MAX, h);
        assert_eq!((a.row, a.top), (99, 90));
        a.go(i64::MIN, h);
        assert_eq!((a.row, a.top), (0, 0));
        a.scroll(-5, h);
        assert_eq!(a.top, 0);
        let (track, thumb) = a.bar(500, h).unwrap();
        assert_eq!((track.top, track.bottom, thumb.top), (70, 330, 70));
        a.drag_to(5000, 500, h);
        assert_eq!((a.top, a.bar(500, h).unwrap().1.bottom), (90, 330));
        a.drag_to(-5000, 500, h);
        assert_eq!(a.top, 0);
        let mut few = app(3);
        few.show(View::Types);
        assert!(few.bar(500, h).is_none() && few.row_at(70 + 3 * 26, h).is_none());
        few.drag_to(200, 500, h);
        few.go(50, h);
        assert_eq!((few.row, few.top), (2, 0));
        let mut none = App { dpi: 96, view: View::Types, ..Default::default() };
        none.go(1, h);
        assert_eq!((none.row, none.top, none.rows()), (0, 0, 0));
    }

    #[test]
    fn going_into_a_type_and_back_keeps_the_place() {
        let mut a = app(100);
        a.show(View::Types);
        a.go(42, 1000);
        a.top = 33;
        a.show(View::Files);
        assert_eq!((a.view, a.ext.as_str(), a.rows(), a.target()), (View::Files, "e42", 1, Some(142)));
        a.back();
        assert_eq!((a.view, a.row, a.top, a.target()), (View::Types, 42, 33, None));
        a.back();
        assert_eq!((a.view, a.cur), (View::Map, ROOT));
    }

    #[test]
    fn shares_and_columns() {
        assert_eq!((percent(1, 8), percent(5, 0)), ("12.5%".into(), "0.0%".into()));
        for w in [200, 500, 1280, 4000] { assert!(columns(w, 1.0).windows(2).all(|c| c[0] <= c[1]), "{w}"); }
    }
}

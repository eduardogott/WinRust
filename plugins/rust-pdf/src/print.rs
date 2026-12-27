//! Printing: each page as a picture, as large as the paper allows and turned the way it fits.
use crate::busy::{self, Tell};
use crate::{paint, state::*};
use pdf_core::draw::once;
use winrust_common::t;
use winrust_gui::gui::*;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage},
    UI::Controls::Dialogs::*,
};

/// Finer than this no eye sees it, but the memory would.
const FINE: f32 = 300.0;

/// Where a page of this size goes on the paper, and whether it is turned.
fn fit(page: (f32, f32), paper: (i32, i32)) -> (RECT, bool) {
    let turned = (page.0 > page.1) != (paper.0 > paper.1) && (page.0 - page.1).abs() > 1.0;
    let (w, h) = if turned { (page.1, page.0) } else { page };
    let k = (paper.0 as f32 / w).min(paper.1 as f32 / h);
    let (w, h) = ((w * k) as i32, (h * k) as i32);
    let (x, y) = ((paper.0 - w) / 2, (paper.1 - h) / 2);
    (RECT { left: x, top: y, right: x + w, bottom: y + h }, turned)
}

pub fn print() {
    let Some((pages, chosen, sorting)) = with(|a| (a.doc.now(), a.chosen.clone(), a.sorting)) else { return };
    let some = sorting && !chosen.is_empty() && chosen.len() < pages.len();
    let mut pd: PRINTDLGW = unsafe { std::mem::zeroed() };
    pd.lStructSize = size_of::<PRINTDLGW>() as u32;
    pd.hwndOwner = main_h();
    pd.Flags = PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | if some { PD_SELECTION } else { PD_NOSELECTION };
    (pd.nMinPage, pd.nMaxPage) = (1, pages.len().min(u16::MAX as usize) as u16);
    (pd.nFromPage, pd.nToPage) = (1, pd.nMaxPage);
    if unsafe { PrintDlgW(&mut pd) } == 0 {
        return;
    }
    let which: Vec<usize> = match pd.Flags {
        f if f & PD_SELECTION != 0 => chosen.into_iter().collect(),
        f if f & PD_PAGENUMS != 0 => (pd.nFromPage.min(pd.nToPage).max(1) as usize - 1..pd.nFromPage.max(pd.nToPage) as usize).collect(),
        _ => (0..pages.len()).collect(),
    };
    let title = w(&text(main_h()));
    let dc = pd.hDC as isize; // only the thread uses it from here on
    busy::run(printing(), move |tell: &Tell<String>| unsafe {
        let dc = dc as HDC;
        let di = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: title.as_ptr(), ..std::mem::zeroed() };
        let mut good = StartDocW(dc, &di) > 0;
        let paper = (GetDeviceCaps(dc, HORZRES as i32), GetDeviceCaps(dc, VERTRES as i32));
        let dots = GetDeviceCaps(dc, LOGPIXELSX as i32).max(72) as f32;
        for (n, i) in which.iter().enumerate() {
            if !good || tell.stopped() {
                break;
            }
            tell.more(format!("{} {} / {}", printing(), n + 1, which.len()));
            let Some(s) = pages.get(*i) else { continue };
            let (to, turned) = fit(s.size(), paper);
            let mut s = s.clone();
            if turned {
                s.turn = s.turn.then(pdf_core::Turn::new(1));
            }
            let scale = (to.right - to.left) as f32 / s.size().0 * (FINE / dots).min(1.0);
            good = StartPage(dc) > 0;
            if let Some(i) = once(&s, scale) {
                paint::image(dc, &i, &to);
            }
            good &= EndPage(dc) > 0;
        }
        if tell.stopped() || !good { AbortDoc(dc) } else { EndDoc(dc) };
        DeleteDC(dc);
        good
    }, say, |good| say(if good { "" } else { t!("Не удалось напечатать", "Could not print", ja: "印刷できませんでした", pt: "Não foi possível imprimir", zh: "无法打印", es: "No se pudo imprimir", de: "Drucken nicht möglich", fr: "Impossible d’imprimer", tr: "Yazdırılamadı", tw: "無法列印", uk: "Не вдалося надрукувати", ko: "인쇄할 수 없습니다") }));
}

fn printing() -> &'static str {
    t!("Печать…", "Printing…", ja: "印刷しています…", pt: "Imprimindo…", zh: "正在打印…", es: "Imprimiendo…", de: "Wird gedruckt…", fr: "Impression…", tr: "Yazdırılıyor…", tw: "正在列印…", uk: "Друкується…", ko: "인쇄 중…")
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn pages_fit_the_paper() {
        let (r, t) = fit((595.0, 842.0), (5950, 8420));
        assert_eq!((r.left, r.top, r.right, r.bottom, t), (0, 0, 5950, 8420, false));
        let (r, t) = fit((200.0, 100.0), (1000, 2200));
        assert_eq!((r.left, r.top, r.right, r.bottom, t), (0, 100, 1000, 2100, true));
        assert!(!fit((100.0, 100.0), (10, 20)).1);
    }
}

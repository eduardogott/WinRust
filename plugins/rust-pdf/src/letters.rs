//! Letters as outlines, made by Windows: any script, and no font has to be in the file.
use pdf_core::BezPath;
use winrust_gui::gui::w;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::*;

/// Pixels for a point while Windows draws: fine enough for any size.
const FINE: f32 = 20.0;

/// `size` in points; `to` brings a point of the text, from its upper left corner, to its place. None: nothing to see.
pub fn outline(s: &str, size: f32, to: impl Fn(f32, f32) -> (f32, f32)) -> Option<BezPath> {
    let (mut at, mut kinds): (Vec<POINT>, Vec<u8>);
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let high = (size * FINE) as i32;
        let font = CreateFontW(-high, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_TT_ONLY_PRECIS as u32, 0, ANTIALIASED_QUALITY as u32, 0, w("Segoe UI").as_ptr());
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        BeginPath(dc);
        for (i, line) in s.lines().enumerate() {
            let line: Vec<u16> = line.replace('\t', "    ").encode_utf16().collect();
            TextOutW(dc, 0, i as i32 * high * 13 / 10, line.as_ptr(), line.len() as i32);
        }
        EndPath(dc);
        let n = GetPath(dc, std::ptr::null_mut(), std::ptr::null_mut(), 0).max(0);
        at = vec![POINT { x: 0, y: 0 }; n as usize];
        kinds = vec![0; n as usize];
        GetPath(dc, at.as_mut_ptr(), kinds.as_mut_ptr(), n);
        SelectObject(dc, old);
        DeleteObject(font);
        DeleteDC(dc);
    }
    let p: Vec<(f64, f64)> = at.iter().map(|p| { let q = to(p.x as f32 / FINE, p.y as f32 / FINE); (q.0 as f64, q.1 as f64) }).collect();
    path(&p, &kinds)
}

fn path(p: &[(f64, f64)], kinds: &[u8]) -> Option<BezPath> {
    let mut out = BezPath::new();
    let mut i = 0;
    while i < p.len() {
        let close = PT_CLOSEFIGURE as u8;
        let mut last = i;
        match (kinds[i] & !close) as u32 {
            PT_MOVETO => out.move_to(p[i]),
            _ if out.elements().is_empty() => return None,
            PT_BEZIERTO if i + 2 < p.len() => {
                out.curve_to(p[i], p[i + 1], p[i + 2]);
                last = i + 2;
            }
            _ => out.line_to(p[i]),
        }
        if kinds[last] & close != 0 {
            out.close_path();
        }
        i = last + 1;
    }
    (!out.elements().is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_windows_gives_becomes_a_path() {
        let close = PT_CLOSEFIGURE as u8;
        let kinds = [PT_MOVETO as u8, PT_LINETO as u8, PT_BEZIERTO as u8, PT_BEZIERTO as u8, PT_BEZIERTO as u8 | close, PT_MOVETO as u8, PT_LINETO as u8 | close];
        let p: Vec<(f64, f64)> = (0..7).map(|i| (i as f64, 0.0)).collect();
        assert_eq!(path(&p, &kinds).unwrap().elements().len(), 3 + 1 + 2 + 1);
        assert_eq!(path(&p[1..2], &kinds[1..2]), None);
        assert_eq!(path(&[], &[]), None);
    }
}

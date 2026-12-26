//! The tools: names, letters and icons. The icons are drawn by the same code as the strokes in a picture.
use super::brush;
use super::canvas::{Area, Canvas};
use super::layer::Layer;
use super::shapes::{self, Look, Shape};
use winrust_common::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { Select, Pencil, Brush, Eraser, Fill, Picker, Text, Shape(Shape) }

/// In the order of the bar, with the letter that picks each.
pub const TOOLS: [(Tool, u8); 12] = [
    (Tool::Select, b'S'),
    (Tool::Pencil, b'P'),
    (Tool::Brush, b'B'),
    (Tool::Eraser, b'E'),
    (Tool::Fill, b'F'),
    (Tool::Picker, b'I'),
    (Tool::Text, b'T'),
    (Tool::Shape(Shape::Line), b'L'),
    (Tool::Shape(Shape::Arrow), b'A'),
    (Tool::Shape(Shape::Rect), b'R'),
    (Tool::Shape(Shape::Round), b'U'),
    (Tool::Shape(Shape::Ellipse), b'O'),
];

impl Tool {
    /// Which of the remembered sizes it uses.
    pub fn slot(self) -> usize {
        match self {
            Tool::Eraser => 1,
            Tool::Shape(_) => 2,
            _ => 0,
        }
    }

    pub fn sized(self) -> bool {
        matches!(self, Tool::Brush | Tool::Eraser | Tool::Shape(_))
    }

    /// Has an outline and an inside.
    pub fn closed(self) -> bool {
        matches!(self, Tool::Shape(Shape::Rect | Shape::Round | Shape::Ellipse))
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Select => t!("Выделение", "Select", ja: "選択", pt: "Selecionar", zh: "选择", es: "Seleccionar", de: "Auswählen", fr: "Sélection", tr: "Seç", tw: "選取", uk: "Виділення", ko: "선택"),
            Tool::Pencil => t!("Карандаш", "Pencil", ja: "鉛筆", pt: "Lápis", zh: "铅笔", es: "Lápiz", de: "Stift", fr: "Crayon", tr: "Kalem", tw: "鉛筆", uk: "Олівець", ko: "연필"),
            Tool::Brush => t!("Кисть", "Brush", ja: "ブラシ", pt: "Pincel", zh: "画笔", es: "Pincel", de: "Pinsel", fr: "Pinceau", tr: "Fırça", tw: "筆刷", uk: "Пензель", ko: "브러시"),
            Tool::Eraser => t!("Ластик: рисует вторым цветом", "Eraser: paints with the second colour", ja: "消しゴム: 2 番目の色で塗ります", pt: "Borracha: pinta com a segunda cor", zh: "橡皮擦：用第二种颜色涂抹", es: "Borrador: pinta con el segundo color", de: "Radierer: malt mit der zweiten Farbe", fr: "Gomme : peint avec la seconde couleur", tr: "Silgi: ikinci renkle boyar", tw: "橡皮擦：以第二種色彩塗抹", uk: "Гумка: малює другим кольором", ko: "지우개: 두 번째 색으로 칠합니다"),
            Tool::Fill => t!("Заливка", "Fill", ja: "塗りつぶし", pt: "Preencher", zh: "填充", es: "Rellenar", de: "Füllen", fr: "Remplir", tr: "Doldur", tw: "填滿", uk: "Заливка", ko: "채우기"),
            Tool::Picker => t!("Пипетка (Alt в других инструментах)", "Pick a colour (Alt with other tools)", ja: "色の取得 (他のツールでは Alt)", pt: "Conta-gotas (Alt nas outras ferramentas)", zh: "取色器（其他工具中按 Alt）", es: "Cuentagotas (Alt con otras herramientas)", de: "Farbe aufnehmen (Alt bei anderen Werkzeugen)", fr: "Pipette (Alt avec les autres outils)", tr: "Renk seç (diğer araçlarda Alt)", tw: "色彩選擇器（使用其他工具時按 Alt）", uk: "Піпетка (Alt в інших інструментах)", ko: "색 선택 (다른 도구에서는 Alt)"),
            Tool::Text => t!("Текст", "Text", ja: "テキスト", pt: "Texto", zh: "文本", es: "Texto", de: "Text", fr: "Texte", tr: "Metin", tw: "文字", uk: "Текст", ko: "텍스트"),
            Tool::Shape(Shape::Line) => t!("Линия", "Line", ja: "直線", pt: "Linha", zh: "直线", es: "Línea", de: "Linie", fr: "Ligne", tr: "Çizgi", tw: "直線", uk: "Лінія", ko: "선"),
            Tool::Shape(Shape::Arrow) => t!("Стрелка", "Arrow", ja: "矢印", pt: "Seta", zh: "箭头", es: "Flecha", de: "Pfeil", fr: "Flèche", tr: "Ok", tw: "箭號", uk: "Стрілка", ko: "화살표"),
            Tool::Shape(Shape::Rect) => t!("Прямоугольник", "Rectangle", ja: "四角形", pt: "Retângulo", zh: "矩形", es: "Rectángulo", de: "Rechteck", fr: "Rectangle", tr: "Dikdörtgen", tw: "矩形", uk: "Прямокутник", ko: "직사각형"),
            Tool::Shape(Shape::Round) => t!("Скруглённый прямоугольник", "Rounded rectangle", ja: "角丸四角形", pt: "Retângulo arredondado", zh: "圆角矩形", es: "Rectángulo redondeado", de: "Abgerundetes Rechteck", fr: "Rectangle arrondi", tr: "Yuvarlatılmış dikdörtgen", tw: "圓角矩形", uk: "Закруглений прямокутник", ko: "모서리가 둥근 직사각형"),
            Tool::Shape(Shape::Ellipse) => t!("Эллипс", "Ellipse", ja: "楕円", pt: "Elipse", zh: "椭圆", es: "Elipse", de: "Ellipse", fr: "Ellipse", tr: "Elips", tw: "橢圓", uk: "Еліпс", ko: "타원"),
        }
    }

    /// The icon `side` pixels wide on `back`. None: no memory for it.
    pub fn icon(self, side: i32, back: u32, ink: u32, accent: u32) -> Option<Canvas> {
        let mut c = Canvas::new(side, side, back)?;
        let one = side as f32 / 20.0; // drawn on a sheet of 20 x 20
        let l = &mut Layer::default();
        let lines = |l: &mut Layer, c: &mut Canvas, colour: u32, wide: f32, at: &[(f32, f32)]| {
            for p in at.windows(2) {
                brush::line(l, c, (p[0].0 * one, p[0].1 * one), (p[1].0 * one, p[1].1 * one), wide * one, colour);
            }
        };
        let at = |v: f32| (v * one).round() as i32;
        match self {
            Tool::Select => {
                let (a, dash) = (Area::of((at(3.0), at(4.0)), (at(16.0), at(15.0))), at(2.0).max(1));
                let thick = at(1.2).max(1);
                for i in (0..a.w).step_by(2 * dash as usize) {
                    [a.y, a.bottom() - thick].into_iter().for_each(|y| l.set(&mut c, Area::new(a.x + i, y, dash, thick), ink));
                }
                for i in (0..a.h).step_by(2 * dash as usize) {
                    [a.x, a.right() - thick].into_iter().for_each(|x| l.set(&mut c, Area::new(x, a.y + i, thick, dash), ink));
                }
            }
            Tool::Pencil => {
                lines(l, &mut c, ink, 1.3, &[(3.5, 16.5), (4.5, 12.5), (13.5, 3.5), (16.5, 6.5), (7.5, 15.5), (3.5, 16.5)]);
                lines(l, &mut c, ink, 1.3, &[(11.5, 5.5), (14.5, 8.5)]);
            }
            Tool::Brush => {
                lines(l, &mut c, ink, 2.2, &[(16.5, 3.5), (9.5, 10.5)]);
                lines(l, &mut c, accent, 5.0, &[(6.8, 13.4), (5.8, 14.4)]);
                lines(l, &mut c, accent, 1.8, &[(5.0, 15.5), (3.0, 16.6)]);
            }
            Tool::Eraser => {
                lines(l, &mut c, ink, 1.3, &[(7.0, 16.0), (3.5, 12.5), (11.5, 4.5), (16.5, 9.5), (10.0, 16.0), (7.0, 16.0)]);
                lines(l, &mut c, ink, 1.3, &[(7.5, 8.5), (12.5, 13.5)]);
                lines(l, &mut c, ink, 1.3, &[(10.0, 16.0), (16.5, 16.0)]);
            }
            Tool::Fill => {
                lines(l, &mut c, ink, 1.3, &[(8.5, 3.0), (14.5, 9.0), (8.0, 15.5), (2.5, 10.0), (9.0, 3.5)]);
                lines(l, &mut c, ink, 1.3, &[(3.0, 10.0), (14.0, 9.5)]);
                lines(l, &mut c, accent, 2.6, &[(16.8, 12.5), (16.8, 15.0)]);
            }
            Tool::Picker => {
                lines(l, &mut c, ink, 1.3, &[(10.5, 6.5), (4.5, 12.5), (3.5, 16.5), (7.5, 15.5), (13.5, 9.5)]);
                lines(l, &mut c, ink, 1.6, &[(9.0, 5.0), (15.0, 11.0)]);
                lines(l, &mut c, accent, 4.0, &[(13.0, 7.0), (15.2, 4.8)]);
            }
            Tool::Text => {
                lines(l, &mut c, ink, 1.6, &[(4.5, 16.0), (10.0, 4.0), (15.5, 16.0)]);
                lines(l, &mut c, ink, 1.6, &[(6.7, 12.0), (13.3, 12.0)]);
            }
            Tool::Shape(s) => {
                let look = Look { line: Some(ink), fill: None, width: at(1.4).max(1) };
                let (a, b) = if matches!(s, Shape::Line | Shape::Arrow) { ((at(4.0), at(15.5)), (at(15.5), at(4.0))) } else { ((at(3.0), at(4.0)), (at(16.0), at(15.0))) };
                if s == Shape::Arrow {
                    lines(l, &mut c, ink, 1.4, &[(4.0, 16.0), (15.5, 4.5)]);
                    lines(l, &mut c, ink, 1.4, &[(9.5, 4.2), (15.8, 4.2), (15.8, 10.5)]);
                } else {
                    shapes::draw(l, &mut c, s, a, b, look);
                }
            }
        }
        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_its_own_letter_and_icon() {
        let mut letters: Vec<u8> = TOOLS.iter().map(|t| t.1).collect();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), TOOLS.len());
        for side in [16, 20, 40] {
            let icons: Vec<Canvas> = TOOLS.iter().map(|t| t.0.icon(side, 0xFFFF_FFFF, 0xFF00_0000, 0xFF00_00FF).unwrap()).collect();
            for (i, a) in icons.iter().enumerate() {
                assert!(a.px.iter().filter(|p| **p != 0xFFFF_FFFF).count() > side as usize, "{i}");
                assert!(icons[..i].iter().all(|b| a != b));
            }
        }
    }
}

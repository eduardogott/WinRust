//! A table as cells, for adding rows and columns.
use crate::lines::{Side, cells, columns};
use unicode_segmentation::UnicodeSegmentation;

pub struct Table { pub rows: Vec<Vec<String>>, pub sides: Vec<Side> }

/// Columns on the screen: wide letters (Chinese, Japanese, Korean) take two.
fn width(s: &str) -> usize {
    s.graphemes(true).map(|g| g.chars().next().map_or(0, |c| 1 + matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD) as usize)).sum()
}

impl Table {
    /// The second line is the one with the dashes.
    pub fn read(lines: &[&str]) -> Option<Table> {
        let sides = columns(lines.get(1)?.trim())?;
        let rows = lines.iter().enumerate().filter(|(i, _)| *i != 1).map(|(_, s)| {
            let mut r: Vec<String> = cells(s).into_iter().map(|(a, z)| s[a..z].to_string()).collect();
            r.resize(sides.len(), String::new());
            r
        }).collect();
        Some(Table { rows, sides })
    }

    /// The text, every line after `lead`, and where in it the cell `at` ends.
    pub fn write(&self, lead: &str, at: (usize, usize)) -> (String, usize) {
        let wide: Vec<usize> = (0..self.sides.len()).map(|c| self.rows.iter().map(|r| width(&r[c])).max().unwrap_or(0).clamp(3, 60)).collect();
        let (mut out, mut caret) = (String::new(), 0);
        for (i, r) in self.rows.iter().enumerate() {
            if i > 0 { out.push('\n') }
            out += lead;
            out.push('|');
            for (c, s) in r.iter().enumerate() {
                let gap = wide[c].saturating_sub(width(s));
                let left = match self.sides[c] { Side::Left => 0, Side::Right => gap, Side::Middle => gap / 2 };
                // an empty cell is written the same way whatever its side: its caret stands after one space
                let left = if s.is_empty() { 0 } else { left };
                out += " ";
                out += &" ".repeat(left);
                out += s;
                if (i, c) == at { caret = out.len() }
                out += &" ".repeat(gap - left);
                out += " |";
            }
            if i == 0 {
                out.push('\n');
                out += lead;
                out.push('|');
                for (c, n) in wide.iter().enumerate() {
                    let (l, r) = match self.sides[c] { Side::Left => (" ", " "), Side::Middle => (" :", ": "), Side::Right => (" ", ": ") };
                    let n = n - (l.len() + r.len() - 2);
                    out += &format!("{l}{}{r}|", "-".repeat(n));
                }
            }
        }
        (out, caret)
    }

    pub fn add_column(&mut self, at: usize) {
        self.sides.insert(at, Side::Left);
        self.rows.iter_mut().for_each(|r| r.insert(at, String::new()));
    }

    pub fn remove_column(&mut self, at: usize) {
        self.sides.remove(at);
        self.rows.iter_mut().for_each(|r| _ = r.remove(at));
    }
}

/// A new table and the place of its first cell.
pub fn empty(columns: usize, rows: usize) -> (String, usize) {
    Table { rows: vec![vec![String::new(); columns]; rows + 1], sides: vec![Side::Left; columns] }.write("", (0, 0))
}

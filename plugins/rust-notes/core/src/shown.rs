//! What a line looks like: its text without the marks, how each part is written, and which place of the text each letter stands for.
use crate::inline::{Span, What};

pub const STRONG: u16 = 1;
pub const EMPH: u16 = 2;
pub const STRIKE: u16 = 4;
pub const BRIGHT: u16 = 8;
pub const CODE: u16 = 16;
pub const LINK: u16 = 32;
/// Marks that are shown because the caret is in them, and tags.
pub const FAINT: u16 = 64;

#[derive(Clone, PartialEq, Debug)]
pub struct Run { pub from: u32, pub to: u32, pub look: u16 }

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Shown {
    /// UTF-16, as Windows measures it.
    pub text: Vec<u16>,
    /// The place in the text of every unit, and of the end.
    pub from: Vec<usize>,
    pub runs: Vec<Run>,
}

impl Shown {
    /// The unit that stands for a place; hidden places are where the next letter is.
    pub fn unit(&self, at: usize) -> u32 {
        self.from.partition_point(|f| *f < at).min(self.text.len()) as u32
    }

    pub fn place(&self, unit: u32) -> usize {
        self.from[(unit as usize).min(self.from.len() - 1)]
    }
}

fn look(w: &What) -> u16 {
    match w {
        What::Strong => STRONG, What::Emph => EMPH, What::Strike => STRIKE, What::Bright => BRIGHT, What::Code => CODE, What::Link(_) | What::Picture(_) => LINK, What::Escape => 0, What::Tag => FAINT,
    }
}

/// `s` stands at `at` in the text. `near`: the caret, or the part that is selected; marks it touches are shown.
pub fn show(s: &str, at: usize, spans: &[Span], near: Option<(usize, usize)>) -> Shown {
    let mut out = Shown { text: Vec::with_capacity(s.len()), from: Vec::with_capacity(s.len() + 1), runs: Vec::new() };
    let touched: Vec<bool> = spans.iter().map(|x| near.is_some_and(|(a, z)| a <= at + x.to && z >= at + x.from)).collect();
    // the spans are in order, so those that hold a place are found by looking a little ahead
    let (mut next, mut open): (usize, Vec<usize>) = (0, Vec::new());
    let mut run = Run { from: 0, to: 0, look: 0 };
    for (i, c) in s.char_indices() {
        while next < spans.len() && spans[next].from <= i {
            open.push(next);
            next += 1;
        }
        open.retain(|k| spans[*k].to > i);
        let (mut l, mut hidden) = (0, false);
        for &k in &open {
            let x = &spans[k];
            if i < x.inner.0 || i >= x.inner.1 {
                if touched[k] { l |= FAINT } else { hidden = true }
            } else {
                l |= look(&x.what);
            }
        }
        if hidden { continue }
        if l != run.look {
            if run.look != 0 { out.runs.push(run) }
            run = Run { from: out.text.len() as u32, to: 0, look: l };
        }
        let mut b = [0; 2];
        for u in c.encode_utf16(&mut b) {
            // a line cannot hold these; they would move what is after them
            out.text.push(if matches!(*u, 0x0B | 0x0C | 0x0D | 0x85 | 0x2028 | 0x2029) { 0x20 } else { *u });
            out.from.push(at + i);
        }
        run.to = out.text.len() as u32;
    }
    if run.look != 0 { out.runs.push(run) }
    out.from.push(at + s.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline::spans;

    fn of(s: &str, near: Option<(usize, usize)>) -> Shown {
        show(s, 100, &spans(s, &|_| None), near)
    }

    #[test]
    fn marks_are_hidden_until_the_caret_is_there() {
        let s = "a **b** `c`";
        let v = of(s, None);
        assert_eq!(String::from_utf16_lossy(&v.text), "a b c");
        assert_eq!(v.runs, [Run { from: 2, to: 3, look: STRONG }, Run { from: 4, to: 5, look: CODE }]);
        assert_eq!((v.unit(104), v.unit(105), v.unit(111)), (2, 3, 5));
        assert_eq!((v.place(2), v.place(3), v.place(5)), (104, 107, 111));
        let v = of(s, Some((105, 105)));
        assert_eq!(String::from_utf16_lossy(&v.text), "a **b** c");
        assert_eq!(v.runs[0], Run { from: 2, to: 4, look: FAINT });
        // right before and after it counts, too: else the caret could not go in
        assert_eq!(String::from_utf16_lossy(&of(s, Some((102, 102))).text), "a **b** c");
        assert_eq!(String::from_utf16_lossy(&of("[a](http://x)", None).text), "a");
    }

    #[test]
    fn letters_of_two_units_keep_their_place() {
        let v = of("😀x\u{2028}", None);
        assert_eq!(v.from, [100, 100, 104, 105, 108]);
        assert_eq!(v.text[3], 0x20);
        assert_eq!(of("", None).place(9), 100);
    }
}

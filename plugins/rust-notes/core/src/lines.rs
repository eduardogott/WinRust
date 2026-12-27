//! What each line of a Markdown text is: a heading, an item of a list, a line of code... A line of the text is a line on the screen.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Blank,
    Head(u8),
    /// The line of `===` or `---` below a heading.
    Under,
    Rule,
    /// The first and the last line of a block of code.
    Fence,
    Code,
    TableHead,
    /// `|---|---|`
    TableRule,
    TableRow,
    Html,
    /// The `---` block at the very start.
    Meta,
}

impl Kind {
    pub fn table(self) -> bool {
        matches!(self, Kind::TableHead | Kind::TableRule | Kind::TableRow)
    }

    /// Shown as it is, in letters of one width.
    pub fn plain(self) -> bool {
        matches!(self, Kind::Fence | Kind::Code | Kind::Html | Kind::Meta)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    None,
    Bullet,
    Number(u32),
    /// With `[ ]` or `[x]`, and where that box stands.
    Task(bool, usize),
}

/// All places are bytes of the whole text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Line {
    pub at: usize,
    /// Without the line end.
    pub end: usize,
    /// What is written, without the marks before it and those after a heading.
    pub body: usize,
    pub tail: usize,
    pub kind: Kind,
    pub quote: u8,
    /// How deep in lists; an item's further lines have the same.
    pub depth: u8,
    pub mark: Mark,
    /// Where the item's own mark (`-`, `1.`) begins.
    pub mark_at: usize,
    /// The first line of the table or the block of code.
    pub group: usize,
}

struct Fence { with: u8, count: usize, quote: u8, indent: usize, first: usize }

fn spaces(s: &str) -> (usize, usize) {
    // (columns, bytes)
    let mut cols = 0;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b' ' => cols += 1,
            b'\t' => cols += 4 - cols % 4,
            _ => return (cols, i),
        }
    }
    (cols, s.len())
}

/// Bytes that make up `cols` columns of the space at the start.
fn skip_cols(s: &str, cols: usize) -> usize {
    let mut c = 0;
    for (i, b) in s.bytes().enumerate() {
        if c >= cols || !matches!(b, b' ' | b'\t') {
            return i;
        }
        c += if b == b'\t' { 4 - c % 4 } else { 1 };
    }
    s.len()
}

/// The quote marks at the start, at most `most`: (how many, bytes).
fn quotes(s: &str, most: u8) -> (u8, usize) {
    let (mut n, mut at) = (0, 0);
    while n < most {
        let (cols, b) = spaces(&s[at..]);
        if cols > 3 || s.as_bytes().get(at + b) != Some(&b'>') {
            break;
        }
        at += b + 1;
        if s.as_bytes().get(at) == Some(&b' ') {
            at += 1;
        }
        n += 1;
    }
    (n, at)
}

fn rule(s: &str) -> bool {
    let t = s.trim();
    let Some(c) = t.bytes().next().filter(|c| b"-*_".contains(c)) else { return false };
    t.bytes().all(|b| b == c || b == b' ' || b == b'\t') && t.bytes().filter(|b| *b == c).count() >= 3
}

/// A list mark at the start: (mark, its bytes without the space after it).
fn marker(s: &str) -> Option<(Mark, usize)> {
    let b = s.as_bytes();
    let (m, n) = match b.first()? {
        b'-' | b'+' | b'*' => (Mark::Bullet, 1),
        b'0'..=b'9' => {
            let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 9 || !matches!(b.get(d), Some(b'.' | b')')) {
                return None;
            }
            (Mark::Number(s[..d].parse().ok()?), d + 1)
        }
        _ => return None,
    };
    matches!(b.get(n), None | Some(b' ' | b'\t')).then_some((m, n))
}

fn head(s: &str) -> Option<(u8, usize)> {
    let n = s.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&n) || !matches!(s.as_bytes().get(n), None | Some(b' ' | b'\t')) {
        return None;
    }
    Some((n as u8, n + spaces(&s[n..]).1))
}

fn fence(s: &str) -> Option<(u8, usize)> {
    let c = s.bytes().next().filter(|c| *c == b'`' || *c == b'~')?;
    let n = s.bytes().take_while(|b| *b == c).count();
    (n >= 3 && (c == b'~' || !s[n..].contains('`'))).then_some((c, n))
}

fn html(s: &str) -> bool {
    let Some(r) = s.strip_prefix('<') else { return false };
    if r.starts_with("!--") || r.starts_with('?') || r.starts_with("!D") {
        return true;
    }
    let r = r.strip_prefix('/').unwrap_or(r);
    let n = r.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'-').count();
    r.starts_with(|c: char| c.is_ascii_alphabetic()) && matches!(r.as_bytes().get(n), None | Some(b' ' | b'>' | b'/' | b'\t'))
}

/// Where the cells of a line of a table stand (without the space around them).
pub fn cells(s: &str) -> Vec<(usize, usize)> {
    let (mut out, mut from, mut code) = (Vec::new(), 0, false);
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'`' => code = !code,
            // even within code a bar divides, as GitHub has it; only `\|` does not
            b'|' => {
                out.push((from, i));
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push((from.min(s.len()), s.len()));
    // the bars at both ends are borders, not dividers
    if s.trim_start().starts_with('|') {
        out.remove(0);
    }
    if out.len() > 1 && out.last().is_some_and(|c| s[c.0..c.1].trim().is_empty()) && s.trim_end().ends_with('|') {
        out.pop();
    }
    out.iter().map(|&(a, z)| {
        let t = &s[a..z];
        let thin = [' ', '\t'];
        let left = a + (t.len() - t.trim_start_matches(thin).len());
        if left == z { let m = (a + 1).min(z); (m, m) } else { (left, a + t.trim_end_matches(thin).len()) }
    }).collect()
}

/// The line `|---|:--:|`: how each column stands.
pub fn columns(s: &str) -> Option<Vec<Side>> {
    if !s.contains('-') || !s.bytes().all(|b| b"|-: \t".contains(&b)) || !(s.contains('|') || s.trim().starts_with(':')) {
        return None;
    }
    cells(s).into_iter().map(|(a, z)| {
        let c = &s[a..z];
        let (l, r) = (c.starts_with(':'), c.len() > 1 && c.ends_with(':'));
        let mid = c.trim_matches(':');
        (!mid.is_empty() && mid.bytes().all(|b| b == b'-')).then_some(match (l, r) { (true, true) => Side::Middle, (false, true) => Side::Right, _ => Side::Left })
    }).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Left, Middle, Right }

/// The lines of a text whose line ends are all `\n`. There is always at least one.
pub fn scan(text: &str) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(text.len() / 40 + 1);
    let mut lists: Vec<usize> = Vec::new(); // the column where each open item's text begins
    let mut open: Option<Fence> = None;
    let mut raw = false; // in a block of HTML
    let mut table: Option<usize> = None;
    let mut meta = text.starts_with("---\n") && text.split('\n').skip(1).take(200).any(|l| l == "---" || l == "...");
    let mut at = 0;
    let mut i = 0;
    loop {
        let end = text[at..].find('\n').map_or(text.len(), |n| at + n);
        let s = &text[at..end];
        let mut l = Line { at, end, body: at, tail: end, kind: Kind::Text, quote: 0, depth: 0, mark: Mark::None, mark_at: at, group: i };
        let before = out.last().copied();
        if meta {
            l.kind = Kind::Meta;
            l.group = 0;
            meta = i == 0 || !(s == "---" || s == "...");
        } else if !in_fence(&mut open, s, &mut l) {
            let (n, q) = quotes(s, 100);
            l.quote = n;
            let s = &s[q..];
            let (cols, b) = spaces(s);
            let mut from = at + q + b;
            let mut rest = &s[b..];
            if before.is_some_and(|p| p.quote != n) {
                (raw, table) = (false, None);
                lists.clear();
            }
            if rest.is_empty() {
                l.kind = Kind::Blank;
                l.body = end;
                l.depth = lists.len() as u8;
                (raw, table) = (false, None);
            } else {
                let lazy = before.is_some_and(|p| p.kind == Kind::Text) && !lists.is_empty();
                let is_rule = rule(rest);
                let m = if is_rule || raw { None } else { marker(rest) };
                let mut left = cols;
                if m.is_some() || !lazy || is_rule || head(rest).is_some() || fence(rest).is_some() {
                    while lists.last().is_some_and(|c| *c > left) {
                        lists.pop();
                    }
                }
                let inner = lists.last().copied().unwrap_or(0);
                // four columns more than the text around it, after an empty line: code
                let code = left >= inner + 4 && m.is_none() && before.is_none_or(|p| matches!(p.kind, Kind::Blank | Kind::Code)) && table.is_none();
                if let Some((mark, n)) = m {
                    l.mark = mark;
                    l.mark_at = from;
                    let (sp, b) = spaces(&rest[n..]);
                    let sp = if b == rest.len() - n { 1 } else if sp > 4 { 1 } else { sp };
                    left += n + sp;
                    lists.push(left);
                    let skip = n + skip_cols(&rest[n..], sp);
                    from += skip;
                    rest = &rest[skip..];
                    if let Some(t) = ["[ ]", "[x]", "[X]"].iter().position(|t| rest.starts_with(t) && matches!(rest.as_bytes().get(3), None | Some(b' '))) {
                        l.mark = Mark::Task(t > 0, from);
                        let skip = 3 + (rest.len() > 3) as usize;
                        from += skip;
                        rest = &rest[skip..];
                    }
                    (raw, table) = (false, None);
                }
                l.depth = lists.len() as u8;
                l.body = from;
                if code {
                    l.kind = Kind::Code;
                    l.body = at + q + skip_cols(s, inner + 4);
                    l.group = before.filter(|p| p.kind == Kind::Code).map_or(i, |p| p.group);
                } else {
                    block(text, i, rest, before, &mut l, &mut open, &mut raw, &mut table);
                    if l.kind == Kind::Under {
                        // the line above is the heading
                        let level = if rest.starts_with('=') { 1 } else { 2 };
                        out[i - 1].kind = Kind::Head(level);
                    } else if is_rule && l.kind != Kind::Fence {
                        l.kind = Kind::Rule;
                        table = None;
                    }
                }
            }
        }
        out.push(l);
        i += 1;
        if end == text.len() {
            return out;
        }
        at = end + 1;
    }
}

/// A line while a block of code is open. False: the block ended before it, or there is none.
fn in_fence(open: &mut Option<Fence>, s: &str, l: &mut Line) -> bool {
    let Some(f) = open else { return false };
    let (n, q) = quotes(s, f.quote);
    if n < f.quote {
        *open = None;
        return false;
    }
    let r = &s[q..];
    let (cols, b) = spaces(r);
    l.quote = f.quote;
    l.group = f.first;
    let t = &r[b..];
    let c = t.bytes().take_while(|x| *x == f.with).count();
    if cols < f.indent + 4 && c >= f.count && t[c..].trim().is_empty() {
        l.kind = Kind::Fence;
        l.body = l.at + q + b;
        *open = None;
    } else {
        l.kind = Kind::Code;
        l.body = l.at + q + skip_cols(r, f.indent);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn block(text: &str, i: usize, rest: &str, before: Option<Line>, l: &mut Line, open: &mut Option<Fence>, raw: &mut bool, table: &mut Option<usize>) {
    if *raw {
        l.kind = Kind::Html;
        l.body = l.at;
        return;
    }
    let same = before.filter(|p| p.kind == Kind::Text && p.quote == l.quote && p.depth == l.depth && l.mark == Mark::None);
    if let Some(first) = *table {
        if !rule(rest) && head(rest).is_none() && fence(rest).is_none() && l.mark == Mark::None {
            l.kind = if i == first + 1 { Kind::TableRule } else { Kind::TableRow };
            l.group = first;
            return;
        }
        *table = None;
    }
    if same.is_some() && (rest.trim_end().bytes().all(|b| b == b'=') || rest.trim_end().bytes().all(|b| b == b'-')) {
        l.kind = Kind::Under;
    } else if let Some((n, skip)) = head(rest) {
        l.kind = Kind::Head(n);
        l.body += skip.min(rest.len());
        // `## Title ##`
        let t = text[l.body..l.end].trim_end();
        let cut = t.trim_end_matches('#');
        l.tail = l.body + if cut.is_empty() || cut.ends_with([' ', '\t']) { cut.trim_end().len() } else { t.len() };
    } else if let Some((with, count)) = fence(rest) {
        l.kind = Kind::Fence;
        let indent = spaces(&text[l.at..l.end][quotes(&text[l.at..l.end], 100).1..]).0;
        *open = Some(Fence { with, count, quote: l.quote, indent, first: i });
    } else if html(rest) && same.is_none() {
        l.kind = Kind::Html;
        *raw = true;
    } else if rest.contains('|') && l.end < text.len() {
        let next = text[l.end + 1..].split('\n').next().unwrap_or("");
        let next = &next[quotes(next, 100).1..];
        if columns(next.trim()).is_some_and(|c| c.len() == cells(rest).len()) {
            l.kind = Kind::TableHead;
            *table = Some(i);
        }
    }
}

/// The line that holds a place of the text.
pub fn line_at(lines: &[Line], at: usize) -> usize {
    lines.partition_point(|l| l.at <= at).max(1) - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<Kind> {
        scan(s).iter().map(|l| l.kind).collect()
    }

    fn bodies(s: &str) -> Vec<&str> {
        scan(s).iter().map(|l| &s[l.body..l.tail]).collect()
    }

    #[test]
    fn headings_rules_and_blank_lines() {
        assert_eq!(kinds("# A\n\ntext\n***\n#no\n####### no\nA\n===\nB\n--"), [Kind::Head(1), Kind::Blank, Kind::Text, Kind::Rule, Kind::Text, Kind::Text, Kind::Head(1), Kind::Under, Kind::Head(2), Kind::Under]);
        assert_eq!(bodies("## A b ##\n# c#\n#"), ["A b", "c#", ""]);
        assert_eq!(kinds(""), [Kind::Blank]);
        assert_eq!(kinds("a\n"), [Kind::Text, Kind::Blank]);
    }

    #[test]
    fn lists_know_how_deep_they_are() {
        let s = "- a\n  - b\n    more\n- [x] c\n10. d\n\n    in d\n\nend";
        let l = scan(s);
        assert_eq!(l.iter().map(|l| l.depth).collect::<Vec<_>>(), [1, 2, 2, 1, 1, 1, 1, 1, 0]);
        assert_eq!((l[0].mark, l[3].mark, l[4].mark), (Mark::Bullet, Mark::Task(true, 21), Mark::Number(10)));
        assert_eq!(bodies(s), ["a", "b", "more", "c", "d", "", "in d", "", "end"]);
        // a line right below an item belongs to it even without the space before it
        assert_eq!(scan("- a\nlazy")[1].depth, 1);
        assert_eq!(kinds("- a\n---"), [Kind::Text, Kind::Rule]);
        assert_eq!(kinds("-a\n1.a\n-"), [Kind::Text; 3]);
    }

    #[test]
    fn code_is_left_alone() {
        let s = "```rust\n# no\n\n- no\n```\n# yes";
        assert_eq!(kinds(s), [Kind::Fence, Kind::Code, Kind::Code, Kind::Code, Kind::Fence, Kind::Head(1)]);
        assert_eq!(scan(s)[3].group, 0);
        assert_eq!(kinds("a\n\n    code\n    more\nb"), [Kind::Text, Kind::Blank, Kind::Code, Kind::Code, Kind::Text]);
        assert_eq!(kinds("a\n    not code"), [Kind::Text, Kind::Text]);
        assert_eq!(kinds("- a\n  ```\n  x\n  ```\n- b"), [Kind::Text, Kind::Fence, Kind::Code, Kind::Fence, Kind::Text]);
        assert_eq!(bodies("  ```\n    x\n  ```")[1], "  x");
        // not closed: to the end; and a quote that ends takes its code with it
        assert_eq!(kinds("~~~\na"), [Kind::Fence, Kind::Code]);
        assert_eq!(kinds("> ```\n> a\nb"), [Kind::Fence, Kind::Code, Kind::Text]);
    }

    #[test]
    fn quotes_and_tables() {
        let l = scan("> a\n>> b\n> - c");
        assert_eq!(l.iter().map(|l| (l.quote, l.depth)).collect::<Vec<_>>(), [(1, 0), (2, 0), (1, 1)]);
        let s = "a | b\n--|:-:\n1 | 2\n| 3 | x\\|y |\n\nz";
        assert_eq!(kinds(s), [Kind::TableHead, Kind::TableRule, Kind::TableRow, Kind::TableRow, Kind::Blank, Kind::Text]);
        assert_eq!(columns("--|:-:|--:"), Some(vec![Side::Left, Side::Middle, Side::Right]));
        assert_eq!(cells("| 3 | x\\|y |").iter().map(|c| &"| 3 | x\\|y |"[c.0..c.1]).collect::<Vec<_>>(), ["3", "x\\|y"]);
        assert_eq!(cells("|  |a|").len(), 2);
        assert_eq!(kinds("a | b\n---"), [Kind::Head(2), Kind::Under]);
    }

    #[test]
    fn html_and_the_block_at_the_start() {
        assert_eq!(kinds("<div>\n# x\n\n# y"), [Kind::Html, Kind::Html, Kind::Blank, Kind::Head(1)]);
        assert_eq!(kinds("<http://a.b>"), [Kind::Text]);
        assert_eq!(kinds("---\ntitle: x\n---\na"), [Kind::Meta, Kind::Meta, Kind::Meta, Kind::Text]);
        assert_eq!(kinds("---\na"), [Kind::Rule, Kind::Text]);
    }

    #[test]
    fn every_place_lies_within_its_line_whatever_the_text() {
        let parts = ["#", " ", "-", "|", ">", "\n", "a", "`", "```", "\t", "1.", "[x]", "é", "---", "中", "\\", "<b", "*", "    "];
        let mut seed = 7u32;
        for _ in 0..4000 {
            let mut s = String::new();
            for _ in 0..24 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                s += parts[(seed >> 16) as usize % parts.len()];
            }
            let l = scan(&s);
            assert_eq!(l.len(), s.split('\n').count());
            for (l, t) in l.iter().zip(s.split('\n')) {
                assert_eq!(&s[l.at..l.end], t);
                assert!(l.at <= l.body && l.body <= l.tail && l.tail <= l.end, "{s:?} {l:?}");
                let _ = &s[l.body..l.tail];
                cells(&s[l.body..l.tail]).iter().for_each(|c| _ = &s[l.body..l.tail][c.0..c.1]);
            }
        }
    }
}

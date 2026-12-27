//! Bold, links, code and the like within one line. The rules are CommonMark's, but nothing goes on over a line end.

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Strong,
    Emph,
    Strike,
    Bright,
    Code,
    Link(String),
    Picture(String),
    /// `\*`
    Escape,
    /// A tag: shown as it is, but faint.
    Tag,
}

/// `from..to` with its marks; what is meant lies in `inner.0..inner.1`.
#[derive(Clone, PartialEq, Debug)]
pub struct Span { pub from: usize, pub to: usize, pub inner: (usize, usize), pub what: What }

struct Run { with: u8, at: usize, left: usize, right: usize, open: bool, close: bool }
struct Bracket { at: usize, picture: bool, runs: usize, live: bool }

fn before(s: &str, at: usize) -> char {
    s[..at].chars().next_back().unwrap_or(' ')
}

fn after(s: &str, at: usize) -> char {
    s[at..].chars().next().unwrap_or(' ')
}

fn punct(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace())
}

/// Addresses that stand in the text by themselves.
fn address(s: &str, at: usize) -> Option<usize> {
    let r = &s[at..];
    let known = ["https://", "http://", "www.", "mailto:"].iter().find(|p| r.get(..p.len()).is_some_and(|x| x.eq_ignore_ascii_case(p)))?;
    if before(s, at).is_alphanumeric() {
        return None;
    }
    let mut n = r.find(|c: char| c.is_whitespace() || c == '<' || c.is_control()).unwrap_or(r.len());
    // what ends a sentence is not a part of it, nor a bracket that was opened before it
    loop {
        let t = &r[..n];
        let c = t.chars().next_back()?;
        if "?!.,:;*_~'\"".contains(c) || (c == ')' && t.matches(')').count() > t.matches('(').count()) {
            n -= c.len_utf8();
        } else {
            break;
        }
    }
    (n > known.len()).then_some(at + n)
}

/// `(address "title")` after a link's text: (address, end).
fn target(s: &str, at: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let mut i = at + 1;
    let space = |mut i: usize| {
        while matches!(b.get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        i
    };
    i = space(i);
    let url;
    if b.get(i) == Some(&b'<') {
        let z = i + s[i..].find('>')?;
        url = s[i + 1..z].to_string();
        i = z + 1;
    } else {
        let (from, mut deep) = (i, 0);
        while let Some(c) = b.get(i) {
            match c {
                b'\\' if i + 1 < b.len() => i += 1,
                b'(' => deep += 1,
                b')' if deep == 0 => break,
                b')' => deep -= 1,
                b' ' | b'\t' => break,
                _ => {}
            }
            i += 1;
        }
        i = i.min(b.len());
        while !s.is_char_boundary(i) {
            i += 1;
        }
        url = unescape(&s[from..i]);
    }
    i = space(i);
    if let Some(q @ (b'"' | b'\'')) = b.get(i) {
        i += 1 + s[i + 1..].find(*q as char)? + 1;
        i = space(i);
    }
    (b.get(i) == Some(&b')')).then_some((url, i + 1))
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut c = s.chars().peekable();
    while let Some(x) = c.next() {
        if x == '\\' && c.peek().is_some_and(char::is_ascii_punctuation) { continue }
        out.push(x);
    }
    out
}

fn tag(s: &str, at: usize) -> Option<usize> {
    let r = &s[at + 1..];
    if r.starts_with("!--") {
        return r.find("-->").map(|n| at + 1 + n + 3);
    }
    let r2 = r.strip_prefix('/').unwrap_or(r);
    let n = r.find('>')?;
    (r2.starts_with(|c: char| c.is_ascii_alphabetic()) && !r[..n].contains('<')).then_some(at + n + 2)
}

/// `refs`: the address of `[name]: address` somewhere in the text.
pub fn spans(s: &str, refs: &dyn Fn(&str) -> Option<String>) -> Vec<Span> {
    let b = s.as_bytes();
    let (mut out, mut runs, mut brackets): (Vec<Span>, Vec<Run>, Vec<Bracket>) = Default::default();
    let mut i = 0;
    while i < b.len() {
        let whole = |to, inner, what| Span { from: i, to, inner, what };
        match b[i] {
            b'\\' if b.get(i + 1).is_some_and(u8::is_ascii_punctuation) => {
                out.push(whole(i + 2, (i + 1, i + 2), What::Escape));
                i += 2;
            }
            b'`' => {
                let n = b[i..].iter().take_while(|c| **c == b'`').count();
                let mut j = i + n;
                let end = loop {
                    let Some(k) = s[j..].find('`').map(|k| j + k) else { break None };
                    let m = b[k..].iter().take_while(|c| **c == b'`').count();
                    if m == n { break Some(k) }
                    j = k + m;
                };
                let Some(k) = end else { i += n; continue };
                out.push(whole(k + n, (i + n, k), What::Code));
                i = k + n;
            }
            b'<' => {
                let url = s[i..].find('>').map(|n| (&s[i + 1..i + n], i + n + 1)).filter(|(u, _)| !u.contains(char::is_whitespace) && (u.contains("://") || u.starts_with("mailto:") || (u.contains('@') && !u.contains(['=', '/']))));
                if let Some((u, to)) = url {
                    let full = if u.contains("://") || u.starts_with("mailto:") { u.to_string() } else { format!("mailto:{u}") };
                    out.push(whole(to, (i + 1, to - 1), What::Link(full)));
                    i = to;
                } else if let Some(to) = tag(s, i) {
                    out.push(whole(to, (i, to), What::Tag));
                    i = to;
                } else {
                    i += 1;
                }
            }
            b'!' if b.get(i + 1) == Some(&b'[') => {
                brackets.push(Bracket { at: i, picture: true, runs: runs.len(), live: true });
                i += 2;
            }
            b'[' => {
                brackets.push(Bracket { at: i, picture: false, runs: runs.len(), live: true });
                i += 1;
            }
            b']' => {
                i += 1;
                let Some(k) = brackets.pop() else { continue };
                if !k.live { continue }
                let inner = (k.at + 1 + k.picture as usize, i - 1);
                let hit = if b.get(i) == Some(&b'(') { target(s, i) } else { None };
                let hit = hit.or_else(|| {
                    // [text][name], [name][] and [name]
                    let named = (b.get(i) == Some(&b'[')).then(|| s[i..].find(']').map(|n| (&s[i + 1..i + n], i + n + 1))).flatten();
                    let (name, to) = named.map_or((&s[inner.0..inner.1], i), |(n, to)| (if n.is_empty() { &s[inner.0..inner.1] } else { n }, to));
                    refs(name).map(|u| (u, to))
                });
                let Some((url, to)) = hit else { continue };
                pairs(&mut runs, k.runs, &mut out);
                if !k.picture {
                    // no links within links
                    brackets.iter_mut().filter(|b| !b.picture).for_each(|b| b.live = false);
                }
                out.push(Span { from: k.at, to, inner, what: if k.picture { What::Picture(url) } else { What::Link(url) } });
                i = to;
            }
            c @ (b'*' | b'_' | b'~' | b'=') => {
                let n = b[i..].iter().take_while(|x| **x == c).count();
                let (p, a) = (before(s, i), after(s, i + n));
                let left = !a.is_whitespace() && (!punct(a) || p.is_whitespace() || punct(p));
                let right = !p.is_whitespace() && (!punct(p) || a.is_whitespace() || punct(a));
                let (open, close) = if c == b'_' { (left && (!right || punct(p)), right && (!left || punct(a))) } else { (left, right) };
                let fits = match c { b'~' | b'=' => n == 2, _ => true };
                if fits && (open || close) {
                    runs.push(Run { with: c, at: i, left: 0, right: n, open, close });
                }
                i += n;
            }
            b'h' | b'H' | b'w' | b'W' | b'm' | b'M' if address(s, i).is_some() && !brackets.iter().any(|k| k.live) => {
                let to = address(s, i).unwrap_or(i + 1);
                let u = &s[i..to];
                out.push(whole(to, (i, to), What::Link(if u.get(..4).is_some_and(|w| w.eq_ignore_ascii_case("www.")) { format!("http://{u}") } else { u.into() })));
                i = to;
            }
            _ => i += 1,
        }
    }
    pairs(&mut runs, 0, &mut out);
    out.sort_by_key(|s| (s.from, usize::MAX - s.to));
    out
}

/// CommonMark's way to find which `*` belong together, for the runs from `first` on. They are used up.
fn pairs(runs: &mut Vec<Run>, first: usize, out: &mut Vec<Span>) {
    let mut c = first;
    // where looking back for a run like this has already failed: without it a long line of marks takes minutes
    let mut floor = [[first; 12]; 4];
    while c < runs.len() {
        if !runs[c].close || runs[c].left == runs[c].right {
            c += 1;
            continue;
        }
        let size = |r: &Run| r.right - r.left;
        let with = runs[c].with;
        let low = &mut floor[b"*_~=".iter().position(|x| *x == with).unwrap_or(0)][size(&runs[c]) % 3 + 3 * runs[c].open as usize];
        let hit = (*low..c).rev().find(|&o| {
            let (a, z) = (&runs[o], &runs[c]);
            let odd = (a.close || z.open) && (size(a) + size(z)) % 3 == 0 && !(size(a) % 3 == 0 && size(z) % 3 == 0);
            a.with == with && a.open && size(a) > 0 && !(odd && b"*_".contains(&with))
        });
        let Some(o) = hit else { (*low, c) = (c, c + 1); continue };
        let two = size(&runs[o]) >= 2 && size(&runs[c]) >= 2;
        let n = 1 + two as usize;
        let what = match with { b'~' => What::Strike, b'=' => What::Bright, _ if two => What::Strong, _ => What::Emph };
        // the opening run is used from its right end, the closing one from its left
        let (a, z) = (runs[o].at + runs[o].right - n, runs[c].at + runs[c].left);
        out.push(Span { from: a, to: z + n, inner: (a + n, z), what });
        runs[o].right -= n;
        runs[c].left += n;
        // those between can no longer match
        runs[o + 1..c].iter_mut().for_each(|r| r.right = r.left);
        if size(&runs[c]) == 0 {
            c += 1;
        }
    }
    runs.truncate(first);
}

/// `[name]: address` as a line of its own.
pub fn reference(s: &str) -> Option<(String, String)> {
    let r = s.trim_start().strip_prefix('[')?;
    let (name, r) = r.split_once("]:")?;
    let u = r.split_whitespace().next()?;
    (!name.is_empty() && !name.starts_with('^')).then(|| (name.to_lowercase(), u.trim_matches(['<', '>']).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(s: &str) -> Vec<String> {
        spans(s, &|n| (n == "ref").then(|| "http://r".into())).into_iter().map(|x| {
            let t = &s[x.inner.0..x.inner.1];
            match x.what {
                What::Strong => format!("B({t})"), What::Emph => format!("I({t})"), What::Strike => format!("S({t})"), What::Bright => format!("H({t})"), What::Code => format!("C({t})"),
                What::Link(u) => format!("L({t})<{u}>"), What::Picture(u) => format!("P({t})<{u}>"), What::Escape => format!("\\{t}"), What::Tag => format!("T{t}"),
            }
        }).collect()
    }

    #[test]
    fn emphasis_follows_the_rules_of_commonmark() {
        assert_eq!(look("**a** *b* __c__ _d_"), ["B(a)", "I(b)", "B(c)", "I(d)"]);
        assert_eq!(look("***a***"), ["I(**a**)", "B(a)"]);
        assert_eq!(look("**a *b* c**"), ["B(a *b* c)", "I(b)"]);
        assert_eq!(look("snake_case_name 2 * 3 * 4 ** x"), [""; 0]);
        assert_eq!(look("**not closed"), [""; 0]);
        assert_eq!(look("*a **b*"), ["I(b)"]);
        assert_eq!(look("~~x~~ ==y== ~z~ a == b"), ["S(x)", "H(y)"]);
        assert_eq!(look("*é*中**文**"), ["I(é)", "B(文)"]);
    }

    #[test]
    fn code_and_escapes_come_first() {
        assert_eq!(look("`a*b*` ``c`d`` `x"), ["C(a*b*)", "C(c`d)"]);
        assert_eq!(look(r"\*a\* \q"), [r"\*", r"\*"]);
    }

    #[test]
    fn links_pictures_and_addresses() {
        assert_eq!(look("[a **b**](http://x/(y) \"t\")"), ["L(a **b**)<http://x/(y)>", "B(b)"]);
        assert_eq!(look("![alt](<a b.png>) [q][ref] [ref] [none]"), ["P(alt)<a b.png>", "L(q)<http://r>", "L(ref)<http://r>"]);
        assert_eq!(look("see https://a.b/c_d, (www.x.org) <me@x.org> <br>"), ["L(https://a.b/c_d)<https://a.b/c_d>", "L(www.x.org)<http://www.x.org>", "L(me@x.org)<mailto:me@x.org>", "T<br>"]);
        assert_eq!(look("[a [b](c) d](e)"), ["L(b)<c>"]);
        assert_eq!(look("*[a*](b)"), ["L(a*)<b>"]);
        assert_eq!(reference(" [Ab]: <http://x> 'y'"), Some(("ab".into(), "http://x".into())));
    }

    #[test]
    fn nothing_breaks_it() {
        let parts = ["*", "**", "_", "`", "[", "](", ")", "!", "\\", "<", ">", "a", "é", " ", "~~", "==", "http://", "\"", "中", "]"];
        let mut seed = 3u32;
        for _ in 0..20000 {
            let mut s = String::new();
            for _ in 0..14 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                s += parts[(seed >> 16) as usize % parts.len()];
            }
            for x in spans(&s, &|_| None) {
                assert!(x.from <= x.inner.0 && x.inner.0 <= x.inner.1 && x.inner.1 <= x.to, "{s:?} {x:?}");
                let _ = (&s[x.from..x.inner.0], &s[x.inner.0..x.inner.1], &s[x.inner.1..x.to]);
            }
        }
        // a line made to be slow
        let t = std::time::Instant::now();
        spans(&"*a_".repeat(20000), &|_| None);
        spans(&"[".repeat(60000), &|_| None);
        assert!(t.elapsed().as_secs() < 5);
    }
}

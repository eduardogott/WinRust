//! Lines of tables.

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

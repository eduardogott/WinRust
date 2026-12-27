//! Just enough XML for the few values that scanners tell. Prefixes of names are not looked at: every maker has others.

/// What stands between the tags of each `name`, tags and all.
pub fn parts<'a>(xml: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    let mut rest = xml;
    std::iter::from_fn(move || {
        loop {
            let (tag, after) = next_tag(rest)?;
            rest = after;
            if local(tag) != name || tag.starts_with(['/', '?', '!']) {
                continue;
            }
            if tag.ends_with('/') {
                return Some("");
            }
            let (mut inner, mut depth) = (after, 1);
            loop {
                let Some((t, a)) = next_tag(inner) else { return Some(after) };
                if local(t) == name && !t.ends_with('/') {
                    depth += if t.starts_with('/') { -1 } else { 1 };
                }
                if depth == 0 {
                    rest = a;
                    return Some(&after[..after.len() - inner.len() + inner.find('<').unwrap_or(0)]);
                }
                inner = a;
            }
        }
    })
}

/// The inside of the next tag, and what follows it.
fn next_tag(s: &str) -> Option<(&str, &str)> {
    let mut s = &s[s.find('<')? + 1..];
    while s.starts_with("!--") {
        s = &s[s.find("-->")? + 3..];
        s = &s[s.find('<')? + 1..];
    }
    let end = s.find('>')?;
    Some((&s[..end], &s[end + 1..]))
}

fn local(tag: &str) -> &str {
    let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
    name.rsplit(':').next().unwrap_or("")
}

/// The texts of all `name`, once each.
pub fn texts(xml: &str, name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in parts(xml, name).filter(|p| !p.contains('<')) {
        let t = p.trim().replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

pub fn text(xml: &str, name: &str) -> Option<String> {
    texts(xml, name).into_iter().next()
}

pub fn number(xml: &str, name: &str) -> Option<u32> {
    text(xml, name)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_found_whatever_the_prefix() {
        let x = "<?xml version='1.0'?><a:R xmlns:a='x'><!-- <b>9</b> --><s:b k='1'> 1 </s:b><b>2</b><b/><c><b>2</b>a &amp; b</c><Name>A &amp; B</Name></a:R>";
        assert_eq!(texts(x, "b"), ["1", "2"]);
        assert_eq!((number(x, "b"), text(x, "Name"), text(x, "no")), (Some(1), Some("A & B".into()), None));
        assert_eq!(parts("<p><p>in</p></p><p>two</p>", "p").collect::<Vec<_>>(), ["<p>in</p>", "two"]);
        for broken in ["", "<", "<b", "<b>1", "</b>", "<!--", "<b><b></b>"] {
            texts(broken, "b");
        }
    }
}

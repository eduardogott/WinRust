//! Tags and character references of XML and HTML.

/// `&amp;`, `&#65;`, `&#x41;` and the common named ones; what is not one stays as written.
pub(super) fn entities(s: &str, out: &mut String) {
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // the longest reference read is short: no search to the end of the file for its `;`
        let decoded = rest.bytes().take(12).position(|b| b == b';').and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "mdash" => '\u{2014}',
                "ndash" => '\u{2013}',
                "hellip" => '\u{2026}',
                "laquo" => '\u{ab}',
                "raquo" => '\u{bb}',
                "rsquo" => '\u{2019}',
                "lsquo" => '\u{2018}',
                "ldquo" => '\u{201c}',
                "rdquo" => '\u{201d}',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let n = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16),
                        None => number.parse(),
                    };
                    char::from_u32(n.ok()?)?
                }
            };
            Some((c, end + 1))
        });
        let (c, used) = decoded.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[used..];
    }
    out.push_str(rest);
}

/// Office and OpenDocument XML. Tags go (Word splits one word across several of them); the end of a paragraph or cell
/// becomes a line break.
pub(super) fn xml(xml: &str, out: &mut String) {
    for (i, piece) in xml.split('<').enumerate() {
        let (tag, text) = if i == 0 { ("", piece) } else { piece.split_once('>').unwrap_or((piece, "")) };
        if matches!(tag, "/w:p" | "/a:p" | "/si" | "w:tab/" | "w:br/" | "/text:p" | "/text:h" | "text:tab/" | "text:line-break/") {
            out.push('\n');
        } else if tag.starts_with("text:s/") || tag.starts_with("text:s ") {
            out.push(' ');
        }
        entities(text, out);
    }
}

/// An HTML page without its tags, scripts and styles.
pub(super) fn html(page: &str) -> String {
    let mut out = String::new();
    let mut rest = page;
    while let Some(i) = rest.find('<') {
        entities(&rest[..i], &mut out);
        rest = &rest[i + 1..];
        if let Some(comment) = rest.strip_prefix("!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        // `a < b` is text
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            out.push('<');
            continue;
        }
        let Some(end) = rest.find('>') else { return out };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let name: String = tag.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).take(12).map(|c| c.to_ascii_lowercase()).collect();
        if matches!(name.as_str(), "script" | "style") && !tag.starts_with('/') && !tag.ends_with('/') {
            let close = format!("</{name}");
            let at = rest.as_bytes().windows(close.len()).position(|w| w.eq_ignore_ascii_case(close.as_bytes()));
            rest = at.map_or("", |at| &rest[at..]);
        } else if matches!(name.as_str(), "p" | "br" | "div" | "li" | "tr" | "title" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "table" | "ul" | "ol" | "body" | "head") {
            out.push('\n');
        } else if matches!(name.as_str(), "td" | "th") {
            out.push(' ');
        }
    }
    entities(rest, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references() {
        let mut out = String::new();
        entities("a &amp; b &#65;&#x42; &nope; & &#99999999; &amp;lt; &", &mut out);
        assert_eq!(out, "a & b AB &nope; & &#99999999; &lt; &");
    }

    #[test]
    fn a_page_without_its_tags() {
        let page = "<!DOCTYPE html><style>p{}</style><!-- <p>no</p> --><P class='x'>He<b>llo</b> &lt;world&gt;</p><script>var hidden = '<p>';</SCRIPT><td>a</td><td>b</td> 1 < 2 <unclosed";
        let text = html(page);
        assert_eq!(text.split_whitespace().collect::<Vec<_>>(), ["Hello", "<world>", "a", "b", "1", "<", "2"]);
        assert_eq!(html("<script>never closed"), "");
        assert_eq!(html("x <é> y"), "x <é> y");
    }
}

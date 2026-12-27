//! Markdown as HTML: for the clipboard and for a file of its own.
use pulldown_cmark::{Event, Options, Parser, Tag, html};

/// What the window shows. Line ends within a paragraph stay, as they do there.
pub fn part(text: &str) -> String {
    let all = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut out = String::with_capacity(text.len() * 3 / 2);
    let safe = |u: &str| {
        let u: String = u.chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect::<String>().to_lowercase();
        !(u.starts_with("javascript:") || u.starts_with("vbscript:") || (u.starts_with("data:") && !u.starts_with("data:image/")))
    };
    let events = Parser::new_ext(text, all).map(|e| match e {
        Event::SoftBreak => Event::HardBreak,
        Event::Start(Tag::Link { link_type, dest_url, title, id }) => Event::Start(Tag::Link { link_type, dest_url: if safe(&dest_url) { dest_url } else { "".into() }, title, id }),
        // tags in the text are text: a page made from a file of somebody else must not run anything
        Event::Html(s) | Event::InlineHtml(s) => if harmless(&s) { Event::Html(s) } else { Event::Text(s) },
        e => e,
    });
    html::push_html(&mut out, bright(events).into_iter());
    out
}

/// `<br>`, `<sub>`, `</kbd>`...: only a name that cannot do anything, without attributes.
fn harmless(s: &str) -> bool {
    let t = s.trim().trim_start_matches('<').trim_start_matches('/').trim_end_matches('>').trim_end_matches('/').trim().to_ascii_lowercase();
    ["br", "sub", "sup", "kbd", "u", "b", "i", "s", "em", "strong", "mark", "small", "del", "ins", "details", "summary", "hr"].contains(&t.as_str())
}

/// `==text==`, which the parser does not know, within one piece of text.
fn bright<'a>(events: impl Iterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    let mut code = false;
    let mut out = Vec::new();
    for e in events {
        match &e {
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::End(pulldown_cmark::TagEnd::CodeBlock) => code = false,
            Event::Text(t) if !code && t.contains("==") => {
                let mut rest: &str = t;
                while let Some((a, z)) = rest.find("==").and_then(|a| rest[a + 2..].find("==").filter(|n| *n > 0).map(|n| (a, a + 2 + n))) {
                    out.push(Event::Text(rest[..a].to_string().into()));
                    out.push(Event::Html("<mark>".into()));
                    out.push(Event::Text(rest[a + 2..z].to_string().into()));
                    out.push(Event::Html("</mark>".into()));
                    rest = &rest[z + 2..];
                }
                out.push(Event::Text(rest.to_string().into()));
                continue;
            }
            _ => {}
        }
        out.push(e);
    }
    out
}

const STYLE: &str = "body{max-width:46em;margin:2em auto;padding:0 1em;font:16px/1.6 'Segoe UI',system-ui,sans-serif;color:#1b1b1b;background:#fff}\
h1,h2,h3,h4,h5,h6{line-height:1.25;margin:1.4em 0 .5em}img{max-width:100%}a{color:#0a63c9}\
code,pre{font-family:'Cascadia Mono',Consolas,monospace;font-size:.92em;background:#f3f3f3;border-radius:4px}code{padding:.1em .3em}pre{padding:.8em 1em;overflow:auto}pre code{padding:0}\
blockquote{margin:1em 0;padding:.1em 1em;border-left:4px solid #ccc;color:#555}table{border-collapse:collapse}th,td{border:1px solid #ccc;padding:.35em .7em}hr{border:0;border-top:1px solid #ccc}\
mark{background:#fff2a8}li:has(>input){list-style:none;margin-left:-1.3em}\
@media(prefers-color-scheme:dark){body{color:#e6e6e6;background:#1c1c1e}a{color:#6cb2ff}code,pre{background:#2a2a2d}blockquote{border-color:#555;color:#aaa}th,td,hr{border-color:#555}mark{background:#665c1e;color:inherit}}\
@media print{body{max-width:none;margin:0}pre{white-space:pre-wrap}}";

pub fn page(title: &str, text: &str) -> String {
    let title = title.replace('&', "&amp;").replace('<', "&lt;");
    format!("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width\">\n<title>{title}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n{}</body>\n</html>\n", part(text))
}

/// The form in which Windows' clipboard takes HTML ("HTML Format").
pub fn clipboard(text: &str) -> Vec<u8> {
    let body = part(text);
    let (head, tail) = ("<html><body>\r\n<!--StartFragment-->", "<!--EndFragment-->\r\n</body></html>");
    let lead = |a: usize, b: usize, c: usize, d: usize| format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n");
    let n = lead(0, 0, 0, 0).len();
    let (c, d) = (n + head.len(), n + head.len() + body.len());
    let mut out = (lead(n, d + tail.len(), c, d) + head + &body + tail).into_bytes();
    out.push(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_shows_what_the_window_does() {
        assert_eq!(part("a\nb ==c== ~~d~~"), "<p>a<br />\nb <mark>c</mark> <del>d</del></p>\n");
        assert!(part("- [x] a").contains("checkbox"));
        assert!(part("|a|\n|-|\n|b|").contains("<td>b</td>"));
        assert!(page("a<b", "").contains("<title>a&lt;b</title>"));
    }

    #[test]
    fn nothing_in_it_can_run() {
        for bad in ["<script>x</script>", "a <img src=x onerror=y> b", "<b onclick=x>", "[a](JavaScript:x)", "[a](java\u{1}script:x)", "<iframe src=x>\n"] {
            let h = part(bad);
            assert!(!h.contains("<script") && !h.contains("<img") && !h.contains("<b on") && !h.to_lowercase().contains("href=\"java") && !h.contains("<iframe"), "{bad}: {h}");
        }
        assert_eq!(part("H<sub>2</sub>O"), "<p>H<sub>2</sub>O</p>\n");
    }

    #[test]
    fn the_clipboard_form_has_the_right_places() {
        let b = clipboard("é **x**");
        let s = String::from_utf8(b[..b.len() - 1].to_vec()).unwrap();
        let get = |k: &str| s.split(k).nth(1).unwrap()[..10].parse::<usize>().unwrap();
        assert_eq!(&s[get("StartFragment:")..get("EndFragment:")], "<p>é <strong>x</strong></p>\n");
        assert_eq!(get("EndHTML:"), s.len());
    }
}

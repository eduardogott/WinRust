//! A Jupyter notebook: what was written in its cells and what they printed, out of the JSON. Pictures and metadata stay.

/// A JSON string whose opening quote is taken: (text, what follows the closing one).
fn string(s: &str) -> (String, &str) {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let hex = |c: &mut std::str::Chars| (0..4).try_fold(0u32, |v, _| Some(v * 16 + c.next()?.to_digit(16)?));
                    let mut n = hex(&mut chars).unwrap_or(0xfffd);
                    // the second half of a pair
                    if (0xd800..0xdc00).contains(&n) && chars.as_str().starts_with("\\u") {
                        let mut next = chars.as_str()[2..].chars();
                        if let Some(low) = hex(&mut next).filter(|l| (0xdc00..0xe000).contains(l)) {
                            n = 0x10000 + ((n - 0xd800) << 10) + (low - 0xdc00);
                            chars = next;
                        }
                    }
                    out.push(char::from_u32(n).unwrap_or('\u{fffd}'));
                }
                Some('r' | 'b' | 'f') => {}
                Some(other) => out.push(other),
                None => break,
            },
            c => out.push(c),
        }
    }
    (out, chars.as_str())
}

pub(super) fn text(json: &str) -> String {
    let mut out = String::new();
    let mut rest = json;
    let mut wanted = false; // the value of "source" or "text" is being read
    while let Some(i) = rest.find(['"', ']', '{']) {
        let found = rest.as_bytes()[i];
        rest = &rest[i + 1..];
        match found {
            b'"' => {
                let (value, after) = string(rest);
                rest = after;
                if rest.trim_start().starts_with(':') {
                    wanted = matches!(value.as_str(), "source" | "text" | "text/plain");
                    if wanted && !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                } else if wanted {
                    out.push_str(&value);
                }
            }
            _ => {
                if wanted && found == b']' && !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                wanted = false;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_and_their_output() {
        let nb = r##"{"cells":[{"cell_type":"code","metadata":{"tags":["x"]},"source":["import os\n","print(\"hi\")"],"outputs":[{"text":["hi \u041c \ud83d\ude00\n"],"data":{"image/png":"AAAA","text/plain":"<Figure>"}}]},{"source":"# Title","cell_type":"markdown"}]}"##;
        let t = text(nb);
        assert_eq!(t, "import os\nprint(\"hi\")\nhi М \u{1f600}\n<Figure>\n# Title");
        for n in 0..nb.len() {
            if nb.is_char_boundary(n) {
                text(&nb[..n]);
            }
        }
    }
}

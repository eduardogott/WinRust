//! What a code says, and how to show it. The bytes come from any picture on the screen: nothing here trusts them.

/// The longest text kept of one code (the largest code holds under 3 KB).
pub(crate) const MAX_TEXT: usize = 4096;
const MAX_URL: usize = 2048;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// An http(s) address that may be offered to open; `host` is where it really goes.
    Link { url: String, host: String },
    Wifi { name: String, password: String, security: String },
    Contact { name: String, phone: String, email: String },
    /// `odd_link`: looks like a web address, but not one we offer to open.
    Plain { odd_link: bool },
}

/// UTF-8, or (the QR default) Latin-1.
pub(crate) fn text(bytes: &[u8]) -> String {
    let cut = bytes.len() > MAX_TEXT;
    let bytes = &bytes[..bytes.len().min(MAX_TEXT)];
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(e) if cut && e.error_len().is_none() => String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned(), // cut by the limit
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Controls and the invisible characters that reorder or hide text.
fn hostile(c: char) -> bool {
    c.is_control() || matches!(c, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
}

/// One line for the screen: line breaks become spaces, hostile characters a visible mark, long texts end with "…".
pub(crate) fn shown(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(match c { '\n' | '\r' | '\t' => ' ', c if hostile(c) => '\u{FFFD}', c => c });
    }
    out
}

/// What goes to the clipboard: line breaks and tabs stay, the rest of the hostile characters do not.
pub(crate) fn copyable(s: &str) -> String {
    s.chars().filter(|&c| matches!(c, '\n' | '\r' | '\t') || !hostile(c)).collect()
}

fn prefix<'a>(s: &'a str, p: &str) -> Option<&'a str> {
    s.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &s[p.len()..])
}

/// The host of an address that is plain enough to open: no user name before "@", no blanks, quotes, backslashes or
/// invisible characters, nothing a browser could read differently than the card shows it.
pub(crate) fn web_host(url: &str) -> Option<String> {
    let rest = prefix(url, "https://").or_else(|| prefix(url, "http://"))?;
    if url.len() > MAX_URL || url.chars().any(|c| hostile(c) || c.is_whitespace() || matches!(c, '"' | '\\' | '<' | '>' | '^' | '`' | '|')) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (ip, after) = v6.split_once(']')?;
            if ip.is_empty() || !ip.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.')) { return None; }
            (&authority[..ip.len() + 2], if after.is_empty() { None } else { Some(after.strip_prefix(':')?) })
        }
        None => {
            let (host, port) = authority.split_once(':').map_or((authority, None), |(h, p)| (h, Some(p)));
            // full-width and ideographic dots are dots to a browser
            let odd = |c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '_')) || matches!(c, '\u{3002}' | '\u{FF0E}' | '\u{FF61}');
            if host.is_empty() || host.len() > 253 || host.chars().any(odd) { return None; }
            (host, port)
        }
    };
    if port.is_some_and(|p| p.len() > 5 || !p.chars().all(|c| c.is_ascii_digit())) { return None; }
    Some(host.to_lowercase())
}

/// Splits `a;b;c` with backslash escapes, as in Wi-Fi and MECARD codes.
fn fields(s: &str) -> Vec<String> {
    let (mut out, mut one, mut chars) = (Vec::new(), String::new(), s.chars());
    while let Some(c) = chars.next() {
        match c {
            '\\' => one.extend(chars.next()),
            ';' => out.push(std::mem::take(&mut one)),
            c => one.push(c),
        }
    }
    out.push(one);
    out
}

fn wifi(body: &str) -> Option<Content> {
    let (mut name, mut password, mut security) = (String::new(), String::new(), String::new());
    let unquoted = |v: &str| v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v).to_string();
    for f in fields(body) {
        let Some((key, value)) = f.split_once(':') else { continue };
        match key.to_ascii_uppercase().as_str() {
            "S" => name = unquoted(value),
            "P" => password = unquoted(value),
            "T" if !value.eq_ignore_ascii_case("nopass") => security = value.to_string(),
            _ => {}
        }
    }
    (!name.is_empty()).then_some(Content::Wifi { name, password, security })
}

fn contact(pairs: impl Iterator<Item = (String, String)>) -> Content {
    let (mut name, mut full, mut phone, mut email) = (String::new(), String::new(), String::new(), String::new());
    for (key, value) in pairs {
        let value = value.trim().to_string();
        let slot = match key.as_str() { "FN" => &mut full, "N" => &mut name, "TEL" => &mut phone, "EMAIL" => &mut email, _ => continue };
        if slot.is_empty() { *slot = value; }
    }
    if full.is_empty() {
        full = name.split([';', ',']).map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    }
    Content::Contact { name: full, phone, email }
}

pub(crate) fn classify(s: &str) -> Content {
    let t = s.trim();
    if let Some(found) = prefix(t, "WIFI:").and_then(wifi) {
        return found;
    }
    if let Some(body) = prefix(t, "MECARD:") {
        return contact(fields(body).iter().filter_map(|f| f.split_once(':')).map(|(k, v)| (k.to_ascii_uppercase(), v.to_string())));
    }
    if prefix(t, "BEGIN:VCARD").is_some() {
        return contact(t.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| {
            // "item1.TEL;TYPE=CELL" is TEL
            let k = k.split(';').next().unwrap_or("");
            (k.rsplit('.').next().unwrap_or(k).to_ascii_uppercase(), v.to_string())
        }));
    }
    match web_host(t) {
        Some(host) => Content::Link { url: t.to_string(), host },
        None => Content::Plain { odd_link: prefix(t, "http://").or_else(|| prefix(t, "https://")).is_some() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(u: &str) -> Option<String> { web_host(u) }

    #[test]
    fn only_plain_web_addresses_may_be_opened() {
        assert_eq!(host("HTTPS://Example.COM:8080/a?b=1#c").as_deref(), Some("example.com"));
        assert_eq!(host("http://[::1]:80/").as_deref(), Some("[::1]"));
        assert_eq!(host("https://пример.рф/x").as_deref(), Some("пример.рф"));
        for bad in ["ftp://a.com", "file:///c:/x", "javascript:alert(1)", "https://", "https://bank.com@evil.com/", "https://a.com\\@b.com",
            "https://a b.com", "https://a.com/\"x", "https://a.com/\u{202E}gpj.exe", "https://a%2e.com", "https://a.com:x/",
            "https://a.com\n.evil", "https://a。com", "http://[::1]x/"] {
            assert_eq!(host(bad), None, "{bad}");
        }
        assert_eq!(host(&format!("https://a.com/{}", "a".repeat(3000))), None);
        assert_eq!(classify("https://bank.com@evil.com/"), Content::Plain { odd_link: true });
        assert_eq!(classify("mailto:a@b.c"), Content::Plain { odd_link: false });
    }

    #[test]
    fn hostile_characters_are_visible_and_never_copied() {
        assert_eq!(shown("a\u{202E}b\u{7}c\r\nd", 99), "a\u{FFFD}b\u{FFFD}c  d");
        assert_eq!(shown("abcdef", 3), "abc…");
        assert_eq!(copyable("a\u{202E}b\u{1B}[31m\n\tc\u{200B}"), "ab[31m\n\tc");
        assert_eq!(text(&[b'h', 0xE9]), "hé");
        assert_eq!(text("я".repeat(3000).as_bytes()).chars().count(), 2048);
    }

    #[test]
    fn wifi_codes_with_escapes() {
        assert_eq!(classify(r#"WIFI:T:WPA;S:Caf\;e \"x\";P:p\\a\:ss;H:true;;"#),
            Content::Wifi { name: "Caf;e \"x\"".into(), password: "p\\a:ss".into(), security: "WPA".into() });
        assert_eq!(classify("wifi:S:\"open\";T:nopass;;"), Content::Wifi { name: "open".into(), password: String::new(), security: String::new() });
        assert_eq!(classify("WIFI:T:WPA;;"), Content::Plain { odd_link: false });
        assert_eq!(classify("WIFI:\\"), Content::Plain { odd_link: false });
    }

    #[test]
    fn contacts_of_both_kinds() {
        let want = Content::Contact { name: "Ada Lovelace".into(), phone: "+44 1".into(), email: "a@b.c".into() };
        assert_eq!(classify("BEGIN:VCARD\r\nVERSION:3.0\r\nN:Lovelace;Ada\r\nFN:Ada Lovelace\r\nitem1.TEL;TYPE=CELL:+44 1\r\nEMAIL:a@b.c\r\nEND:VCARD"), want);
        assert_eq!(classify("MECARD:N:Ada Lovelace;TEL:+44 1;EMAIL:a@b.c;;"), want);
    }
}

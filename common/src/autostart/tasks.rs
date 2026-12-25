//! Scheduled tasks read from their files, and the part of a task's XML that matters here.
use super::{Item, Source};
use std::{fs, path::PathBuf};

const MAX_FILE: u64 = 4 << 20; // a task is a few KB; System32\Tasks may hold anything
const MAX_DEPTH: usize = 32;

pub fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The text of the first `<tag>` element (attributes allowed) in `xml`.
pub fn tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    tags(xml, tag).next()
}

fn tags<'a>(xml: &'a str, tag: &str) -> impl Iterator<Item = &'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut rest = xml;
    std::iter::from_fn(move || loop {
        rest = &rest[rest.find(&open)? + open.len()..];
        if !rest.starts_with(|c: char| c == '>' || c.is_whitespace()) {
            continue; // <ExecX>, <Exec/>
        }
        let (head, body) = rest.split_once('>')?;
        rest = body;
        if !head.ends_with('/') {
            let (text, after) = body.split_once(&close)?;
            rest = after;
            return Some(text);
        }
    })
}

/// Whether the task starts at sign-in or boot.
pub fn at_start(xml: &str) -> bool {
    tag(xml, "Triggers").is_some_and(|t| t.contains("<LogonTrigger") || t.contains("<BootTrigger"))
}

/// (command, enabled) of a task's XML, several actions joined with `;`. None: it does not start at sign-in or boot, or starts no program.
pub fn parse_task(xml: &str) -> Option<(String, bool)> {
    if !at_start(xml) {
        return None;
    }
    let commands: Vec<String> = tags(xml, "Exec").filter_map(|exec| {
        let cmd = xml_unescape(tag(exec, "Command")?.trim());
        let args = tag(exec, "Arguments").map(|a| xml_unescape(a.trim())).unwrap_or_default();
        let quoted = if cmd.contains(' ') && !cmd.starts_with('"') { format!("\"{cmd}\"") } else { cmd };
        Some(if args.is_empty() { quoted } else { format!("{quoted} {args}") })
    }).collect();
    let enabled = !tag(xml, "Settings").is_some_and(|s| s.contains("<Enabled>false</Enabled>"));
    (!commands.is_empty()).then(|| (commands.join(" ; "), enabled))
}

fn utf16(b: &[u8]) -> String {
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&u).trim_end_matches('\0').to_string()
}

fn decode_task_file(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, rest @ ..] => utf16(rest),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

/// The task files are in System32\Tasks, which only an administrator can list (None otherwise). \Microsoft is Windows itself and is left out.
pub(super) fn read() -> Option<Vec<Item>> {
    let root = PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\Tasks");
    fs::read_dir(&root).ok()?;
    let mut out = vec![];
    let mut stack = vec![(root.clone(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < MAX_DEPTH && (dir != root || !e.file_name().eq_ignore_ascii_case("Microsoft")) {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            if e.metadata().is_ok_and(|m| m.len() > MAX_FILE) {
                continue;
            }
            if let Some((command, enabled)) = fs::read(&p).ok().and_then(|b| parse_task(&decode_task_file(&b))) {
                let name = p.strip_prefix(&root).map(|r| format!("\\{}", r.display())).unwrap_or_default();
                out.push(Item { name, command, source: Source::Task, enabled });
            }
        }
    }
    Some(out)
}

pub(super) fn set(name: &str, on: bool) -> Result<(), u32> {
    use std::os::windows::process::CommandExt;
    let r = std::process::Command::new(crate::launch::system_program("schtasks.exe"))
        .args(["/change", "/tn", name, if on { "/enable" } else { "/disable" }])
        .creation_flags(0x0800_0000 /*CREATE_NO_WINDOW*/)
        .output();
    match r {
        Ok(o) if o.status.success() => Ok(()),
        Ok(_) => Err(5), // what schtasks refuses without administrator rights
        Err(e) => Err(e.raw_os_error().unwrap_or(1) as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-16"?><Task><Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
            <Settings><Enabled>false</Enabled></Settings><Actions Context="Author"><Exec><Command>C:\Program Files\App\up.exe</Command><Arguments>/silent &amp; /x</Arguments></Exec></Actions></Task>"#;
        assert_eq!(parse_task(xml), Some((r#""C:\Program Files\App\up.exe" /silent & /x"#.to_string(), false)));
        let two = xml.replace("<Exec>", r#"<Exec id="a">"#).replace("</Actions>", r#"<Exec/><Exec  id="b"><Command>b.exe</Command></Exec></Actions>"#);
        assert_eq!(parse_task(&two).unwrap().0, r#""C:\Program Files\App\up.exe" /silent & /x ; b.exe"#, "both actions are shown");
        assert_eq!(parse_task(&xml.replace("LogonTrigger", "TimeTrigger")), None, "on a schedule is not at start");
        assert!(parse_task(&xml.replace("<Settings><Enabled>false</Enabled></Settings>", "<Settings></Settings>")).unwrap().1);
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend("<a>й</a>".encode_utf16().flat_map(|c| c.to_le_bytes()));
        assert_eq!(decode_task_file(&bytes), "<a>й</a>");
    }

    #[test]
    fn broken_xml_is_no_task() {
        for xml in ["", "<Triggers><LogonTrigger", "<Triggers><LogonTrigger/></Triggers><Exec><Command>a", "<Triggers><BootTrigger/></Triggers><Exec></Exec>"] {
            assert_eq!(parse_task(xml), None, "{xml}");
        }
    }

    #[test]
    fn utf16_bytes_decode() {
        assert_eq!(utf16(&[0x41, 0, 0x42, 0, 0, 0]), "AB");
        assert_eq!(utf16(&[0x41]), "");
    }
}

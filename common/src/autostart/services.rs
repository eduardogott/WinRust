//! Automatic services. One that is switched off here is set to manual, and its old start type (delayed or not) is remembered.
use super::{Item, Source};
use crate::{reg, svc};

const KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Services";
/// The services switched off here (automatic -> manual): value name = service, 2 = it was delayed.
const OFF: &str = r"HKLM\SOFTWARE\WinRust\rtaskmgr\StartupSvc";

/// A service of another maker: its program is neither in the Windows folder nor svchost.
pub fn third_party_image(image: &str) -> bool {
    !image.is_empty() && !in_windows(image) && !hosted(image)
}

fn in_windows(image: &str) -> bool {
    let i = image.to_lowercase();
    i.contains("\\windows\\") || i.starts_with("system32") || i.starts_with("\\systemroot") || i.starts_with("%systemroot%")
}

fn hosted(image: &str) -> bool {
    image.to_lowercase().contains("svchost.exe")
}

/// The image path as a command line: services may spell theirs relative to the Windows folder or as an NT path.
pub fn service_command(image: &str) -> String {
    let starts = |p: &str| image.get(..p.len()).filter(|s| s.eq_ignore_ascii_case(p)).map(|_| &image[p.len()..]);
    if let Some(rest) = starts(r"\??\") {
        return rest.to_string();
    }
    if let Some(rest) = starts(r"\SystemRoot\") {
        return format!(r"%SystemRoot%\{rest}");
    }
    if starts(r"System32\").is_some() {
        return format!(r"%SystemRoot%\{image}");
    }
    image.to_string()
}

struct Raw {
    start: Option<u32>,
    kind: u32,
    image: String,
}

fn raw(name: &str) -> Raw {
    let v = reg::values(&format!(r"{KEY}\{name}"));
    let find = |n: &str| v.iter().find(|v| v.0.eq_ignore_ascii_case(n));
    let dword = |n: &str| find(n).filter(|v| v.1 == 4 && v.2.len() >= 4).map(|v| u32::from_le_bytes([v.2[0], v.2[1], v.2[2], v.2[3]]));
    Raw { start: dword("Start"), kind: dword("Type").unwrap_or(0), image: find("ImagePath").and_then(|v| reg::text(v.1, &v.2)).unwrap_or_default() }
}

/// Shown when it starts by itself, or did until it was switched off here (else it could not be switched on again).
fn shown(start: Option<u32>, kind: u32, ours: bool) -> bool {
    kind & 0x30 != 0 && (start == Some(2) || ours && start == Some(3))
}

/// The automatic services with a program of their own; `windows` adds the ones in the Windows folder.
pub fn read(windows: bool) -> Vec<Item> {
    let ours: Vec<String> = reg::values(OFF).into_iter().map(|v| v.0).collect();
    let mut out = vec![];
    for name in reg::subkeys(KEY) {
        let r = raw(&name);
        let wanted = third_party_image(&r.image) || windows && !r.image.is_empty() && !hosted(&r.image);
        if wanted && shown(r.start, r.kind, ours.iter().any(|o| o.eq_ignore_ascii_case(&name))) {
            out.push(Item { name, command: r.image, source: Source::Service, enabled: r.start == Some(2) });
        }
    }
    out
}

/// The mode to set, and what to remember: `memory` is the value kept under OFF, `mode` the present start mode.
fn plan(on: bool, mode: Option<&str>, memory: Option<u32>) -> (&'static str, Option<u32>) {
    match on {
        true => (if memory == Some(2) { "delayed-auto" } else { "auto" }, None),
        false => match mode {
            Some("delayed-auto") => ("demand", Some(2)),
            Some("auto") => ("demand", Some(1)),
            _ => ("demand", Some(memory.unwrap_or(1))), // already off: what was remembered still holds
        },
    }
}

pub(super) fn set(name: &str, on: bool) -> Result<(), u32> {
    let (mode, memory) = plan(on, svc::start_mode(name), reg::get_dword(OFF, name));
    // remembered first: without that a delayed service would come back as a plain one, or not be listed at all
    if let Some(m) = memory {
        reg::set_value(OFF, name, 4, &m.to_le_bytes())?;
    }
    if !svc::set_start(name, mode) {
        return Err(5);
    }
    if memory.is_none() {
        reg::delete_value(OFF, name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_images() {
        assert!(third_party_image(r#""C:\Program Files\Steam\steamservice.exe" /RunAsService"#));
        assert!(!third_party_image(r"C:\WINDOWS\system32\svchost.exe -k netsvcs"));
        assert!(!third_party_image(r"system32\DRIVERS\x.sys"));
        assert!(!third_party_image(r"\SystemRoot\System32\drivers\y.sys"));
        assert!(!third_party_image(""));
    }

    #[test]
    fn nt_paths_become_commands() {
        assert_eq!(service_command(r"\??\C:\a b\x.exe"), r"C:\a b\x.exe");
        assert_eq!(service_command(r"\systemroot\System32\x.exe -a"), r"%SystemRoot%\System32\x.exe -a");
        assert_eq!(service_command(r"system32\x.exe"), r"%SystemRoot%\system32\x.exe");
        assert_eq!(service_command(r#""C:\p\ы.exe" -s"#), r#""C:\p\ы.exe" -s"#);
        assert_eq!(service_command("ы"), "ы");
    }

    #[test]
    fn off_and_on_again_keeps_the_delay() {
        assert_eq!(plan(false, Some("delayed-auto"), None), ("demand", Some(2)));
        assert_eq!(plan(true, Some("demand"), Some(2)), ("delayed-auto", None));
        assert_eq!(plan(false, Some("auto"), Some(2)), ("demand", Some(1)), "an old memory does not count");
        assert_eq!(plan(true, Some("demand"), Some(1)), ("auto", None));
        assert_eq!(plan(false, Some("demand"), Some(2)), ("demand", Some(2)), "switching off twice loses nothing");
        assert_eq!(plan(true, None, None), ("auto", None));
    }

    #[test]
    fn which_services_are_shown() {
        assert!(shown(Some(2), 0x10, false) && shown(Some(3), 0x20, true));
        assert!(!shown(Some(3), 0x10, false), "manual, and not by us");
        assert!(!shown(Some(4), 0x10, true), "disabled elsewhere since");
        assert!(!shown(Some(2), 1, false), "a driver");
    }
}

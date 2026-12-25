//! Where the icon of an installed program is.
use super::expand;
use crate::reg;
use std::path::Path;

/// "path,index" split at a trailing integer; a comma inside a folder name is no index.
fn split_index(s: &str) -> (&str, &str) {
    match s.rsplit_once(',') {
        Some((p, i)) if i.trim().parse::<i32>().is_ok() => (p, i),
        _ => (s, ""),
    }
}

/// A DisplayIcon or ProductIcon value: a path, quoted or not, optionally followed by ",index" (negative: a resource id),
/// also written with the index inside the quotes.
pub fn icon_spec(s: &str) -> Option<(String, i32)> {
    let s = s.trim();
    let (path, rest) = if let Some(q) = s.strip_prefix('"') {
        let end = q.find('"')?;
        let after = q[end + 1..].trim().trim_start_matches(',');
        if after.trim().is_empty() { split_index(&q[..end]) } else { (&q[..end], after) }
    } else {
        split_index(s)
    };
    let index = rest.trim().parse().unwrap_or(0);
    let path = expand(path.trim());
    (!path.is_empty()).then_some((path, index))
}

/// The exe an uninstall command starts, unless it is a generic host (msiexec, rundll32 ...) whose icon says nothing.
pub fn uninstaller_exe(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    let exe = if let Some(q) = c.strip_prefix('"') {
        &q[..q.find('"')?]
    } else {
        &c[..c.to_ascii_lowercase().find(".exe")? + 4]
    };
    let name = Path::new(exe).file_name()?.to_string_lossy().to_ascii_lowercase();
    if ["msiexec.exe", "rundll32.exe", "cmd.exe", "powershell.exe", "wscript.exe", "cscript.exe"].contains(&name.as_str()) {
        return None;
    }
    Some(expand(exe))
}

/// Windows Installer's packed form of a product code ({GUID}): the key name under Installer\Products.
pub fn packed_guid(code: &str) -> Option<String> {
    let h: Vec<char> = code.trim_start_matches('{').trim_end_matches('}').chars().filter(|&c| c != '-').collect();
    if h.len() != 32 || !h.iter().all(char::is_ascii_hexdigit) || code.len() != 38 {
        return None;
    }
    let mut s: String = [0..8, 8..12, 12..16].into_iter().flat_map(|r| h[r].iter().rev().copied().collect::<Vec<_>>()).collect();
    for i in (16..32).step_by(2) {
        s.push(h[i + 1]);
        s.push(h[i]);
    }
    Some(s.to_ascii_uppercase())
}

/// The icon Windows' list shows: DisplayIcon, else the icon an MSI package registered, else the uninstaller's own.
pub(super) fn app_icon(display: &str, sub: &str, cmd: &str) -> Option<(String, i32)> {
    let msi = || {
        let p = packed_guid(sub)?;
        reg::get_text(&format!(r"HKLM\SOFTWARE\Classes\Installer\Products\{p}"), "ProductIcon")
            .or_else(|| reg::get_text(&format!(r"HKCU\Software\Microsoft\Installer\Products\{p}"), "ProductIcon"))
    };
    // a source whose file is missing gives way to the next one; network paths are skipped, so that drawing the list
    // never waits for a share that is offline
    let usable = |(f, i): (String, i32)| (!f.starts_with(r"\\") && Path::new(&f).is_file()).then_some((f, i));
    icon_spec(display)
        .and_then(usable)
        .or_else(|| msi().and_then(|s| icon_spec(&s)).and_then(usable))
        .or_else(|| uninstaller_exe(cmd).map(|e| (e, 0)).and_then(usable))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_icons_are_read_like_windows_list() {
        let s = |p: &str, i| Some((p.to_string(), i));
        assert_eq!(icon_spec(r"C:\Apps\a.exe"), s(r"C:\Apps\a.exe", 0));
        assert_eq!(icon_spec(r"C:\Apps\a.exe,3"), s(r"C:\Apps\a.exe", 3));
        assert_eq!(icon_spec(r#""C:\Program Files\b\b.exe",-101"#), s(r"C:\Program Files\b\b.exe", -101));
        assert_eq!(icon_spec(r#""C:\Program Files\b\b.ico""#), s(r"C:\Program Files\b\b.ico", 0));
        assert_eq!(icon_spec(r"C:\a,b\c.ico"), s(r"C:\a,b\c.ico", 0)); // a comma in a folder name is no index
        assert_eq!(icon_spec(r"%RS_ICON_TEST_UNSET%\x.ico"), s(r"%RS_ICON_TEST_UNSET%\x.ico", 0));
        assert_eq!(icon_spec(r#""C:\Apps\a.exe,2""#), s(r"C:\Apps\a.exe", 2)); // the index inside the quotes
        assert_eq!(icon_spec("  "), None);
    }

    #[test]
    fn the_uninstaller_icon_is_used_only_for_its_own_exe() {
        assert_eq!(uninstaller_exe(r#""C:\Program Files\EqualizerAPO\Uninstall.exe""#).as_deref(), Some(r"C:\Program Files\EqualizerAPO\Uninstall.exe"));
        assert_eq!(uninstaller_exe(r"C:\Apps\x\unins000.EXE /SILENT").as_deref(), Some(r"C:\Apps\x\unins000.EXE"));
        assert_eq!(uninstaller_exe("MsiExec.exe /X{1D8E6291-B0D5-35EC-8441-6616F567A0F7}"), None);
        assert_eq!(uninstaller_exe(r"rundll32.exe C:\x.dll,Uninstall"), None);
        assert_eq!(uninstaller_exe("uninstall"), None);
    }

    #[test]
    fn msi_product_codes_pack_like_windows_installer() {
        assert_eq!(packed_guid("{90120000-0030-0000-0000-0000000FF1CE}").as_deref(), Some("00002109030000000000000000F01FEC"));
        assert_eq!(packed_guid("WinRust"), None);
        assert_eq!(packed_guid("{90120000-0030-0000-0000-0000000FF1C}"), None);
    }
}

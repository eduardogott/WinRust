//! The installed programs as Windows' own list knows them (the Uninstall keys): rust-settings' Apps page and rust-apps.
//! `icon.rs`: where a program's icon is; `command.rs`: what its uninstall command starts; `sizes.rs`: measured sizes.
use crate::reg;

mod command;
mod icon;
pub mod sizes;

pub use command::{resolve, split_uninstall_cmd};
pub use icon::{icon_spec, packed_guid, uninstaller_exe};

const UNINSTALL: &str = r"Microsoft\Windows\CurrentVersion\Uninstall";

/// Which Uninstall key an entry stands in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hive { Machine, Machine32, User }

impl Hive {
    /// The software key: `HKLM\SOFTWARE` ...
    pub fn software(self) -> &'static str {
        match self {
            Hive::Machine => r"HKLM\SOFTWARE",
            Hive::Machine32 => r"HKLM\SOFTWARE\WOW6432Node",
            Hive::User => r"HKCU\Software",
        }
    }
}

/// One Uninstall entry; a text the program did not register is empty.
#[derive(Clone, Debug)]
pub struct Entry {
    pub hive: Hive,
    /// The name of the entry's key: a product code for Windows Installer packages.
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub uninstall: String,
    pub date: String, // "YYYYMMDD"
    pub kb: u32,      // 0: unknown
    /// InstallLocation as registered (may hold quotes).
    pub location: String,
    pub display_icon: String,
    /// A component or an update of another program: Windows' list leaves it out.
    pub hidden: bool,
    /// Installed by Windows Installer.
    pub msi: bool,
    /// The program asked Windows not to offer its removal.
    pub no_remove: bool,
}

impl Entry {
    /// Its key, as `HKLM\SOFTWARE\...\Uninstall\<key>`.
    pub fn path(&self) -> String {
        format!(r"{}\{UNINSTALL}\{}", self.hive.software(), self.key)
    }

    /// (file, index) of the icon Windows' list shows; None: the generic program icon. Asks the disk.
    pub fn icon(&self) -> Option<(String, i32)> {
        icon::app_icon(&self.display_icon, &self.key, &self.uninstall)
    }

    fn read(hive: Hive, key: String, values: &[(String, u32, Vec<u8>)]) -> Entry {
        let find = |name: &str| values.iter().find(|v| v.0.eq_ignore_ascii_case(name));
        let text = |name: &str| {
            find(name).and_then(|(_, ty, b)| reg::text(*ty, b).map(|s| if *ty == 2 { expand(&s) } else { s })).unwrap_or_default().trim().to_string()
        };
        let number = |name: &str| find(name).and_then(|(_, ty, b)| (*ty == 4).then(|| b.first_chunk().map(|b| u32::from_le_bytes(*b)))?).unwrap_or(0);
        let update = matches!(text("ReleaseType").as_str(), "Security Update" | "Update Rollup" | "Hotfix" | "Update" | "Service Pack");
        Entry {
            hive,
            name: text("DisplayName"),
            publisher: text("Publisher"),
            version: text("DisplayVersion"),
            uninstall: text("UninstallString"),
            date: text("InstallDate"),
            kb: number("EstimatedSize"),
            location: text("InstallLocation"),
            display_icon: text("DisplayIcon"),
            hidden: number("SystemComponent") == 1 || find("ParentKeyName").is_some() || update,
            msi: number("WindowsInstaller") == 1,
            no_remove: number("NoRemove") == 1,
            key,
        }
    }
}

/// Every Uninstall entry that says anything, in the order Windows reads them. Hidden ones, entries without a name and the
/// same program twice are the caller's to leave out. Reads hundreds of keys: not on a window thread.
pub fn entries() -> Vec<Entry> {
    let mut out = vec![];
    for hive in [Hive::Machine, Hive::Machine32, Hive::User] {
        let root = format!(r"{}\{UNINSTALL}", hive.software());
        for key in reg::subkeys(&root) {
            let values = reg::values(&format!(r"{root}\{key}"));
            if !values.is_empty() {
                out.push(Entry::read(hive, key, &values));
            }
        }
    }
    out
}

/// `%NAME%` replaced by the environment variable; an unknown one is left as it is.
pub fn expand(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(a) = rest.find('%') {
        let Some(b) = rest[a + 1..].find('%') else { break };
        let name = &rest[a + 1..a + 1 + b];
        match std::env::var(name) {
            Ok(v) if !name.is_empty() => {
                out.push_str(&rest[..a]);
                out.push_str(&v);
            }
            _ => out.push_str(&rest[..a + 2 + b]),
        }
        rest = &rest[a + 2 + b..];
    }
    out.push_str(rest);
    out
}

/// `EstimatedSize` is stored in KB. The biggest programs read better in GB, the smallest in KB; empty when unknown.
pub fn size_text(kb: u32) -> String {
    const MB: u32 = 1024;
    const GB: u32 = MB * 1024;
    if kb == 0 { String::new() } else if kb < MB { format!("{kb} KB") } else if kb < GB { format!("{:.1} MB", kb as f64 / MB as f64) } else { format!("{:.2} GB", kb as f64 / GB as f64) }
}

/// `YYYYMMDD` as registered, or empty when the program did not say (or wrote something else).
pub fn date_text(raw: &str) -> String {
    if raw.len() == 8 && raw.bytes().all(|c| c.is_ascii_digit()) { format!("{}-{}-{}", &raw[..4], &raw[4..6], &raw[6..]) } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sz(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }

    #[test]
    fn an_entry_is_read_from_its_values() {
        let v = |n: &str, ty: u32, d: Vec<u8>| (n.to_string(), ty, d);
        let e = Entry::read(Hive::User, "Foo".into(), &[
            v("displayname", 1, sz(" Foo 1.2 ")), v("Publisher", 1, sz("Foo Inc")), v("EstimatedSize", 4, 2048u32.to_le_bytes().to_vec()),
            v("InstallLocation", 2, sz(r"%SystemRoot%\Foo")), v("NoRemove", 4, vec![1]), v("UninstallString", 3, vec![1, 2, 3]),
        ]);
        assert_eq!((e.name.as_str(), e.publisher.as_str(), e.kb, e.hidden, e.no_remove), ("Foo 1.2", "Foo Inc", 2048, false, false));
        assert!(!e.location.contains('%') && e.uninstall.is_empty(), "{e:?}");
        assert_eq!(e.path(), r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Foo");
        for hide in [v("SystemComponent", 4, 1u32.to_le_bytes().to_vec()), v("ParentKeyName", 1, sz("Office")), v("ReleaseType", 1, sz("Security Update"))] {
            assert!(Entry::read(Hive::Machine, "x".into(), &[hide]).hidden);
        }
    }

    #[test]
    fn sizes_read_in_kb_mb_and_gb() {
        assert_eq!(size_text(0), ""); // the program did not register EstimatedSize
        assert_eq!(size_text(1), "1 KB");
        assert_eq!(size_text(1023), "1023 KB");
        assert_eq!(size_text(1024), "1.0 MB");
        assert_eq!(size_text(5734), "5.6 MB");
        assert_eq!(size_text(1_048_576), "1.00 GB");
        assert_eq!(size_text(3_000_000), "2.86 GB");
    }

    #[test]
    fn only_an_eight_digit_install_date_is_shown() {
        assert_eq!(date_text("20240131"), "2024-01-31");
        assert_eq!(date_text("2024-01-31"), "");
        assert_eq!(date_text("202401"), "");
        assert_eq!(date_text("2024013x"), "");
    }

    #[test]
    fn variables_are_expanded() {
        assert!(!expand("%SystemRoot%").contains('%'));
        for same in ["", "%", "100%", "%%", "%RS_TEST_UNSET%\\x", "a%b=c%d"] {
            assert_eq!(expand(same), same);
        }
    }
}

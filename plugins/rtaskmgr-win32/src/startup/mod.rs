//! Автозагрузка: сами записи и переключатели — в `winrust_common::autostart` (общие с rust-startup); здесь журнал загрузки
//! и автозапуск самого диспетчера задач.
use winrust_common::{reg, startup};

mod boot_log;

pub use boot_log::{BootLog, boot_impact, boot_log};
#[cfg(test)]
pub use boot_log::parse_boot_log;
pub use winrust_common::autostart::{Item, list, set_enabled};

const SELF_NAME: &str = "RTaskMgr";

fn self_key() -> String {
    format!(r"HKCU\{}", startup::RUN_KEY)
}

pub fn self_autostart() -> bool {
    reg::get_text(&self_key(), SELF_NAME).is_some()
}

/// Добавляет/убирает саму программу в автозагрузке текущего пользователя (запуск сразу в трей).
pub fn set_self_autostart(on: bool, exe: &str) -> bool {
    if on {
        return reg::set_text(&self_key(), SELF_NAME, &format!("\"{exe}\" --tray"));
    }
    reg::delete_value(&self_key(), SELF_NAME) // удалить отсутствующее значение — тоже успех
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::boot_log::events_xml;
    use winrust_common::autostart::Source;

    #[test]
    fn reads_the_live_event_log() {
        let xml = events_xml("System", "*", 40); // more than one EvtNext batch
        assert_eq!(xml.matches("<Event ").count(), 40);
        assert!(xml.trim_end().ends_with("</Event>") && !xml.contains('\0'));
        assert_eq!(events_xml("No-Such-Channel/winrust", "*", 5), "");
    }

    #[test]
    fn boot_log_events() {
        let xml = "<Events><Event xmlns='x'><System><EventID>100</EventID><TimeCreated SystemTime='2026-11-20T08:15:01.1Z'/></System><EventData><Data Name='BootTime'>41234</Data><Data Name='MainPathBootTime'>15000</Data></EventData></Event>\
            <Event xmlns='x'><System><EventID>101</EventID></System><EventData><Data Name='Name'>OneDrive.exe</Data><Data Name='FriendlyName'>Microsoft OneDrive</Data><Data Name='TotalTime'>3000</Data><Data Name='DegradationTime'>2100</Data></EventData></Event>\
            <Event xmlns='x'><System><EventID>101</EventID></System><EventData><Data Name='Name'>onedrive.exe</Data><Data Name='DegradationTime'>900</Data></EventData></Event>\
            <Event xmlns='x'><System><EventID>103</EventID></System><EventData><Data Name='Name'>Steam Client Service</Data><Data Name='FriendlyName'>Steam</Data><Data Name='DegradationTime'>3000</Data></EventData></Event></Events>";
        let log = parse_boot_log(xml);
        assert_eq!(log.boots, vec![("2026-11-20 08:15".to_string(), 41234, 15000)]);
        assert_eq!(log.slow, vec![("steam client service".to_string(), "Steam".to_string(), 3000), ("onedrive.exe".to_string(), "Microsoft OneDrive".to_string(), 2100)]);
        let it = Item { name: "OneDrive".into(), command: r#""C:\Users\a\OneDrive.exe" /background"#.into(), source: Source::HkcuRun, enabled: true };
        assert_eq!(boot_impact(&it, &log), Some(2100));
        assert_eq!(parse_boot_log(""), BootLog::default());
    }
}

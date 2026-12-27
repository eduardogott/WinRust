//! Where everything stands on the installer's desktop, logical px. Pure: tested on its own (`[[test]] installer-desktop`).

pub(crate) const DESK_W: f32 = 980.0;
/// The picture ends here and the footer with the buttons starts.
pub(crate) const DESK_H: f32 = 594.0;
/// The taskbar at the bottom of the picture: the topbar component.
pub(crate) const BAR_T: f32 = 548.0;
/// Below the windows: the headline and up to three lines under it.
pub(crate) const SAY_T: f32 = 456.0;
const _: () = assert!(SAY_T < BAR_T && BAR_T < DESK_H);

/// A component's window on the desktop: left, top, right, bottom. None = the taskbar (topbar), or a component nobody placed.
pub(crate) fn place(name: &str) -> Option<[f32; 4]> {
    // six columns; the middle two hold the desktop's own windows and the bar
    let (l, t, w, h) = match name {
        "rust-settings" => (16.0, 18.0, 148.0, 132.0),
        "rust-shortcuts" => (16.0, 162.0, 148.0, 132.0),
        "wintools" => (16.0, 306.0, 148.0, 138.0),
        "rust-explorer" => (176.0, 18.0, 308.0, 104.0),
        "rust-explorer-app" => (176.0, 134.0, 148.0, 104.0),
        "rust-color" => (336.0, 134.0, 148.0, 104.0),
        "rust-pdf" => (176.0, 250.0, 148.0, 104.0),
        "rust-notes" => (336.0, 250.0, 148.0, 104.0),
        "smooth" => (176.0, 366.0, 308.0, 78.0),
        "rtaskmgr-win32" => (496.0, 18.0, 148.0, 132.0),
        "rust-search" => (496.0, 162.0, 148.0, 132.0),
        "debloat" => (496.0, 306.0, 148.0, 138.0),
        "rust-startup" => (656.0, 18.0, 148.0, 99.0),
        "rust-network" => (656.0, 127.0, 148.0, 99.0),
        "rust-apps" => (656.0, 236.0, 148.0, 99.0),
        "rust-manual" => (656.0, 345.0, 148.0, 99.0),
        "photoview" => (816.0, 18.0, 148.0, 99.0),
        "wiztree" => (816.0, 127.0, 148.0, 99.0),
        "rust-convert" => (816.0, 236.0, 148.0, 99.0),
        "purge" => (816.0, 345.0, 148.0, 99.0),
        _ => return None,
    };
    Some([l, t, l + w, t + h])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `name: ..` of every entry of the PLUGINS table.
    fn plugin_names() -> Vec<&'static str> {
        let table = include_str!("../plugins.rs").split_once("const PLUGINS").unwrap().1;
        let names: Vec<&str> = table.lines().filter_map(|l| l.trim().strip_prefix("name: ")).map(|n| match n.split(',').next().unwrap() {
            "RUST_EXPLORER" => "rust-explorer",
            quoted => quoted.trim_matches('"'),
        }).collect();
        assert!(names.contains(&"topbar") && names.len() >= 12, "the PLUGINS table was not read: {names:?}");
        names
    }

    #[test]
    fn every_component_has_a_window() {
        for n in plugin_names() {
            assert!(n == "topbar" || place(n).is_some(), "{n} has no place on the installer's desktop: the window could not install it");
        }
    }

    #[test]
    fn windows_stay_on_the_desktop_and_apart() {
        let all: Vec<_> = plugin_names().into_iter().filter_map(|n| Some((n, place(n)?))).collect();
        for (k, (n, a)) in all.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= DESK_W && a[3] <= SAY_T, "{n} leaves the desktop");
            for (m, b) in &all[k + 1..] {
                assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1], "{n} covers {m}");
            }
        }
    }
}

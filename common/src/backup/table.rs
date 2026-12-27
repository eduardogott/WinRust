//! Every place where a WinRust program keeps something, and whether the backup takes it. A new setting needs a row in `ROWS`,
//! anything else a program writes one in `NEVER` (`never.rs`) with the reason (a test finds the files of the bar that have neither).
use super::kinds::Kind::{self, *};

/// The folder (or key) a place starts from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    /// %APPDATA%
    Roaming,
    /// %LOCALAPPDATA%
    Local,
    /// %ProgramData%\WinRust: for every user of the PC. Its files are open to users one by one (`style::SHARED_FILES`).
    Shared,
    /// A value under HKCU; the part after the last backslash is its name.
    User,
    /// The same under HKLM.
    Machine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub base: Base,
    pub path: &'static str,
}

/// A setting: what the backup calls it, the topic it is ticked with, where it is and what it may be.
#[derive(Debug)]
pub struct Row {
    pub id: &'static str,
    pub topic: &'static str,
    pub at: At,
    pub kind: Kind,
}

pub(super) const fn at(base: Base, path: &'static str) -> At {
    At { base, path }
}

const fn set(id: &'static str, topic: &'static str, base: Base, path: &'static str, kind: Kind) -> Row {
    Row { id, topic, at: at(base, path), kind }
}

use Base::*;

const FLAG: Kind = Num(0, 1);
/// One of a few choices.
const PICK: Kind = Num(0, 20);
const SIZE: Kind = Num(0, 1000);
const MS: Kind = Num(0, 600_000);

const STYLES: &[&str] = &["normal", "terminal", "dock", "tiling", "road", "ruby", "win98", "win7", "win11-light", "win11-dark", "oxid", "macos"];
/// The folder windows can have a style of their own, or follow Windows or the bar.
const OWN: &[&str] = &["bar", "windows", "normal", "terminal", "dock", "tiling", "road", "ruby", "win98", "win7", "win11-light", "win11-dark", "oxid"];

pub const ROWS: &[Row] = &[
    set("look.style", "look", Shared, "style.txt", Word(STYLES)),
    set("look.colors", "look", Shared, "colors.txt", Lines(20, 60)),
    set("look.themes", "look", Shared, "themes.txt", Lines(200, 400)),
    set("look.light-dark", "look", Shared, "windows-looks.txt", Lines(10, 300)),
    set("look.corners", "look", Shared, "corners.txt", Word(&["round", "square"])),
    set("look.icons", "look", Shared, "icons.txt", Word(&["a", "b", "c"])),
    set("look.font", "look", Shared, "ui-font.txt", Lines(1, 100)),
    set("language", "language", Shared, "lang.txt", Word(&["en", "ru", "ja", "pt", "zh", "cs", "es", "de", "fr", "tr", "zh-TW", "ko", "uk"])),
    set("glass.options", "glass", Shared, "glass.txt", Lines(60, 60)),
    set("glass.dock-apps", "glass", Shared, "dock-apps.txt", Lines(300, 260)),

    set("bar.side", "bar", Shared, "side.txt", Word(&["bottom", "top", "left", "right"])),
    set("bar.hide", "bar", Shared, "autohide.txt", Num(0, 2)),
    set("bar.size", "bar", Shared, "bar-size.txt", Num(0, 3)),
    set("bar.icon-size", "bar", Shared, "icon-size.txt", Num(50, 100)),
    set("bar.opacity", "bar", Shared, "bar-opacity.txt", Num(0, 100)),
    set("bar.align-left", "bar", Shared, "align-left.txt", FLAG),
    set("bar.start-left", "bar", Shared, "start-left.txt", FLAG),
    set("bar.floating", "bar", Shared, "floating.txt", FLAG),
    set("bar.stick", "bar", Roaming, "topbar-stick.txt", FLAG),
    set("bar.lock", "bar", Roaming, "topbar-lock.txt", FLAG),
    set("bar.hide-delay", "bar", Roaming, "topbar-hide-delay.txt", MS),
    set("bar.fit-content", "bar", Roaming, "topbar-fit-content.txt", FLAG),
    set("bar.float-dock", "bar", Roaming, "topbar-float-dock.txt", FLAG),
    set("bar.dock-space", "bar", Roaming, "topbar-dock-space.txt", FLAG),
    set("bar.side-titles", "bar", Roaming, "topbar-side-titles.txt", FLAG),
    set("bar.spacing", "bar", Roaming, "topbar-spacing.txt", PICK),
    set("bar.app-icon-px", "bar", Roaming, "topbar-app-icon-px.txt", SIZE),
    set("bar.navigation-icon-px", "bar", Roaming, "topbar-navigation-icon-px.txt", SIZE),
    set("bar.tray-icon-px", "bar", Roaming, "topbar-tray-icon-px.txt", SIZE),
    set("bar.font-percent", "bar", Roaming, "topbar-font-percent.txt", SIZE),
    set("bar.no-drag-snap", "bar", Roaming, "topbar-no-drag-snap.txt", FLAG),

    set("buttons.no-search", "buttons", Roaming, "topbar-no-search.txt", FLAG),
    set("buttons.search-pill", "buttons", Roaming, "topbar-search-pill.txt", PICK),
    set("buttons.no-taskview", "buttons", Roaming, "topbar-no-taskview.txt", FLAG),
    set("buttons.no-gear", "buttons", Roaming, "topbar-no-gear.txt", FLAG),
    set("buttons.no-store", "buttons", Roaming, "topbar-no-store.txt", FLAG),
    set("buttons.keyboard", "buttons", Roaming, "topbar-keyboard.txt", FLAG),
    set("buttons.recycle-bin", "buttons", Roaming, "topbar-recycle-bin.txt", FLAG),
    set("buttons.start-first", "buttons", Roaming, "topbar-start-first.txt", FLAG),
    set("buttons.never-combine", "buttons", Roaming, "topbar-never-combine.txt", PICK),
    set("buttons.indicator-style", "buttons", Roaming, "topbar-indicator-style.txt", PICK),
    set("buttons.no-icon-contrast", "buttons", Roaming, "topbar-no-icon-contrast.txt", FLAG),
    set("buttons.no-discord-count", "buttons", Roaming, "topbar-no-discord-count.txt", FLAG),
    set("buttons.attention", "buttons", Roaming, "topbar-attention.txt", PICK),
    set("buttons.menu-click", "buttons", Roaming, "topbar-menu-click.txt", PICK),
    set("buttons.mid-click", "buttons", Roaming, "topbar-mid-click.txt", PICK),
    set("buttons.group-click", "buttons", Roaming, "topbar-group-click.txt", PICK),
    set("buttons.wheel-window", "buttons", Roaming, "topbar-wheel-window.txt", FLAG),
    set("buttons.drag-cancel", "buttons", Roaming, "topbar-drag-cancel.txt", PICK),
    set("buttons.no-kill", "buttons", Roaming, "topbar-no-kill.txt", FLAG),
    set("buttons.no-menu-hints", "buttons", Roaming, "topbar-no-menu-hints.txt", FLAG),
    set("buttons.preview-glass", "buttons", Roaming, "topbar-preview-glass.txt", FLAG),
    set("buttons.preview-delay", "buttons", Roaming, "topbar-preview-delay.txt", PICK),
    set("buttons.menu", "buttons", Roaming, "topbar-barmenu.txt", Lines(200, 60)),
    set("buttons.order", "buttons", Roaming, "topbar-pin-order.txt", Paths(500, 1500)),
    set("buttons.app-colors", "buttons", Roaming, "topbar-app-colors.txt", LowPaths(500, 600)),

    set("tray.all", "tray", Shared, "tray-all.txt", FLAG),
    set("tray.shown", "tray", Roaming, "topbar-tray.txt", Paths(500, 600)),
    set("tray.hidden", "tray", Roaming, "topbar-hide-tray-icons.txt", Paths(500, 600)),
    set("tray.overflow-order", "tray", Roaming, "topbar-overflow-order.txt", Paths(500, 600)),
    set("tray.widget-cpu", "tray", Roaming, "topbar-widget-cpu.txt", PICK),
    set("tray.widget-memory", "tray", Roaming, "topbar-widget-memory.txt", PICK),
    set("tray.widget-gpu", "tray", Roaming, "topbar-widget-gpu.txt", PICK),
    set("tray.widget-network", "tray", Roaming, "topbar-widget-network.txt", PICK),
    set("tray.compact-stats", "tray", Roaming, "topbar-compact-stats.txt", FLAG),
    set("tray.no-toasts", "tray", Roaming, "topbar-no-toasts.txt", FLAG),
    set("tray.no-lang", "tray", Roaming, "topbar-no-lang.txt", FLAG),
    set("tray.no-network", "tray", Roaming, "topbar-no-network.txt", FLAG),
    set("tray.no-low-battery", "tray", Roaming, "topbar-no-low-battery.txt", FLAG),
    set("tray.no-privacy", "tray", Roaming, "topbar-no-privacy.txt", FLAG),
    set("tray.no-charge-animation", "tray", Roaming, "topbar-no-charge-animation.txt", FLAG),
    set("tray.clock", "tray", Roaming, "bar-clock.txt", Clock),
    set("tray.tiles", "tray", Roaming, r"WinRust\tiles.txt", Lines(5, 200)),
    set("tray.tiles-oxid", "tray", Roaming, r"WinRust\tiles-oxid.txt", Lines(5, 200)),

    set("start.grid", "start", Roaming, "topbar-start-grid.txt", PICK),
    set("start.recent", "start", Roaming, "topbar-start-recent.txt", PICK),
    set("start.all-shortcuts", "start", Roaming, "topbar-start-all-shortcuts.txt", FLAG),
    set("start.no-pins", "start", Roaming, "topbar-no-start-pins.txt", FLAG),
    set("start.no-search", "start", Roaming, "topbar-no-start-search.txt", FLAG),
    set("start.power-order", "start", Roaming, "topbar-power-order.txt", PICK),
    set("start.no-power", "start", Roaming, "topbar-no-power.txt", Mark),

    set("island.on", "island", Roaming, "topbar-island.txt", PICK),
    set("island.notch", "island", Roaming, "topbar-island-notch.txt", PICK),
    set("island.slim", "island", Roaming, "topbar-island-slim.txt", FLAG),
    set("island.rest", "island", Roaming, "topbar-island-rest.txt", PICK),
    set("island.quiet", "island", Roaming, "topbar-island-quiet.txt", PICK),
    set("island.keep-open", "island", Roaming, "topbar-island-keep-open.txt", FLAG),
    set("island.stats", "island", Roaming, "topbar-island-stats.txt", FLAG),
    set("island.speed", "island", Roaming, "topbar-island-speed.txt", PICK),
    set("island.delay", "island", Roaming, "topbar-island-delay.txt", PICK),
    set("island.fullscreen", "island", Roaming, "topbar-island-fullscreen.txt", FLAG),
    set("island.alert-size", "island", Roaming, "topbar-island-alert-size.txt", SIZE),

    set("alttab.big", "alttab", Roaming, "topbar-big-alttab.txt", PICK),
    set("alttab.no-hover", "alttab", Roaming, "topbar-no-alttab-hover.txt", FLAG),
    set("alttab.own-display", "alttab", Shared, "alttab-monitor.txt", FLAG),

    set("screens.primary-only", "screens", Roaming, "topbar-primary-only.txt", Mark),
    set("screens.own-windows", "screens", Roaming, "topbar-own-monitor.txt", PICK),
    set("screens.no-start", "screens", Roaming, "topbar-second-no-start.txt", FLAG),
    set("screens.no-pins", "screens", Roaming, "topbar-second-no-pins.txt", FLAG),
    set("screens.no-tray", "screens", Roaming, "topbar-second-no-tray.txt", FLAG),
    set("screens.no-clock", "screens", Roaming, "topbar-second-no-clock.txt", FLAG),

    set("dim.on", "dim", Roaming, "topbar-dim-idle.txt", PICK),
    set("dim.strength", "dim", Roaming, "topbar-dim-strength.txt", SIZE),
    set("dim.delay", "dim", Roaming, "topbar-dim-delay.txt", MS),

    set("shot.no-snip", "shot", Roaming, "topbar-no-snip.txt", FLAG),
    set("shot.prtsc-region", "shot", Roaming, "topbar-prtsc-region.txt", PICK),
    set("shot.prtsc-windows", "shot", Roaming, "topbar-prtsc-windows.txt", FLAG),
    set("shot.key", "shot", Roaming, "topbar-shot-key.txt", Num(0, 0xFFF)),
    set("shot.always", "shot", Roaming, "topbar-shot-always.txt", FLAG),
    set("shot.no-clipboard", "shot", Roaming, "topbar-shot-no-clipboard.txt", FLAG),
    set("shot.no-file", "shot", Roaming, "topbar-shot-no-file.txt", FLAG),
    set("shot.format", "shot", Roaming, "topbar-shot-format.txt", PICK),
    set("shot.quality", "shot", Roaming, "topbar-shot-quality.txt", Num(0, 100)),
    set("shot.lens", "shot", Roaming, "topbar-shot-lens.txt", PICK),
    set("shot.color-rgb", "shot", Roaming, "topbar-shot-color-rgb.txt", FLAG),
    set("shot.hint", "shot", Roaming, "topbar-shot-hint.txt", PICK),
    set("shot.buttons", "shot", Roaming, "topbar-snip-buttons.txt", Lines(100, 300)),
    set("shot.mode", "shot", Roaming, "topbar-snip-mode.txt", Lines(1, 40)),
    set("shot.name", "shot", Roaming, "topbar-shot.txt", Keys(&["name"])),
    set("shot.record-no-sound", "shot", Roaming, "topbar-record-no-sound.txt", FLAG),

    set("shortcuts", "shortcuts", Roaming, r"WinRust\shortcuts.txt", Lines(1000, 200)),

    set("night.warmth", "night", User, r"Software\WinRust\NightLight\LastKelvin", Dword(1000, 6500)),
    set("night.from", "night", User, r"Software\WinRust\NightLight\SchedFrom", Dword(0, 1439)),
    set("night.to", "night", User, r"Software\WinRust\NightLight\SchedTo", Dword(0, 1439)),

    set("explorer.folders-mixed", "explorer", Roaming, r"rust-explorer\folders-mixed", Mark),
    set("explorer.single-window", "explorer", Roaming, r"rust-explorer\single-window", Mark),
    set("explorer.auto-folder-sizes", "explorer", Roaming, r"rust-explorer\auto-folder-sizes", Mark),
    set("explorer.zip-default-app", "explorer", Roaming, r"rust-explorer\zip-default-app", Mark),
    set("explorer.full-menu", "explorer", Roaming, r"rust-explorer\full-menu", Mark),
    set("explorer.group-by-date", "explorer", Roaming, r"rust-explorer\group-by-date", Mark),
    set("explorer.group-by-date-off", "explorer", Roaming, r"rust-explorer\group-by-date-off", Mark),
    set("explorer.group-by-type", "explorer", Roaming, r"rust-explorer\group-by-type", Mark),
    set("explorer.group-by-type-downloads", "explorer", Roaming, r"rust-explorer\group-by-type-downloads", Mark),
    set("explorer.show-hidden", "explorer", Roaming, r"rust-explorer\show-hidden", Mark),
    set("explorer.no-hover-preview", "explorer", Roaming, r"rust-explorer\no-hover-preview", Mark),
    set("explorer.details-pane", "explorer", Roaming, r"rust-explorer\details-pane", Mark),
    set("explorer.details-pane-width", "explorer", Roaming, r"rust-explorer\details-pane-w", SIZE),
    set("explorer.nav-width", "explorer", Roaming, r"rust-explorer\nav.txt", SIZE),
    set("explorer.split-pane", "explorer", Roaming, r"rust-explorer\split-pane", SIZE),
    set("explorer.compact", "explorer", Roaming, r"WinRust\folder-compact", Mark),
    set("explorer.style", "explorer", Roaming, r"WinRust\folder-style.txt", Word(OWN)),
    set("explorer.thumbs", "explorer", Roaming, r"WinRust\folder-thumbs", Mark),
    set("explorer.thumb-size", "explorer", Roaming, r"WinRust\folder-thumb-size.txt", SIZE),
    set("explorer.no-onedrive", "explorer", Roaming, r"WinRust\quick-access-onedrive-hidden.txt", Mark),

    set("desktop.icons-hidden", "desktop", Roaming, r"WinRust\desktop-icons-hidden.txt", Mark),
    set("desktop.small-icons", "desktop", Roaming, r"WinRust\small-icons", Mark),
    set("desktop.menu-theme", "desktop", Roaming, r"WinRust\desktop-menu-theme.txt", Mark),
    set("desktop.scale", "desktop", Roaming, r"WinRust\desktop-scale.txt", SIZE),
    set("desktop.label-size", "desktop", Roaming, r"WinRust\desktop-label-size.txt", SIZE),
    set("desktop.bin-hidden", "desktop", Roaming, r"WinRust\desktop-bin-hidden.txt", Mark),
    set("desktop.show-on-primary", "desktop", Roaming, "winrust-desktop-primary.txt", Mark),
    set("desktop.windows-settings", "desktop", Roaming, "winrust-settings-native.txt", Mark),
    set("desktop.photo-viewer", "desktop", Roaming, r"WinRust\photoview.txt", Lines(100, 200)),

    set("search.excluded", "search", Roaming, r"WinRust\search-exclude.txt", Paths(1000, 1000)),
    // x, y, w and h of the same file are the window's place on this PC's displays
    set("tasks.options", "tasks", Roaming, r"rtaskmgr\settings.ini", Keys(&["view", "psort", "desc", "to_tray", "tray_asked", "theme", "netproc", "gputemp", "cpugraph", "kerneltimes", "summary", "speed", "colw"])),
    set("tasks.rules", "tasks", Roaming, r"rtaskmgr\settings.ini", Keys(&["rule"])),
    set("notepad.view", "notepad", Roaming, r"WinRust\notepad.txt", Keys(&["wrap", "numbers", "colours"])),
    set("color.options", "color", Roaming, r"WinRust\color-picker.txt", Lines(100, 100)),
    set("color.history", "color", Roaming, r"WinRust\colors.txt", Lines(500, 200)),
    // `scanner=`, `scanner-name=` and `scan=` belong to a device in this PC's network
    set("pdf.options", "pdf", Roaming, r"WinRust\pdf.txt", Keys(&["fit", "contents", "night", "straight", "skip-empty"])),
    // where the notebooks are, and the page that was open last, belong to this PC
    set("notes.options", "notes", Roaming, r"WinRust\notes.txt", Keys(&["side", "zoom", "notebooks", "headings"])),
    // its `monitor=` lines belong to displays of this PC
    set("convert.choices", "convert", Roaming, r"WinRust\convert-presets.txt", Lines(3000, 2100)),
    set("awake.options", "awake", Roaming, r"WinRust\awake.txt", Keys(&["mode", "time", "rate", "screen", "battery"])),
    set("windows.options", "windows", Roaming, r"WinRust\windows.txt", Keys(&["frames", "missing"])),
    set("video.options", "video", Roaming, r"WinRust\wallpaper.txt", Keys(&["volume", "speed", "fit", "pause"])),
    set("privacy.records", "privacy", Roaming, r"WinRust\records.txt", Lines(200, 100)),
    set("privacy.notepad-forgets", "privacy", Local, r"WinRust\notepad-session\disabled.txt", Mark),

    set("start-program", "start-program", Roaming, "topbar-start-program.txt", Paths(1, 2000)),
    set("start-pins", "start-pins", Roaming, "topbar-start.txt", Paths(500, 1000)),
    set("share", "share", Roaming, r"WinRust\share.txt", Paths(200, 2000)),
    set("folder-program", "folder-program", Roaming, r"rust-explorer\folder-program.txt", Paths(1, 1000)),
    // a \\server\share among them is asked for the user's sign-in as soon as it is looked at
    set("quick-access", "quick-access", Roaming, r"WinRust\rust-explorer-pins.txt", Paths(500, 1000)),
    set("shot-folder", "shot-folder", Roaming, "topbar-shot.txt", KeyPaths(&["folder"])),
    set("video-file", "video-file", Roaming, r"WinRust\wallpaper.txt", KeyPaths(&["video"])),

    set("reminders", "reminders", Roaming, "topbar-reminders.txt", Lines(5000, 2000)),
    set("days", "days", Roaming, "topbar-days.txt", Lines(5000, 500)),
    set("calendars", "calendars", Roaming, "topbar-ics.txt", Paths(100, 1000)),
    set("search-pins", "search-pins", Roaming, r"WinRust\search-pins.txt", Paths(500, 1000)),
];

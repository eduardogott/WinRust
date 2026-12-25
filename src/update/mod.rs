//! Automatic updates without a UAC prompt: a scheduled task runs `WinRust.exe autoupdate watch` as SYSTEM every hour.
//! It reads the latest release's signed manifest (manifest.rs), downloads only the exes whose hash differs from the
//! installed copy, checks each against the manifest and swaps it in. Nothing new is installed and no setting is changed:
//! only files that are already in Program Files get replaced.
//!
//! A running exe cannot be overwritten but can be renamed: the old one becomes `<name>.exe.old` (deleted on the next run)
//! and the new one is used from the program's next start (sign-in, reboot, or when rs-shell restarts it).
use crate::*;
mod engine;
mod go_back;
mod manifest;
mod previous;
mod schedule;
mod swap;
use engine::{ReleaseConfig, ReleaseTransport, apply_targets, check_release, combine_outcomes, available_version, needs_update};
use i18n::install::{ARP_KEY as ARP, autoupdate_enabled, home, self_exe, version_file};
use manifest::{marker_outdated, sha256_hex, ver};

pub(crate) const BASE: &str = i18n::repo::RELEASES;
const TASK: &str = "WinRust-update";
const UPDATER_LNK: &str = "WinRust Updater";

mod apply;
mod locks;
mod settings;
mod release_targets;
mod watch;

use apply::*;
use go_back::*;
use locks::*;
use settings::*;
use release_targets::*;
use watch::*;

pub(crate) use apply::{autoupdate, autoupdate_apply};
pub(crate) use go_back::{go_back, keep_previous, release_hold};
pub(crate) use settings::{
    manual_check, probe_latest, set_autoupdate, set_notify_only, sync_updater_presence,
    tracked_version, updater_sync,
};
pub(crate) use release_targets::StaleCheck;
pub(crate) use watch::{
    NEWER, autoupdate_watch, current, internet_online, look_for_update, NOTIFY_SUPPRESSED,
};

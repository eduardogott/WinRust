//! The rows of the per-app volume from Windows' audio sessions: a program may have several (a browser has one per tab
//! process), they show and move as one.

use super::{Icon, Row};
use std::sync::Arc;

/// One audio session, as the worker read it.
pub(super) struct Part {
    pub(super) key: String, // sessions with the same key are one row; empty: the system sounds
    pub(super) name: String,
    pub(super) icon: Option<Arc<Icon>>,
    pub(super) level: f32,
    pub(super) muted: bool,
}

pub(super) fn percent(level: f32) -> i32 {
    (level.clamp(0.0, 1.0) * 100.0).round() as i32 // NaN becomes 0
}

/// One row per program: as loud as its loudest session, muted when all are. System sounds last, as in Windows' mixer
/// they have a place of their own; the rest by name, so a row does not jump while it is dragged.
pub(super) fn rows(parts: Vec<Part>) -> Vec<Row> {
    let mut v: Vec<Row> = vec![];
    for p in parts {
        let level = percent(p.level);
        match v.iter_mut().find(|r| r.key == p.key) {
            Some(r) => {
                r.level = r.level.max(level);
                r.muted &= p.muted;
                r.icon = r.icon.take().or(p.icon);
            }
            None => v.push(Row { key: p.key, name: p.name, icon: p.icon, level, muted: p.muted }),
        }
    }
    v.sort_by_cached_key(|r| (r.key.is_empty(), r.name.to_lowercase(), r.key.clone()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(key: &str, name: &str, level: f32, muted: bool) -> Part {
        Part { key: key.into(), name: name.into(), icon: None, level, muted }
    }

    #[test]
    fn sessions_of_a_program_are_one_row() {
        let v = rows(vec![part("", "System sounds", 1.0, false), part("b", "Zoom", 0.5, true), part("a", "browser", 0.2, true), part("a", "browser", 0.65, false)]);
        let seen: Vec<_> = v.iter().map(|r| (r.name.as_str(), r.level, r.muted)).collect();
        assert_eq!(seen, [("browser", 65, false), ("Zoom", 50, true), ("System sounds", 100, false)]);
    }

    #[test]
    fn nonsense_levels_stay_in_range() {
        assert_eq!([f32::NAN, -1.0, 7.0, 0.004, 0.996].map(percent), [0, 0, 100, 0, 100]);
    }
}

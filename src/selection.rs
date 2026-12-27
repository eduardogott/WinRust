//! Default component selection for the installer window and `install all`.

pub(crate) const RUST_EXPLORER: &str = "rust-explorer";

pub(crate) fn selected_by_default(name: &str, installed: bool) -> bool {
    name != RUST_EXPLORER || installed
}

/// Resolve explicit names and "all" in installer table order, regardless of the argument order.
pub(crate) fn install_order<'a, I: Iterator<Item = usize>>(
    names: &[&'a str],
    defaults: impl Fn() -> I,
    find: impl Fn(&str) -> Option<usize>,
) -> Result<Vec<usize>, &'a str> {
    let mut indices = Vec::new();
    for &name in names {
        if name == "all" {
            indices.extend(defaults());
        } else {
            indices.push(find(name).ok_or(name)?);
        }
    }
    indices.sort_unstable();
    indices.dedup();
    Ok(indices)
}

/// What the window's button does with the switches: (to remove, to install). A switch says "I want this installed", so
/// only the difference is touched. `rows` is in install order; removal runs backwards (rust-explorer before topbar).
pub(crate) fn plan(rows: &[usize], installed: impl Fn(usize) -> bool, wanted: impl Fn(usize) -> bool) -> (Vec<usize>, Vec<usize>) {
    let remove = rows.iter().rev().copied().filter(|&i| installed(i) && !wanted(i)).collect();
    let install = rows.iter().copied().filter(|&i| !installed(i) && wanted(i)).collect();
    (remove, install)
}

/// Of the two bars `install all` takes one: Smooth, unless topbar is there already or Windows 10 leaves no choice.
pub(crate) fn other_bar(name: &str, win11: bool, topbar: bool) -> bool {
    name == if win11 && !topbar { "topbar" } else { "smooth" }
}

/// The switches that one drags along: rust-explorer needs topbar, and there is only one bar, so Smooth and those two
/// push each other off.
pub(crate) fn linked(name: &str, on: bool) -> &'static [(&'static str, bool)] {
    match (name, on) {
        (RUST_EXPLORER, true) => &[("topbar", true), ("smooth", false)],
        ("topbar", true) => &[("smooth", false)],
        ("smooth", true) => &[("topbar", false), (RUST_EXPLORER, false)],
        ("topbar", false) => &[(RUST_EXPLORER, false)],
        _ => &[],
    }
}

/// Switches and how they stand; no click drags more than two along.
pub(crate) type Switches = [Option<(usize, bool)>; 2];

/// What the last linked click changed besides itself: what was clicked, and the others as they were before.
pub(crate) type Dragged = Option<(usize, Switches)>;

/// The other switches to set after `i` was clicked, and what to remember. A second click on `i` puts back what the first
/// one dragged along: without it, topbar off and on again left the Explorer replacement marked for removal.
pub(crate) fn drag(memory: Dragged, i: usize, links: &[(usize, bool)], ticked: impl Fn(usize) -> bool) -> (Switches, Dragged) {
    if let Some((_, before)) = memory.filter(|m| m.0 == i) {
        return (before, None);
    }
    let mut set = Switches::default();
    let changed = links.iter().filter(|&&(o, v)| ticked(o) != v);
    set.iter_mut().zip(changed).for_each(|(s, &c)| *s = Some(c));
    if set[0].is_some() {
        return (set, Some((i, set.map(|s| s.map(|(o, v)| (o, !v))))));
    }
    (set, memory.filter(|(_, before)| before.iter().flatten().all(|&(o, _)| o != i))) // the user decided about a dragged one
}

/// Which installed plugins `update all` refreshes: bulk components only, never extras (debloat/purge would re-apply).
pub(crate) fn updatable_all(plugins: impl IntoIterator<Item = (usize, bool, bool, bool)>) -> Vec<usize> {
    plugins.into_iter().filter(|&(_, has_actions, bulk, installed)| has_actions && bulk && installed).map(|(i, ..)| i).collect()
}

/// Whether `update <plugin>` must require `--yes` and print the plugin's warning first.
pub(crate) fn update_needs_yes(bulk: bool) -> bool {
    !bulk
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum UpdateAction { Confirm, RefreshPurge, RefreshDebloat, Install }

pub(crate) fn update_action(name: &str, bulk: bool, yes: bool) -> UpdateAction {
    if update_needs_yes(bulk) && !yes { return UpdateAction::Confirm; }
    // These installers invoke --apply. An update may replace the tool but must not run it.
    match name {
        "purge" => UpdateAction::RefreshPurge,
        "debloat" => UpdateAction::RefreshDebloat,
        _ => UpdateAction::Install,
    }
}

/// The tools that replace nothing in Windows: the window installs them without questions.
pub(crate) fn replaces_nothing(name: &str) -> bool {
    matches!(name, "wiztree" | "photoview" | "rust-settings" | "rust-manual")
}

/// What the window has picked when it opens: what is installed, and on a system without WinRust the tools that replace nothing.
pub(crate) fn preselected(name: &str, installed: bool, fresh: bool) -> bool {
    installed || (fresh && replaces_nothing(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_order_expands_defaults_and_deduplicates_in_table_order() {
        let plugins = ["rust-search", "topbar", RUST_EXPLORER, "purge"];
        let defaults = || [0, 1].into_iter();
        let find = |name: &str| plugins.iter().position(|&plugin| plugin == name);
        assert_eq!(install_order(&[RUST_EXPLORER, "all", "topbar"], defaults, find), Ok(vec![0, 1, 2]));
        assert_eq!(install_order(&["purge", "unknown"], defaults, find), Err("unknown"));
    }

    #[test]
    fn plan_touches_only_the_difference() {
        // 0 installed+wanted, 1 installed+unwanted, 2 new+wanted, 3 new+unwanted, 4 installed+unwanted
        let inst = [true, true, false, false, true];
        let want = [true, false, true, false, false];
        let (rm, add) = plan(&[0, 1, 2, 3, 4], |i| inst[i], |i| want[i]);
        assert_eq!(rm, vec![4, 1]); // backwards
        assert_eq!(add, vec![2]);
    }

    #[test]
    fn explorer_and_topbar_go_together_and_there_is_one_bar() {
        assert_eq!(linked(RUST_EXPLORER, true), [("topbar", true), ("smooth", false)]);
        assert_eq!(linked("topbar", false), [(RUST_EXPLORER, false)]);
        assert_eq!(linked("topbar", true), [("smooth", false)]);
        assert_eq!(linked("smooth", true), [("topbar", false), (RUST_EXPLORER, false)]);
        assert!(linked("smooth", false).is_empty() && linked(RUST_EXPLORER, false).is_empty());
        for (win11, topbar, not) in [(true, false, "topbar"), (true, true, "smooth"), (false, false, "smooth"), (false, true, "smooth")] {
            let left: Vec<_> = ["topbar", "smooth", "rust-search"].into_iter().filter(|n| !other_bar(n, win11, topbar)).collect();
            assert!(left.len() == 2 && !left.contains(&not), "{win11} {topbar}");
        }
    }

    #[test]
    fn a_second_click_puts_the_dragged_switches_back() {
        // 0 = topbar, 1 = explorer, both on: topbar off drags explorer off, topbar on brings it back
        let (set, memory) = drag(None, 0, &[(1, false)], |_| true);
        assert_eq!((set, memory), ([Some((1, false)), None], Some((0, [Some((1, true)), None]))));
        assert_eq!(drag(memory, 0, &[(2, false)], |_| false), ([Some((1, true)), None], None));
        // an unrelated click keeps the memory, a click on the dragged one drops it
        assert_eq!(drag(memory, 5, &[], |_| false), ([None; 2], memory));
        assert_eq!(drag(memory, 1, &[(0, true)], |_| false), ([Some((0, true)), None], Some((1, [Some((0, false)), None]))));
        assert_eq!(drag(memory, 1, &[], |_| false), ([None; 2], None));
        // nothing was dragged: nothing to put back
        assert_eq!(drag(None, 0, &[(1, false)], |_| false), ([None; 2], None));
        // 2 = Smooth: on pushes both off, off again brings both back
        let (set, memory) = drag(None, 2, &[(0, false), (1, false)], |_| true);
        assert_eq!(set, [Some((0, false)), Some((1, false))]);
        assert_eq!(drag(memory, 2, &[], |_| false), ([Some((0, true)), Some((1, true))], None));
    }

    #[test]
    fn fresh_install_does_not_replace_explorer_by_default() {
        assert!(!selected_by_default(RUST_EXPLORER, false));
        assert!(selected_by_default("topbar", false));
        assert!(selected_by_default("rust-search", false));
    }

    #[test]
    fn existing_rust_explorer_is_selected_for_gui_updates() {
        assert!(selected_by_default(RUST_EXPLORER, true));
    }

    #[test]
    fn window_starts_as_the_system_is_and_a_fresh_one_with_harmless_tools() {
        for name in ["rust-search", "rtaskmgr-win32", "topbar", RUST_EXPLORER, "debloat", "purge", "future-plugin"] {
            assert!(!preselected(name, false, true), "{name}");
            assert!(preselected(name, true, false), "{name}");
        }
        for name in ["wiztree", "photoview", "rust-settings", "rust-manual"] {
            assert!(preselected(name, false, true), "{name}");
            assert!(!preselected(name, false, false), "{name}"); // removed on purpose earlier: not picked again
        }
    }

    #[test]
    fn explicit_cleanup_updates_never_apply_cleanup() {
        use UpdateAction::*;
        for (name, action) in [("purge", RefreshPurge), ("debloat", RefreshDebloat)] {
            assert_eq!(update_action(name, false, false), Confirm);
            assert_eq!(update_action(name, false, true), action);
        }
        assert_eq!(update_action("topbar", true, false), Install);
        assert_eq!(update_action("extra", false, false), Confirm);
        assert_eq!(update_action("extra", false, true), Install);
    }

    #[test]
    fn update_all_skips_non_bulk_extras_and_single_extra_needs_yes() {
        // (index, has_actions, bulk, installed)
        let plugins = [
            (0, true, true, true),    // bulk installed -> updated
            (1, true, true, false),   // bulk not installed -> skipped
            (2, false, true, true),   // stub -> skipped
            (3, true, false, true),   // debloat / purge installed -> skipped by `update all`
        ];
        assert_eq!(updatable_all(plugins), vec![0]);
        assert!(!update_needs_yes(true));
        assert!(update_needs_yes(false));
    }
}

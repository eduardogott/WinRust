//! rust-search and Windows' own search: what the switch in the component's settings says and what follows from it.
//! Pure (test target `install-search`); the changes themselves are in search.rs.

#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Change {
    /// Not installed: there is nothing to change yet.
    Nothing,
    /// Switch Windows Search off, every old value in the journal first.
    Block,
    /// Play the journal back; with nothing in it, nothing happens.
    GiveBack,
}

/// Whether the stored switch keeps Windows Search on. Only an explicit 0 switches it off: no value = on.
pub(crate) fn keeps(value: Option<u32>) -> bool {
    value != Some(0)
}

/// What an install or update (`installed` = true), or a click on the switch, has to do.
pub(crate) fn change(value: Option<u32>, installed: bool) -> Change {
    match (installed, keeps(value)) {
        (false, _) => Change::Nothing,
        (true, true) => Change::GiveBack,
        (true, false) => Change::Block,
    }
}

/// What the switch shows. `blocked`: the SearchHost block is in the registry. Without a stored choice an install from when
/// off was the default still has it until an update, and the automatic update only replaces programs.
pub(crate) fn shown_on(value: Option<u32>, blocked: bool) -> bool {
    value.map_or(!blocked, |v| keeps(Some(v)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_explicit_zero_switches_windows_search_off() {
        assert!(keeps(None));
        assert!(!keeps(Some(0)));
        assert!(keeps(Some(1)));
    }

    #[test]
    fn an_install_blocks_only_when_switched_off() {
        assert_eq!(change(None, true), Change::GiveBack);
        assert_eq!(change(Some(0), true), Change::Block);
        assert_eq!(change(Some(1), true), Change::GiveBack);
        for value in [None, Some(0), Some(1)] {
            assert_eq!(change(value, false), Change::Nothing);
        }
    }

    #[test]
    fn the_switch_shows_an_old_block_until_it_is_lifted() {
        assert!(shown_on(None, false));
        assert!(!shown_on(None, true));
        for blocked in [false, true] {
            assert!(!shown_on(Some(0), blocked));
            assert!(shown_on(Some(1), blocked));
        }
    }
}

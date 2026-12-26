//! When Microsoft Pinyin needs its older engine: only on Windows 10, only where someone types with it, and only when nobody
//! has chosen an engine already. A test target of its own (Cargo.toml).

/// The id of Microsoft Pinyin among a user's input methods (`Control Panel\International\User Profile\<language>`).
const PINYIN: &str = "{81d4e9c9-1d3b-41bc-9e6c-4b40bf79e35e}";

/// `methods`: `reg query /s` of the user's input methods. `chosen`: the policy has a value.
pub fn needed(build: u32, methods: &str, chosen: bool) -> bool {
    // on Windows 11 the list belongs to another program; before 19041 the older engine is the only one
    (19041..22000).contains(&build) && !chosen && methods.to_ascii_lowercase().contains(PINYIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const USED: &str = "    0804:{81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E}{FA550B04-5AD7-411F-A5AC-CA038EC515D7}    REG_DWORD    0x1\r\n";

    #[test]
    fn only_windows_10_with_pinyin_and_no_choice_made() {
        assert!(needed(19044, USED, false) && needed(19041, USED, false));
        assert!(!needed(19044, "    0409:00000409    REG_DWORD    0x1", false));
        assert!(!needed(19044, USED, true));
        assert!([0, 17763, 22000, 26100].iter().all(|&b| !needed(b, USED, false)));
    }
}

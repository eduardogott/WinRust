//! Version, size and install date of an installed program, formatted for the Apps list (#357, #2080).

use winrust_common::programs::{date_text, size_text};

/// The parts of one program's row value that it registered; unknown parts stay out.
pub(super) fn info_text(version: &str, kb: u32, date: &str) -> String {
    [version.to_string(), size_text(kb), date_text(date)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_shows_only_the_fields_the_program_registered() {
        assert_eq!(info_text("1.2.3", 5734, "20261013"), "1.2.3 · 5.6 MB · 2026-10-13");
        assert_eq!(info_text("", 5734, "20261013"), "5.6 MB · 2026-10-13");
        assert_eq!(info_text("1.2.3", 0, "20261013"), "1.2.3 · 2026-10-13");
        assert_eq!(info_text("1.2.3", 5734, ""), "1.2.3 · 5.6 MB");
        assert_eq!(info_text("1.2.3", 0, ""), "1.2.3");
        assert_eq!(info_text("", 0, "20261013"), "2026-10-13");
        assert_eq!(info_text("", 0, ""), "");
    }
}

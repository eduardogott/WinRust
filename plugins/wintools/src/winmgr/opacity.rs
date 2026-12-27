//! How opaque a window is made, in percent, and how its former state is written on the window itself.
pub const LEAST: u8 = 30;
pub const FULL: u8 = 100;
const STEP: u8 = 10;

/// The next ten up (`more` opaque) or down, within 30..=100.
pub fn step(now: u8, more: bool) -> u8 {
    let now = now.min(FULL);
    let next = if more { (now / STEP + 1) * STEP } else { now.saturating_sub(1) / STEP * STEP };
    next.clamp(LEAST, FULL)
}

pub fn alpha(percent: u8) -> u8 {
    ((percent.min(FULL) as u32 * 255 + 50) / 100) as u8
}

pub fn percent(alpha: u8) -> u8 {
    ((alpha as u32 * 100 + 127) / 255) as u8
}

/// What a window was before we made it see-through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Former {
    pub layered: bool,
    /// LWA_COLORKEY (1) and LWA_ALPHA (2).
    pub flags: u8,
    pub alpha: u8,
    /// A COLORREF, 24 bits.
    pub key: u32,
}

impl Former {
    /// Never 0: a window property of 0 is one that is not there.
    pub fn encode(self) -> u64 {
        1 | (self.layered as u64) << 1 | ((self.flags & 3) as u64) << 2 | (self.alpha as u64) << 4 | ((self.key & 0xFF_FFFF) as u64) << 12
    }

    pub fn decode(v: u64) -> Option<Former> {
        (v & 1 == 1 && v >> 36 == 0).then_some(Former { layered: v & 2 != 0, flags: (v >> 2) as u8 & 3, alpha: (v >> 4) as u8, key: (v >> 12) as u32 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stay_between_thirty_and_a_hundred() {
        assert_eq!(step(100, false), 90);
        assert_eq!(step(95, false), 90);
        assert_eq!(step(90, false), 80);
        assert_eq!(step(30, false), 30);
        assert_eq!(step(5, false), 30);
        assert_eq!(step(30, true), 40);
        assert_eq!(step(95, true), 100);
        assert_eq!(step(100, true), 100);
        assert_eq!(step(255, true), 100);
    }

    #[test]
    fn percent_and_alpha_agree() {
        for p in LEAST..=FULL {
            assert_eq!(percent(alpha(p)), p);
        }
        assert_eq!((alpha(100), alpha(200)), (255, 255));
    }

    #[test]
    fn the_former_state_survives() {
        for f in [Former { layered: false, flags: 0, alpha: 0, key: 0 }, Former { layered: true, flags: 3, alpha: 255, key: 0xFF00FF }] {
            assert_eq!(Former::decode(f.encode()), Some(f));
        }
        assert_eq!(Former::decode(0), None);
        assert_eq!(Former::decode(u64::MAX), None);
    }
}

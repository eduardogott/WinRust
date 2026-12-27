//! The speed test: how much, where, and the numbers. Pure; the reading and writing is in run.rs.

pub const SIZES_MB: [u64; 3] = [256, 1024, 4096];
const GIB: u64 = 1 << 30;

/// A test file of `size` bytes must leave at least a twentieth of the drive (and 1 GiB) free.
pub fn room(free: u64, total: u64, size: u64) -> bool {
    free.checked_sub(size).is_some_and(|left| left >= (total / 20).max(GIB))
}

/// Block numbers to jump between, the same for every run (xorshift).
pub struct Jumps(u64);

impl Jumps {
    pub fn new() -> Self {
        Jumps(0x9E37_79B9_7F4A_7C15)
    }

    pub fn number(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Where to read or write `block` bytes within `size`, on a multiple of it.
    pub fn offset(&mut self, size: u64, block: u64) -> u64 {
        self.number() % (size / block).max(1) * block
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rate {
    pub mb_per_s: f64,
    pub per_second: f64,
}

pub fn rate(bytes: u64, block: u64, seconds: f64) -> Rate {
    let seconds = seconds.max(1e-6);
    Rate { mb_per_s: bytes as f64 / 1e6 / seconds, per_second: (bytes / block.max(1)) as f64 / seconds }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_almost_full_drive_is_refused() {
        assert!(room(100 * GIB, 500 * GIB, GIB));
        assert!(!room(26 * GIB, 500 * GIB, 4 * GIB));
        assert!(!room(GIB, 8 * GIB, 2 * GIB) && !room(1500 << 20, 8 * GIB, 1 << 30));
    }

    #[test]
    fn jumps_stay_inside_and_on_blocks() {
        let mut j = Jumps::new();
        for _ in 0..1000 {
            let o = j.offset(1 << 20, 4096);
            assert!(o & 4095 == 0 && o < 1 << 20);
        }
        assert_eq!(j.offset(10, 4096), 0);
        assert_eq!(rate(4_096_000, 4096, 2.0), Rate { mb_per_s: 2.048, per_second: 500.0 });
    }
}

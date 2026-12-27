//! The numbers of a speed test out of the raw measurements. Pure.

pub fn mbit(bytes: u64, secs: f64) -> f64 {
    if secs > 0.0 { bytes as f64 * 8.0 / 1e6 / secs } else { 0.0 }
}

/// The speed of one direction from (seconds since its start, Mbit/s) samples: the warm-up (slow start, connecting) is left out,
/// then the slowest fifth and the fastest tenth, which are stalls and buffers emptying.
pub fn steady(samples: &[(f64, f64)], warmup: f64) -> Option<f64> {
    let mut kept: Vec<f64> = samples.iter().filter(|s| s.0 > warmup).map(|s| s.1).collect();
    if kept.len() < 5 {
        // a fast line reached its cap before the warm-up was over
        kept = samples.iter().skip(samples.len() / 4).map(|s| s.1).collect();
    }
    kept.retain(|v| v.is_finite() && *v >= 0.0);
    if kept.is_empty() {
        return None;
    }
    kept.sort_by(f64::total_cmp);
    let (low, high) = (kept.len() / 5, kept.len() / 10);
    let middle = &kept[low..kept.len() - high];
    Some(middle.iter().sum::<f64>() / middle.len() as f64)
}

/// (ping, jitter) in ms: the median, and the mean change from one answer to the next.
pub fn ping_jitter(times: &[f64]) -> Option<(f64, f64)> {
    if times.is_empty() {
        return None;
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    let median = if sorted.len() % 2 == 1 { sorted[mid] } else { (sorted[mid - 1] + sorted[mid]) / 2.0 };
    let jitter = if times.len() < 2 { 0.0 } else { times.windows(2).map(|p| (p[1] - p[0]).abs()).sum::<f64>() / (times.len() - 1) as f64 };
    Some((median, jitter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_up_and_outliers_are_left_out() {
        let mut s: Vec<(f64, f64)> = (1..=50).map(|i| (i as f64 * 0.2, if i <= 10 { 1.0 } else { 100.0 })).collect();
        (s[20].1, s[30].1) = (0.0, 9000.0);
        assert_eq!(steady(&s, 2.0), Some(100.0));
    }

    #[test]
    fn a_short_run_still_has_a_speed() {
        let s = [(0.2, 10.0), (0.4, 800.0), (0.6, 800.0), (0.8, 800.0)];
        assert_eq!(steady(&s, 2.0), Some(800.0));
        assert_eq!(steady(&[(0.2, 7.0)], 2.0), Some(7.0));
        assert_eq!(steady(&[], 2.0), None);
        assert_eq!(steady(&[(3.0, f64::NAN)], 2.0), None);
    }

    #[test]
    fn ping_is_the_median() {
        assert_eq!(ping_jitter(&[10.0, 14.0, 12.0, 200.0]), Some((13.0, (4.0 + 2.0 + 188.0) / 3.0)));
        assert_eq!(ping_jitter(&[5.0]), Some((5.0, 0.0)));
        assert_eq!(ping_jitter(&[]), None);
        assert_eq!((mbit(1_000_000, 1.0), mbit(1, 0.0)), (8.0, 0.0));
    }
}

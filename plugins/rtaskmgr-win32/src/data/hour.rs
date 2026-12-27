//! The last hour, a point every 10 s: what was used and which programs used it. In memory only. No Windows calls.
use std::collections::{HashMap, VecDeque};

pub const STEP: f64 = 10.0;
pub const SPAN: f64 = 3600.0;
/// The memory stays bounded however the ticks come: points, programs per resource, letters of a name.
const POINTS: usize = 360;
const TOP: usize = 3;
const NAME: usize = 48;

/// The order of every `[_; 5]` here.
pub const CPU: usize = 0;
pub const MEM: usize = 1;
pub const DISK: usize = 2;
pub const NET: usize = 3;
pub const GPU: usize = 4;
/// Below this a program did nothing worth naming: %, bytes, bytes/s, bytes/s, %.
const QUIET: [f64; 5] = [0.5, 1.0, 10_240.0, 1024.0, 0.5];

pub struct Point {
    /// Seconds since the task manager started.
    pub at: f64,
    /// Hours, minutes, seconds of the clock.
    pub clock: (u16, u16, u16),
    /// CPU %, memory %, disk busy %, network bytes/s, GPU %.
    pub total: [f32; 5],
    /// The busiest programs, most first: CPU %, memory bytes, disk bytes/s, network bytes/s, GPU %.
    pub top: [Vec<(Box<str>, f32)>; 5],
}

#[derive(Default)]
pub struct Hour {
    pub points: VecDeque<Point>,
    secs: f64,
    total: [f64; 5],
    by: HashMap<String, [f64; 5]>,
}

impl Hour {
    /// One reading that stands for `dt` seconds. `procs`: every process with its five numbers; those of one name are added up.
    pub fn feed<'a>(&mut self, now: f64, dt: f64, total: [f32; 5], procs: impl Iterator<Item = (&'a str, [f64; 5])>, clock: impl FnOnce() -> (u16, u16, u16)) {
        self.secs += dt;
        for (sum, v) in self.total.iter_mut().zip(total) {
            *sum += f64::from(v) * dt;
        }
        for (name, values) in procs {
            let sums = match self.by.get_mut(name) {
                Some(s) => s,
                None => self.by.entry(name.to_string()).or_default(),
            };
            for (sum, v) in sums.iter_mut().zip(values) {
                *sum += v * dt;
            }
        }
        // a tick is rarely exactly on time
        if self.secs < STEP - 0.25 {
            return;
        }
        let secs = self.secs;
        let top = std::array::from_fn(|r| {
            let mut best: Vec<(&str, f64)> = Vec::with_capacity(TOP + 1);
            for (name, sums) in &self.by {
                let v = sums[r] / secs;
                if v >= QUIET[r] {
                    let at = best.partition_point(|b| b.1 > v || (b.1 == v && b.0 < name.as_str()));
                    if at < TOP {
                        best.insert(at, (name, v));
                        best.truncate(TOP);
                    }
                }
            }
            best.into_iter().map(|(n, v)| (n.chars().take(NAME).collect::<String>().into_boxed_str(), v as f32)).collect()
        });
        self.points.push_back(Point { at: now, clock: clock(), total: self.total.map(|t| (t / secs) as f32), top });
        (self.secs, self.total) = (0.0, [0.0; 5]);
        self.by.clear();
        while self.points.len() > POINTS || self.points.front().is_some_and(|p| now - p.at > SPAN) {
            self.points.pop_front();
        }
    }

    /// The point nearest to `at`.
    pub fn nearest(&self, at: f64) -> Option<usize> {
        let after = self.points.partition_point(|p| p.at < at);
        [after.checked_sub(1), Some(after).filter(|&i| i < self.points.len())].into_iter().flatten().min_by(|&a, &b| (self.points[a].at - at).abs().total_cmp(&(self.points[b].at - at).abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(h: &mut Hour, now: f64, dt: f64, cpu: f32, procs: &[(&str, [f64; 5])]) {
        h.feed(now, dt, [cpu, 0.0, 0.0, 0.0, 0.0], procs.iter().copied(), || (1, 2, 3));
    }

    #[test]
    fn ten_seconds_make_a_point_with_the_busiest_programs() {
        let mut h = Hour::default();
        let p = |n: &'static str, cpu: f64| (n, [cpu, 0.0, 0.0, 0.0, 0.0]);
        feed(&mut h, 5.0, 5.0, 10.0, &[p("a", 4.0), p("a", 4.0), p("b", 2.0), p("c", 1.0), p("d", 0.9), p("idle", 0.1)]);
        assert!(h.points.is_empty());
        feed(&mut h, 10.0, 5.0, 30.0, &[p("b", 90.0)]);
        let point = &h.points[0];
        assert_eq!(point.total[CPU], 20.0);
        let top: Vec<(&str, f32)> = point.top[CPU].iter().map(|(n, v)| (&**n, *v)).collect();
        assert_eq!(top, [("b", 46.0), ("a", 4.0), ("c", 0.5)]);
        assert!(point.top[MEM].is_empty());
    }

    #[test]
    fn an_hour_at_most_and_the_nearest_point_is_found() {
        let mut h = Hour::default();
        for i in 1..=500 {
            feed(&mut h, f64::from(i) * STEP, STEP, 1.0, &[]);
        }
        assert_eq!(h.points.len(), 360);
        feed(&mut h, 20_000.0, STEP, 1.0, &[]);
        assert_eq!(h.points.len(), 1, "after a long pause the old ones are gone");
        feed(&mut h, 20_100.0, STEP, 1.0, &[]);
        assert_eq!(h.nearest(0.0), Some(0));
        assert_eq!(h.nearest(20_060.0), Some(1));
        assert_eq!(Hour::default().nearest(1.0), None);
    }
}

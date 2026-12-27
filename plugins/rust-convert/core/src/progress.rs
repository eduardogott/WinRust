//! `-progress pipe:1`: how far FFmpeg is.

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Progress {
    /// Seconds of the result that are done.
    pub done: f64,
    pub bytes: u64,
    /// Times faster than playing; 0 when it is not known yet.
    pub speed: f64,
    pub end: bool,
}

impl Progress {
    /// One line of the output. True: a whole report is in.
    pub fn line(&mut self, l: &str) -> bool {
        let Some((k, v)) = l.trim().split_once('=') else { return false };
        let v = v.trim();
        match k {
            // out_time_ms is in microseconds, too; both say N/A before the first picture
            "out_time_us" | "out_time_ms" => self.done = v.parse::<f64>().map_or(self.done, |t| (t / 1e6).max(self.done)),
            "total_size" => self.bytes = v.parse().unwrap_or(self.bytes),
            "speed" => self.speed = v.trim_end_matches('x').trim().parse().unwrap_or(self.speed),
            "progress" => {
                self.end = v == "end";
                return true;
            }
            _ => {}
        }
        false
    }

    /// 0..=1 of a result `length` seconds long, in pass `pass` of `passes`.
    pub fn part(&self, length: f64, pass: usize, passes: usize) -> f64 {
        let here = if self.end { 1.0 } else if length > 0.0 { (self.done / length).clamp(0.0, 0.999) } else { 0.0 };
        (pass as f64 + here) / passes.max(1) as f64
    }

    /// Seconds to go, by how fast it was so far.
    pub fn left(part: f64, elapsed: f64) -> Option<f64> {
        (part > 0.01 && elapsed > 1.0).then(|| elapsed / part * (1.0 - part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_run() {
        let mut p = Progress::default();
        assert!(!p.line("out_time_us=N/A") && !p.line("junk") && !p.line("total_size=2048"));
        assert!(!p.line("out_time_us=5000000") && !p.line("speed= 2.5x\r"));
        assert!(p.line("progress=continue"));
        assert_eq!((p.done, p.bytes, p.speed), (5.0, 2048, 2.5));
        assert_eq!((p.part(10.0, 0, 1), p.part(10.0, 1, 2), p.part(0.0, 0, 1)), (0.5, 0.75, 0.0));
        p.line("progress=end");
        assert_eq!(p.part(10.0, 0, 1), 1.0);
        assert_eq!((Progress::left(0.5, 10.0), Progress::left(0.0, 10.0)), (Some(10.0), None));
    }
}

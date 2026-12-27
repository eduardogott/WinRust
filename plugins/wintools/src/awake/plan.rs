//! What was asked for and when it ends: the command line, the times, the download watch and the remembered choices.

/// The longest timed hold the command line takes: a week.
pub const MOST_MINUTES: u32 = 7 * 24 * 60;
/// A download is over after this long below the rate.
pub const QUIET_SECS: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Start(u32),
    Off,
}

/// `wintools awake`, `wintools awake <minutes>`, `wintools awake off`. None: not understood.
pub fn command(args: &[String]) -> Option<Command> {
    match args {
        [] => Some(Command::Show),
        [a] if a.eq_ignore_ascii_case("off") => Some(Command::Off),
        [a] => minutes(a).map(Command::Start),
        _ => None,
    }
}

pub fn minutes(s: &str) -> Option<u32> {
    s.trim().parse().ok().filter(|m| (1..=MOST_MINUTES).contains(m))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Half,
    Hour,
    TwoHours,
    Clock,
    Program,
    Download,
    Forever,
}

/// In the order of the radio buttons.
pub const MODES: [(Mode, &str); 7] = [
    (Mode::Half, "30"), (Mode::Hour, "60"), (Mode::TwoHours, "120"), (Mode::Clock, "clock"),
    (Mode::Program, "program"), (Mode::Download, "download"), (Mode::Forever, "forever"),
];

/// "18:30", "1830", "7.05" or "18": minutes since midnight.
pub fn clock(s: &str) -> Option<u32> {
    let s = s.trim();
    let (h, m) = match s.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h, m),
        Some(_) => return None,
        None if s.len() > 2 && s.is_ascii() => s.split_at(s.len() - 2),
        None => (s, "0"),
    };
    let digits = |p: &str| (!p.is_empty() && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u32>().ok()).flatten();
    let (h, m) = (digits(h)?, digits(m)?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Seconds from `now` (seconds since local midnight) to the next time the clock shows `target` (minutes).
pub fn secs_until(now: u32, target: u32) -> u32 {
    match (target * 60 + 86400 - now % 86400) % 86400 {
        0 => 86400,
        s => s,
    }
}

/// Hours and minutes left, rounded up: "0:05", "25:00".
pub fn left(secs: u64) -> String {
    let m = secs.div_ceil(60);
    format!("{}:{:02}", m / 60, m % 60)
}

/// Decides from the growing count of received bytes whether a download still goes on.
#[derive(Debug)]
pub struct Download {
    /// Bytes per second.
    rate: u64,
    last: (u64, u64),
    quiet: u64,
}

impl Download {
    pub const SAMPLE_SECS: u64 = 10;

    pub fn new(kb_per_s: u32, bytes: u64, now_secs: u64) -> Self {
        Download { rate: kb_per_s as u64 * 1024, last: (bytes, now_secs), quiet: 0 }
    }

    /// false once it has been quiet long enough. A count that fell (an adapter went away) is a quiet sample.
    pub fn feed(&mut self, bytes: u64, now_secs: u64) -> bool {
        let secs = now_secs.saturating_sub(self.last.1);
        if secs >= Self::SAMPLE_SECS {
            let got = bytes.saturating_sub(self.last.0);
            // a gap this long was sleep: it says nothing about the download
            if secs < QUIET_SECS {
                self.quiet = if got / secs >= self.rate { 0 } else { self.quiet + secs };
            }
            self.last = (bytes, now_secs);
        }
        self.quiet < QUIET_SECS
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    pub mode: Mode,
    /// Minutes since midnight.
    pub until: u32,
    /// KB per second.
    pub rate: u32,
    pub screen: bool,
    pub battery: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Choices { mode: Mode::Half, until: 18 * 60, rate: 100, screen: false, battery: true }
    }
}

pub const RATE_MOST: u32 = 1_000_000;

impl Choices {
    pub fn to_text(&self) -> String {
        let mode = MODES.iter().find(|m| m.0 == self.mode).map_or("30", |m| m.1);
        format!("mode={mode}\ntime={}\nrate={}\nscreen={}\nbattery={}\n", time_text(self.until), self.rate, self.screen as u8, self.battery as u8)
    }

    /// Whatever cannot be read keeps its default.
    pub fn from_text(s: &str) -> Self {
        let mut c = Choices::default();
        for (key, v) in s.lines().take(50).filter_map(|l| l.split_once('=')) {
            let v = v.trim();
            match key.trim() {
                "mode" => c.mode = MODES.iter().find(|m| m.1 == v).map_or(c.mode, |m| m.0),
                "time" => c.until = clock(v).unwrap_or(c.until),
                "rate" => c.rate = v.parse().ok().filter(|r| (1..=RATE_MOST).contains(r)).unwrap_or(c.rate),
                "screen" => c.screen = v == "1",
                "battery" => c.battery = v != "0",
                _ => {}
            }
        }
        c
    }
}

pub fn time_text(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line() {
        let a = |v: &[&str]| command(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!((a(&[]), a(&["60"]), a(&["OFF"])), (Some(Command::Show), Some(Command::Start(60)), Some(Command::Off)));
        for bad in [&["0"][..], &["-1"], &["10081"], &["x"], &["60", "70"], &["99999999999"]] {
            assert_eq!(a(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn times() {
        assert_eq!([clock("18:30"), clock("1830"), clock("7.05"), clock(" 9 "), clock("0:00")], [Some(1110), Some(1110), Some(425), Some(540), Some(0)]);
        for bad in ["", "24:00", "12:60", "1:5", "+1:00", "ab", "12345", "ёё:00", "18ё0"] {
            assert_eq!(clock(bad), None, "{bad}");
        }
        assert_eq!(secs_until(3600, 61), 60);
        assert_eq!(secs_until(3600, 60), 86400);
        assert_eq!(secs_until(86399, 0), 1);
        assert_eq!([left(0), left(1), left(3600), left(90000)], ["0:00", "0:01", "1:00", "25:00"]);
    }

    #[test]
    fn a_download_ends_after_two_quiet_minutes() {
        let mut d = Download::new(100, 0, 0);
        assert!(d.feed(10, 5), "not sampled yet");
        assert!(d.feed(2_000_000, 10));
        let mut now = 10;
        while now < 10 + 110 {
            now += 10;
            assert!(d.feed(2_000_000, now), "{now}");
        }
        assert!(d.feed(4_000_000, now + 10), "it came back");
        let mut ended = false;
        for i in 2..15 {
            ended |= !d.feed(4_000_000, now + i * 10);
        }
        assert!(ended);
        let mut slept = Download::new(100, 500, 0);
        assert!(slept.feed(500, 10_000), "the time asleep does not count");
        assert!(slept.feed(0, 10_010), "a smaller count is no panic");
    }

    #[test]
    fn choices_survive_the_file_and_bad_files() {
        let c = Choices { mode: Mode::Download, until: 61, rate: 7, screen: true, battery: false };
        assert_eq!(Choices::from_text(&c.to_text()), c);
        assert_eq!(Choices::from_text("mode=zzz\ntime=99\nrate=0\nrate=99999999999\njunk"), Choices::default());
    }
}

//! A test from start to end: ping, then download, then upload, each over several connections for some seconds or until
//! its cap. What the window shows is in `Shared`; `cancel` there ends everything.
use super::http::{Client, Fail, Target};
use super::maths;
use std::sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}};
use std::thread::sleep;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Config {
    pub target: Target,
    pub streams: u32,
    /// The longest one direction runs.
    pub seconds: f64,
    pub warmup: f64,
    /// The most bytes of one direction.
    pub cap: u64,
    pub down_request: u64,
    pub up_request: u64,
    pub pings: usize,
    pub tick: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config { target: Target::cloudflare(), streams: 6, seconds: 10.0, warmup: 2.0, cap: 1_000_000_000, down_request: 25_000_000, up_request: 10_000_000, pings: 10, tick: Duration::from_millis(200) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    Ping,
    Down,
    Up,
    Done,
    Cancelled,
    Failed(Fail),
}

/// What is known so far.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub stage: Stage,
    /// ms
    pub ping: Option<f64>,
    pub jitter: Option<f64>,
    /// Mbit/s: the samples as they come, and the result once a direction is over.
    pub down: Vec<(f64, f64)>,
    pub up: Vec<(f64, f64)>,
    pub down_result: Option<f64>,
    pub up_result: Option<f64>,
    /// Payload bytes moved, both ways.
    pub used: u64,
}

#[derive(Default)]
pub struct Shared {
    pub cancel: AtomicBool,
    live: Mutex<Live>,
}

impl Shared {
    pub fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

/// The connections of one direction.
struct Pipe {
    config: Config,
    up: bool,
    stop: AtomicBool,
    /// Bytes asked for, so that all of them together never pass the cap.
    asked: Mutex<u64>,
    moved: AtomicU64,
    running: AtomicU32,
    failed: Mutex<Option<Fail>>,
}

impl Pipe {
    /// The size of the next request; 0: the cap is reached.
    fn reserve(&self, want: u64) -> u64 {
        let mut asked = self.asked.lock().unwrap_or_else(|e| e.into_inner());
        let n = want.min(self.config.cap.saturating_sub(*asked));
        *asked += n;
        n
    }

    fn work(&self) {
        let mut buf = vec![0u8; 1 << 16];
        let mut wrong = 0;
        let mut client = None;
        while !self.stop.load(Relaxed) && wrong < 3 {
            let n = self.reserve(if self.up { self.config.up_request } else { self.config.down_request });
            if n == 0 {
                break;
            }
            if client.is_none() {
                client = Client::new(&self.config.target).ok();
            }
            let Some(c) = &client else {
                wrong += 1;
                continue;
            };
            let mut count = |k: u64| {
                self.moved.fetch_add(k, Relaxed);
                !self.stop.load(Relaxed)
            };
            let result = if self.up { c.post("/__up", n as u32, &mut buf, &mut count) } else { c.get(&format!("/__down?bytes={n}"), &mut buf, &mut count) };
            match result {
                Ok(()) => wrong = 0,
                Err(e) => {
                    *self.failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
                    (wrong, client) = (wrong + 1, None);
                    sleep(Duration::from_millis(200));
                }
            }
        }
        self.running.fetch_sub(1, Relaxed);
    }
}

/// Runs one direction. None: cancelled.
fn direction(config: &Config, shared: &Shared, up: bool) -> Option<Result<f64, Fail>> {
    let pipe = Arc::new(Pipe { config: config.clone(), up, stop: AtomicBool::new(false), asked: Mutex::new(0), moved: AtomicU64::new(0), running: AtomicU32::new(config.streams), failed: Mutex::new(None) });
    let used_before = shared.live().used;
    for _ in 0..config.streams {
        let p = pipe.clone();
        // not joined: after `stop` each one ends with its next piece, and nobody waits for a stalled line
        std::thread::spawn(move || p.work());
    }
    let start = Instant::now();
    let (mut last, mut seen) = (start, 0u64);
    loop {
        sleep(config.tick);
        let over = pipe.running.load(Relaxed) == 0;
        let (now, moved) = (Instant::now(), pipe.moved.load(Relaxed));
        let cancelled = shared.cancelled();
        {
            let mut live = shared.live();
            live.used = used_before + moved;
            // the piece after the last connection ended is only part of a tick
            if !cancelled && !(over && moved == seen) {
                let sample = (now.duration_since(start).as_secs_f64(), maths::mbit(moved - seen, now.duration_since(last).as_secs_f64()));
                if up { live.up.push(sample) } else { live.down.push(sample) }
            }
        }
        (last, seen) = (now, moved);
        if cancelled || over || start.elapsed().as_secs_f64() >= config.seconds {
            break;
        }
    }
    pipe.stop.store(true, Relaxed);
    if shared.cancelled() {
        return None;
    }
    let failed = *pipe.failed.lock().unwrap_or_else(|e| e.into_inner());
    let live = shared.live();
    let speed = maths::steady(if up { &live.up } else { &live.down }, config.warmup).filter(|_| seen > 0);
    Some(speed.ok_or_else(|| failed.unwrap_or(Fail::Net(0))))
}

fn ping(config: &Config, shared: &Shared) -> Option<Result<(f64, f64), Fail>> {
    let mut times = Vec::new();
    let mut buf = [0u8; 1024];
    let client = match Client::new(&config.target) {
        Ok(c) => c,
        Err(e) => return Some(Err(e)),
    };
    // the first request also makes the connection: not a ping
    for i in 0..=config.pings {
        if shared.cancelled() {
            return None;
        }
        let start = Instant::now();
        if let Err(e) = client.get("/__down?bytes=0", &mut buf, &mut |_| true) {
            return Some(Err(e));
        }
        if i > 0 {
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            let mut live = shared.live();
            (live.ping, live.jitter) = maths::ping_jitter(&times).map_or((None, None), |p| (Some(p.0), Some(p.1)));
        }
    }
    Some(maths::ping_jitter(&times).ok_or(Fail::Net(0)))
}

/// Marks a test as under way, before its thread is there.
pub fn begin(shared: &Shared) {
    shared.live().stage = Stage::Ping;
}

/// The whole test; returns how it ended.
pub fn run(config: &Config, shared: &Shared) -> Stage {
    begin(shared);
    let end = steps(config, shared);
    shared.live().stage = end;
    end
}

fn steps(config: &Config, shared: &Shared) -> Stage {
    match ping(config, shared) {
        None => return Stage::Cancelled,
        Some(Err(e)) => return Stage::Failed(e),
        Some(Ok(_)) => {}
    }
    for up in [false, true] {
        if shared.cancelled() {
            return Stage::Cancelled;
        }
        shared.live().stage = if up { Stage::Up } else { Stage::Down };
        match direction(config, shared, up) {
            None => return Stage::Cancelled,
            Some(Err(e)) => return Stage::Failed(e),
            Some(Ok(v)) => {
                let mut live = shared.live();
                if up { live.up_result = Some(v) } else { live.down_result = Some(v) }
            }
        }
    }
    Stage::Done
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;

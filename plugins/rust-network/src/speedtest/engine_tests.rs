//! The test against a small HTTP server on this PC.
use super::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

#[derive(Default)]
struct Seen {
    down: AtomicU64,
    up: AtomicU64,
    heads: Mutex<String>,
}

fn head(s: &mut TcpStream, rest: &mut Vec<u8>) -> Option<String> {
    let mut b = [0u8; 4096];
    loop {
        if let Some(end) = rest.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&rest[..end + 4]).into_owned();
            rest.drain(..end + 4);
            return Some(head);
        }
        let n = s.read(&mut b).ok()?;
        if n == 0 {
            return None;
        }
        rest.extend_from_slice(&b[..n]);
    }
}

fn serve(mut s: TcpStream, seen: Arc<Seen>, status: &'static str, slow: bool) {
    let mut rest = Vec::new();
    while let Some(h) = head(&mut s, &mut rest) {
        let line = h.lines().next().unwrap_or_default().to_string();
        seen.heads.lock().unwrap().push_str(&h);
        let mut length = 0;
        if line.starts_with("POST ") {
            let mut left: usize = h.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|v| v.parse().ok()).unwrap_or(0);
            let had = left.min(rest.len());
            assert!(rest.drain(..had).all(|b| b == 0));
            left -= had;
            seen.up.fetch_add(had as u64, Relaxed);
            let mut b = [0u8; 1 << 16];
            while left > 0 {
                let cap = b.len().min(left);
                let Ok(n @ 1..) = s.read(&mut b[..cap]) else { return };
                left -= n;
                seen.up.fetch_add(n as u64, Relaxed);
            }
        } else {
            length = line.split_once("bytes=").and_then(|(_, v)| v.split(' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        }
        if write!(s, "HTTP/1.1 {status}\r\nContent-Length: {length}\r\n\r\n").is_err() {
            return;
        }
        let b = [0u8; 1 << 14];
        while length > 0 {
            let n = length.min(b.len());
            if s.write_all(&b[..n]).is_err() {
                return;
            }
            length -= n;
            seen.down.fetch_add(n as u64, Relaxed);
            if slow {
                sleep(Duration::from_millis(20));
            }
        }
    }
}

fn server(status: &'static str, slow: bool) -> (Config, Arc<Seen>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Seen::default());
    let theirs = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let seen = theirs.clone();
            std::thread::spawn(move || serve(s, seen, status, slow));
        }
    });
    let config = Config { target: Target::local(port), streams: 3, seconds: 1.0, warmup: 0.2, cap: 3_000_000, down_request: 500_000, up_request: 500_000, pings: 4, tick: Duration::from_millis(20) };
    (config, seen)
}

#[test]
fn a_whole_test_stays_under_its_cap_and_sends_nothing_about_us() {
    let (config, seen) = server("200 OK", false);
    let shared = Shared::default();
    assert_eq!(run(&config, &shared), Stage::Done);
    let live = shared.live().clone();
    assert!(live.ping.is_some_and(|p| p >= 0.0) && live.jitter.is_some(), "{live:?}");
    assert!(live.down_result.is_some_and(|v| v > 0.0) && live.up_result.is_some_and(|v| v > 0.0), "{live:?}");
    assert!(seen.down.load(Relaxed) <= config.cap && seen.up.load(Relaxed) <= config.cap);
    assert!(live.used > 0 && live.used <= 2 * config.cap, "{}", live.used);
    let heads = seen.heads.lock().unwrap().clone();
    assert!(heads.contains("User-Agent: WinRust\r\n"), "{heads}");
    assert!(!heads.contains("Cookie") && !heads.contains("Authorization"), "{heads}");
}

#[test]
fn cancel_ends_it_at_once() {
    let (mut config, _) = server("200 OK", true);
    (config.seconds, config.cap) = (30.0, 1 << 30);
    let shared = Arc::new(Shared::default());
    let theirs = shared.clone();
    let c = config.clone();
    let t = std::thread::spawn(move || run(&c, &theirs));
    while shared.live().stage != Stage::Down {
        sleep(Duration::from_millis(5));
    }
    let start = Instant::now();
    shared.cancel.store(true, Relaxed);
    assert_eq!(t.join().unwrap(), Stage::Cancelled);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_refusal_and_a_dead_line_are_failures() {
    let (config, _) = server("429 Too Many Requests", false);
    assert_eq!(run(&config, &Shared::default()), Stage::Failed(Fail::Http(429)));
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let gone = Config { target: Target::local(port), ..config };
    assert!(matches!(run(&gone, &Shared::default()), Stage::Failed(Fail::Net(_))));
}

#[test]
fn requests_share_the_cap() {
    let (config, _) = server("200 OK", false);
    let pipe = Pipe { config, up: false, stop: AtomicBool::new(false), asked: Mutex::new(0), moved: AtomicU64::new(0), running: AtomicU32::new(0), failed: Mutex::new(None) };
    let sizes: Vec<u64> = std::iter::from_fn(|| Some(pipe.reserve(1_250_000)).filter(|&n| n > 0)).collect();
    assert_eq!(sizes, [1_250_000, 1_250_000, 500_000]);
}

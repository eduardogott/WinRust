//! Bytes per second by pid, counted by an ETW session. Windows gives one only to an administrator.
use std::{collections::HashMap, sync::Mutex, time::Instant};
use winrust_common::net_bytes::{self, Session};

/// Where the session is. `Closed`: the program is ending, none may be started any more.
enum State {
    None,
    Running(Session),
    Closed,
}

/// Shared with the window's thread: a session outlives the program unless it is stopped.
static STATE: Mutex<State> = Mutex::new(State::None);

#[derive(Default)]
pub struct Speed {
    since: Option<Instant>,
    refused: bool,
}

impl Speed {
    /// By pid: (received, sent) per second since the last call, and the bytes themselves; None without the rights for it.
    #[allow(clippy::type_complexity)]
    pub fn read(&mut self) -> Option<(HashMap<u32, (u64, u64)>, HashMap<u32, (u64, u64)>)> {
        if self.refused {
            return None;
        }
        let mut state = STATE.lock().unwrap();
        if let State::None = *state {
            match net_bytes::start("WinRustNetwork") {
                Some(s) => {
                    *state = State::Running(s);
                    net_bytes::drain(); // what came in before the pause
                    self.since = None;
                }
                None => {
                    self.refused = true;
                    return None;
                }
            }
        }
        let bytes = net_bytes::drain();
        let time = self.since.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f64());
        let rates = bytes.iter().map(|(&pid, &(down, up))| (pid, (per_second(down, time), per_second(up, time)))).collect();
        Some((rates, bytes))
    }

    /// Nobody looks: no counting either.
    pub fn pause(&mut self) {
        end(State::None);
    }
}

fn per_second(bytes: u64, seconds: f64) -> u64 {
    if seconds < 0.1 { 0 } else { (bytes as f64 / seconds) as u64 }
}

fn end(then: State) {
    let mut state = STATE.lock().unwrap();
    if let State::Closed = *state {
        return;
    }
    if let State::Running(s) = std::mem::replace(&mut *state, then) {
        net_bytes::stop(s);
    }
}

/// When the program ends.
pub fn stop() {
    end(State::Closed);
}

#[cfg(test)]
mod tests {
    use super::per_second;

    #[test]
    fn a_very_short_time_gives_no_huge_speed() {
        assert_eq!((per_second(1000, 2.0), per_second(1000, 0.0), per_second(1000, 0.01), per_second(0, 2.0)), (500, 0, 0, 0));
    }
}

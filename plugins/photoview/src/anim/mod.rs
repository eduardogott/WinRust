//! Plays animated pictures (GIF, and WebP with the Windows codec). `film` decodes and composes on a thread of its own, one
//! frame ahead; here is when a frame is shown. A frame replaces the picture, so zoom, pan and rotation work as for any other.
mod compose;
mod film;
#[cfg(test)]
mod film_tests;
use crate::{APP, App, SCALE_GEN, TIMER_HQ, cache::ScaleKey, decode::{self, Img}, render::wanted_scale, stage};
use std::{
    sync::{Arc, atomic::Ordering::Relaxed, mpsc::Sender},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::InvalidateRect,
    UI::WindowsAndMessaging::{IsIconic, KillTimer, SetTimer, WM_APP},
};

pub(crate) use film::Film;

pub(crate) const WM_SHOT: u32 = WM_APP + 3; // lparam = Box<(u32, Option<Shot>)>, None = the animation is over
pub(crate) const TIMER: usize = 3;

/// A request for the next frame.
pub(crate) struct Ask {
    pub(crate) restart: bool,
    pub(crate) turns: u8,
    pub(crate) scale: Option<ScaleKey>, // the size on the screen: scaled here, a frame would be shown rough first, then sharp
}

pub(crate) struct Shot {
    pub(crate) img: Img,
    pub(crate) at: u32,
    pub(crate) delay: u32,
    pub(crate) turns: u8,
    pub(crate) small: Option<(ScaleKey, Vec<u8>)>,
}

/// The animation of the current picture. Dropping it ends its thread.
pub(crate) struct Player {
    id: u32,
    asks: Sender<Ask>,
    ready: Option<Shot>,
    due: Instant, // when the next frame is to be shown
    delay: u32,   // of the frame on the screen
    pub(crate) at: u32,
    paused: bool,
    hidden: bool, // the window is minimised
    ended: bool,
}

impl Player {
    pub(crate) fn new(id: u32, asks: Sender<Ask>, delay: u32) -> Self {
        Self { id, asks, ready: None, due: due(Instant::now(), delay), delay, at: 0, paused: false, hidden: false, ended: false }
    }

    pub(crate) fn playing(&self) -> bool {
        !self.paused && !self.ended
    }
}

fn due(from: Instant, delay: u32) -> Instant {
    from + Duration::from_millis(delay as u64)
}

/// When the frame after one that was due at `was` and stays for `delay` is due: from the plan, so small delays do not add
/// up, but never in the past, so that a stalled animation does not rush to catch up.
fn next_due(was: Instant, now: Instant, delay: u32) -> Instant {
    due(was, delay).max(now)
}

fn ask(hwnd: HWND, a: &App, restart: bool) {
    let Some(p) = &a.player else { return };
    let (cw, ch) = stage(hwnd, a);
    let scale = wanted_scale(a, cw, ch).map(|(key, _, _)| key);
    let _ = p.asks.send(Ask { restart, turns: a.turns, scale });
}

/// Wakes `tick` when the next frame is due. Short waits go by the screen's frames: SetTimer is up to 16 ms late.
fn arm(hwnd: HWND, a: &App) {
    let Some(p) = a.player.as_ref().filter(|p| p.playing() && !p.hidden) else { return };
    let left = p.due.saturating_duration_since(Instant::now()).as_millis() as u32;
    unsafe {
        if left > 32 {
            SetTimer(hwnd, TIMER, left - 16, None);
        } else {
            winrust_common::frames::next(hwnd, TIMER);
        }
    }
}

/// The first frame is on the screen: asks for the second.
pub(crate) fn begin(hwnd: HWND, a: &mut App, player: Player) {
    a.player = Some(Player { hidden: unsafe { IsIconic(hwnd) } != 0, ..player });
    ask(hwnd, a, false);
}

/// WM_SHOT: a frame came from the decoder.
pub(crate) fn arrived(hwnd: HWND, id: u32, shot: Option<Shot>) {
    APP.with_borrow_mut(|a| {
        let Some(p) = a.player.as_mut().filter(|p| p.id == id) else { return };
        match shot {
            Some(s) => p.ready = Some(s),
            None => p.ended = true,
        }
        arm(hwnd, a);
    });
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) }; // the play button, when it is over
}

/// WM_TIMER: shows the next frame when it is time. One that is not decoded yet comes here again from `arrived`.
pub(crate) fn tick(hwnd: HWND) {
    unsafe { KillTimer(hwnd, TIMER) };
    let shown = APP.with_borrow_mut(|a| {
        let now = Instant::now();
        let Some(p) = a.player.as_mut().filter(|p| p.playing() && !p.hidden) else { return false };
        if p.due.saturating_duration_since(now) > Duration::from_millis(2) {
            arm(hwnd, a);
            return false;
        }
        let Some(s) = p.ready.take() else { return false };
        (p.at, p.delay) = (s.at, s.delay);
        p.due = next_due(p.due, now, s.delay);
        put(a, s);
        ask(hwnd, a, false);
        true
    });
    if shown {
        unsafe {
            KillTimer(hwnd, TIMER_HQ);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
}

/// Makes a frame the picture on the screen.
fn put(a: &mut App, s: Shot) {
    SCALE_GEN.fetch_add(1, Relaxed); // a scaled copy of the last frame that is still on its way
    a.pending_scale = None;
    a.immediate_hq = false; // a frame that came without its scaled copy waits for the zoom to settle
    a.img_gen = a.img_gen.wrapping_add(1);
    a.small.clear();
    let turned = a.turns.wrapping_sub(s.turns) & 3; // since it was asked for
    if let Some((key, px)) = s.small.filter(|_| turned == 0) {
        a.small.set(ScaleKey { shot: a.img_gen, ..key }, px);
    }
    a.img = Some(Arc::new(decode::turned_by(s.img, turned)));
}

/// Space: stops or goes on; an animation that is over starts again.
pub(crate) fn toggle(hwnd: HWND) {
    APP.with_borrow_mut(|a| {
        let Some(p) = a.player.as_mut() else { return };
        if p.ended {
            (p.ended, p.paused, p.ready, p.due) = (false, false, None, Instant::now());
            ask(hwnd, a, true);
            return;
        }
        p.paused = !p.paused;
        p.due = due(Instant::now(), p.delay);
        arm(hwnd, a);
    });
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

/// A minimised window does not play.
pub(crate) fn set_hidden(hwnd: HWND, hidden: bool) {
    APP.with_borrow_mut(|a| {
        let Some(p) = a.player.as_mut().filter(|p| p.hidden != hidden) else { return };
        p.hidden = hidden;
        p.due = due(Instant::now(), p.delay);
        arm(hwnd, a);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_frames_keep_the_beat_but_a_stall_is_not_caught_up() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert_eq!(next_due(t, t + ms(5), 40), t + ms(40));
        assert_eq!(next_due(t, t + ms(900), 40), t + ms(900));
    }
}

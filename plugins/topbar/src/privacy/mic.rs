//! The mute switch of the default microphone(s): one worker that owns the Core Audio objects, told by Windows when
//! another program, the headset's own button or a new device changes something. Nothing here records: the volume
//! interface of a device does not open it.

use super::{MIC_SAID, PRIVACY_CHANGED};
use crate::*;
use std::sync::{atomic::AtomicU8, mpsc::{Receiver, Sender, channel}};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{
            AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl},
            IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eCapture, eCommunications, eConsole,
        },
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::{PCWSTR, implement},
};

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Look,
    Toggle(bool), // say what it did
}

static ASK: Mutex<Option<Sender<Ask>>> = Mutex::new(None);
static STATE: AtomicU8 = AtomicU8::new(0); // 0 no microphone, 1 live, 2 muted

/// Whether the default microphone is muted; None without one.
pub(crate) fn muted() -> Option<bool> {
    state(STATE.load(Relaxed))
}

fn state(v: u8) -> Option<bool> {
    match v { 1 => Some(false), 2 => Some(true), _ => None }
}

/// What a press does to the devices (`muted` each): the microphone counts as muted when none of them can hear, so the
/// first press always silences all.
fn all_muted(muted: &[bool]) -> Option<bool> {
    (!muted.is_empty()).then(|| muted.iter().all(|&m| m))
}

/// Mutes or unmutes; `say`: the bar names the new state for a moment (a key was pressed, the icon may not be there).
pub(crate) fn toggle(say: bool) {
    ask(Ask::Toggle(say));
}

/// Reads the state again: after the audio service restarted nobody tells.
pub(crate) fn look() {
    ask(Ask::Look);
}

/// Starts the worker once.
pub(super) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(look);
}

fn ask(what: Ask) {
    let Ok(mut tx) = ASK.lock() else { return };
    if tx.as_ref().is_some_and(|tx| tx.send(what).is_ok()) {
        return;
    }
    let (new, rx) = channel();
    let back = new.clone();
    if crate::shared::spawn(move || unsafe { run(rx, back) }) {
        _ = new.send(what);
        *tx = Some(new);
    }
}

#[implement(IMMNotificationClient)]
struct Devices(Mutex<Sender<Ask>>);

impl Devices {
    fn look(&self) -> windows::core::Result<()> {
        if let Ok(tx) = self.0.lock() {
            _ = tx.send(Ask::Look);
        }
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> { self.look() }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> { Ok(()) } // its state change follows
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> { self.look() }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        if flow == eCapture { self.look() } else { Ok(()) }
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> { Ok(()) }
}

#[implement(IAudioEndpointVolumeCallback)]
struct Level(Mutex<Sender<Ask>>);

impl IAudioEndpointVolumeCallback_Impl for Level_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if let Ok(tx) = self.0.lock() {
            _ = tx.send(Ask::Look);
        }
        Ok(())
    }
}

/// The devices the worker listens to, by id.
struct Bound {
    id: String,
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Drop for Bound {
    fn drop(&mut self) {
        unsafe { _ = self.volume.UnregisterControlChangeNotify(&self.callback) };
    }
}

unsafe fn run(rx: Receiver<Ask>, tx: Sender<Ask>) {
    _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let devices: IMMNotificationClient = Devices(Mutex::new(tx.clone())).into();
    let mut en: Option<IMMDeviceEnumerator> = None;
    let mut bound: Vec<Bound> = vec![];
    while let Ok(first) = rx.recv() {
        // a slider being dragged elsewhere sends many notices: one look answers them all, the presses are kept
        let asks: Vec<Ask> = std::iter::once(first).chain(rx.try_iter()).collect();
        if en.is_none() {
            en = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            if let Some(e) = &en {
                _ = e.RegisterEndpointNotificationCallback(&devices);
            }
        }
        let mut now = en.as_ref().and_then(|e| bind(e, &mut bound, &tx));
        if now.is_none() && !bound.is_empty() {
            // the audio service was restarted: everything made before that is dead
            bound.clear();
            if let Some(e) = en.take() {
                _ = e.UnregisterEndpointNotificationCallback(&devices);
            }
            en = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            if let Some(e) = &en {
                _ = e.RegisterEndpointNotificationCallback(&devices);
                now = bind(e, &mut bound, &tx);
            }
        }
        let presses = asks.iter().filter(|a| matches!(a, Ask::Toggle(_))).count();
        if let Some(is) = now.filter(|_| presses % 2 == 1) {
            let done = bound.iter().filter(|b| b.volume.SetMute(!is, null()).is_ok()).count();
            if done > 0 {
                now = read(&bound);
            }
        }
        let new = match now { None => 0, Some(false) => 1, Some(true) => 2 };
        let say = asks.contains(&Ask::Toggle(true));
        if STATE.swap(new, Relaxed) != new || say {
            PostMessageW(BAR.load(Relaxed) as HWND, PRIVACY_CHANGED, if say { MIC_SAID } else { 0 }, 0);
        }
    }
}

unsafe fn read(bound: &[Bound]) -> Option<bool> {
    all_muted(&bound.iter().filter_map(|b| b.volume.GetMute().ok()).map(|m| m.as_bool()).collect::<Vec<_>>())
}

/// Follows the default devices (for programs and for calls, often one and the same) and reads their switch.
unsafe fn bind(en: &IMMDeviceEnumerator, bound: &mut Vec<Bound>, tx: &Sender<Ask>) -> Option<bool> {
    let mut want = vec![];
    for role in [eConsole, eCommunications] {
        if let Ok(d) = en.GetDefaultAudioEndpoint(eCapture, role) {
            if let Some(id) = winrust_common::audio::dev_id(&d).filter(|id| want.iter().all(|(w, _)| w != id)) {
                want.push((id, d));
            }
        }
    }
    bound.retain(|b| want.iter().any(|(id, _)| *id == b.id));
    for (id, d) in want {
        if bound.iter().any(|b| b.id == id) {
            continue;
        }
        let Ok(volume) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { continue };
        let callback: IAudioEndpointVolumeCallback = Level(Mutex::new(tx.clone())).into();
        _ = volume.RegisterControlChangeNotify(&callback);
        bound.push(Bound { id, volume, callback });
    }
    read(bound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_only_when_no_microphone_hears() {
        assert_eq!(all_muted(&[]), None);
        assert_eq!(all_muted(&[true]), Some(true));
        assert_eq!(all_muted(&[true, false]), Some(false)); // the headset still hears: the press mutes both
        assert_eq!([0, 1, 2, 9].map(state), [None, Some(false), Some(true), None]);
    }
}

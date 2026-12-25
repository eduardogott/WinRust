//! The worker that owns the sessions of the default output while their list is on screen.

use super::{Ask, Icon, ROWS, list::{self, Part}};
use crate::{*, sound::Watched};
use std::sync::{Arc, mpsc::{Receiver, Sender}};
use windows::{
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Media::Audio::{
            AudioSessionDisconnectReason, AudioSessionState, AudioSessionStateExpired, IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents, IAudioSessionEvents_Impl,
            IAudioSessionManager2, IAudioSessionNotification, IAudioSessionNotification_Impl, IMMDevice, ISimpleAudioVolume, eConsole, eRender,
        },
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree},
    },
    core::{BOOL, GUID, HRESULT, Interface, PCWSTR, PWSTR, Ref, Result, implement},
};

const MAX: i32 = 256; // more sessions than any PC has: a broken driver must not fill the memory

/// Tells the worker to look again. The callbacks come on Windows' threads and must not touch the sessions themselves.
struct Bell(Mutex<Sender<Ask>>);

impl Bell {
    fn new(tx: &Sender<Ask>) -> Bell { Bell(Mutex::new(tx.clone())) }
    fn ring(&self) -> Result<()> {
        if let Ok(tx) = self.0.lock() {
            _ = tx.send(Ask::Look);
        }
        Ok(())
    }
}

#[implement(IAudioSessionNotification)]
struct Created(Bell);

impl IAudioSessionNotification_Impl for Created_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> { self.0.ring() }
}

#[implement(IAudioSessionEvents)]
struct Events(Bell);

impl IAudioSessionEvents_Impl for Events_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> { self.0.ring() }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> { self.0.ring() }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> { self.0.ring() }
}

struct Session {
    id: String,
    key: String,
    name: String,
    icon: Option<Arc<Icon>>,
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    events: IAudioSessionEvents,
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { _ = self.control.UnregisterAudioSessionNotification(&self.events) };
    }
}

/// The default output's sessions, followed.
struct Output {
    id: String,
    manager: IAudioSessionManager2,
    created: IAudioSessionNotification,
    sessions: Vec<Session>,
}

impl Drop for Output {
    fn drop(&mut self) {
        self.sessions.clear();
        unsafe { _ = self.manager.UnregisterSessionNotification(&self.created) };
    }
}

pub(super) unsafe fn run(rx: Receiver<Ask>, tx: Sender<Ask>) {
    _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let mut px = 0; // 0: the list is not on screen
    let mut devices: Option<Watched> = None;
    let mut output: Option<Output> = None;
    let mut icons: Icons = HashMap::new();
    while let Ok(first) = rx.recv() {
        let asks: Vec<Ask> = std::iter::once(first).chain(rx.try_iter()).collect();
        for a in latest(asks) {
            match a {
                Ask::Open(p) => px = p.max(1),
                Ask::Close => px = 0,
                Ask::Look => {}
                Ask::Level(key, v) => each(&output, &key, |s| {
                    _ = s.volume.SetMasterVolume(v.clamp(0, 100) as f32 / 100.0, null());
                    if v > 0 && s.volume.GetMute().is_ok_and(|m| m.as_bool()) {
                        _ = s.volume.SetMute(false, null()); // moving the slider of a muted program is meant to be heard
                    }
                }),
                Ask::Mute(key, on) => each(&output, &key, |s| _ = s.volume.SetMute(on, null())),
            }
        }
        if px == 0 {
            (output, devices) = (None, None);
            icons.clear();
            if let Ok(mut r) = ROWS.lock() {
                *r = None;
            }
            continue;
        }
        if devices.is_none() {
            let tx = Mutex::new(tx.clone());
            devices = Watched::new(eRender, move || _ = tx.lock().map(|tx| tx.send(Ask::Look)));
        }
        let device = match devices.as_ref().map(|d| d.list.GetDefaultAudioEndpoint(eRender, eConsole)) {
            Some(Ok(d)) => Some(d),
            Some(Err(e)) if e.code() == HRESULT::from_win32(ERROR_NOT_FOUND.0) => None, // none plugged in: its arrival is told
            _ => {
                devices = None; // the audio service restarted: a new enumerator next time
                None
            }
        };
        follow(&mut output, device, &tx, px, &mut icons);
        let parts = output.iter().flat_map(|o| &o.sessions).filter_map(|s| {
            let (level, muted) = (s.volume.GetMasterVolume().ok()?, s.volume.GetMute().ok()?.as_bool());
            Some(Part { key: s.key.clone(), name: s.name.clone(), icon: s.icon.clone(), level, muted })
        });
        let rows = list::rows(parts.collect());
        if let Ok(mut r) = ROWS.lock() {
            *r = Some(rows);
        }
        fly::mixer_changed();
    }
}

unsafe fn each(output: &Option<Output>, key: &str, f: impl Fn(&Session)) {
    output.iter().flat_map(|o| &o.sessions).filter(|s| s.key == key).for_each(f);
}

/// Of the levels of one program waiting in a row (a drag), only the last is worth setting.
fn latest(asks: Vec<Ask>) -> Vec<Ask> {
    let mut v: Vec<Ask> = vec![];
    for a in asks {
        if let (Some(Ask::Level(old, _)), Ask::Level(new, _)) = (v.last(), &a) {
            if old == new {
                v.pop();
            }
        }
        v.push(a);
    }
    v
}

/// Brings `output` up to date with the default device and its sessions.
unsafe fn follow(output: &mut Option<Output>, device: Option<IMMDevice>, tx: &Sender<Ask>, px: i32, icons: &mut Icons) {
    let Some((device, id)) = device.and_then(|d| Some((d.clone(), winrust_common::audio::dev_id(&d)?))) else {
        *output = None;
        return;
    };
    if output.as_ref().is_none_or(|o| o.id != id) {
        *output = None;
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return };
        let created: IAudioSessionNotification = Created(Bell::new(tx)).into();
        _ = manager.RegisterSessionNotification(&created);
        *output = Some(Output { id, manager, created, sessions: vec![] });
    }
    let Some(o) = output else { return };
    // new sessions are only told of after the list was read once
    let Ok(all) = o.manager.GetSessionEnumerator() else {
        *output = None;
        return;
    };
    let mut seen = vec![];
    for i in 0..all.GetCount().unwrap_or(0).min(MAX) {
        let Ok(control) = all.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
        if control.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
            continue;
        }
        let Some(id) = control.GetSessionInstanceIdentifier().ok().and_then(|p| taken(p)) else { continue };
        if !o.sessions.iter().any(|s| s.id == id) {
            o.sessions.extend(session(control, id.clone(), tx, px, icons));
        }
        seen.push(id);
    }
    o.sessions.retain(|s| seen.contains(&s.id));
}

unsafe fn taken(p: PWSTR) -> Option<String> {
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0.cast()));
    s
}

unsafe fn session(control: IAudioSessionControl2, id: String, tx: &Sender<Ask>, px: i32, icons: &mut Icons) -> Option<Session> {
    let volume = control.cast::<ISimpleAudioVolume>().ok()?;
    let (key, name, icon) = if control.IsSystemSoundsSession().0 == 0 {
        (String::new(), t!("Системные звуки", "System sounds", ja: "システム音", pt: "Sons do sistema", zh: "系统声音", cs: "Systémové zvuky", es: "Sonidos del sistema", de: "Systemsounds", fr: "Sons système", tr: "Sistem sesleri", tw: "系統音效", ko: "시스템 소리", uk: "Системні звуки").to_string(), None)
    } else {
        // fails for a session that several processes share: then it has no program to name
        let pid = control.GetProcessId().ok().filter(|&p| p != 0)?;
        match program::describe(pid) {
            Some((name, item)) => (item.to_lowercase(), named(&control).unwrap_or(name), Some(item)),
            None => {
                let exe = winrust_common::proc::list().into_iter().find(|p| p.0 == pid)?.1;
                (exe.to_lowercase(), named(&control).unwrap_or(exe), None)
            }
        }
    };
    let icon = icon.and_then(|item| icons.entry((item.clone(), px)).or_insert_with(|| {
        let ic = item_icon(&item, px);
        (!ic.is_null()).then(|| Arc::new(Icon(ic as isize)))
    }).clone());
    let events: IAudioSessionEvents = Events(Bell::new(tx)).into();
    _ = control.RegisterAudioSessionNotification(&events);
    Some(Session { id, key, name, icon, control, volume, events })
}

/// The name a program gave its session itself; "@file,-id" is a resource only Windows reads.
unsafe fn named(control: &IAudioSessionControl2) -> Option<String> {
    let s = control.GetDisplayName().ok().and_then(|p| taken(p))?;
    (!s.trim().is_empty() && !s.starts_with('@') && s.chars().count() < 64).then(|| s.trim().to_string())
}

type Icons = HashMap<(String, i32), Option<Arc<Icon>>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_sets_only_its_last_level() {
        let level = |k: &str, v| Ask::Level(k.into(), v);
        let left: Vec<_> = latest(vec![level("a", 1), level("a", 2), level("b", 3), level("a", 4), Ask::Look, level("a", 5)]).into_iter().map(|a| match a {
            Ask::Level(k, v) => format!("{k}{v}"),
            _ => "-".into(),
        }).collect();
        assert_eq!(left, ["a2", "b3", "a4", "-", "a5"]);
    }
}

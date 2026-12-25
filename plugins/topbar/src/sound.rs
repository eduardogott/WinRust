//! Core Audio told us something: the two notices the microphone's switch (`privacy/mic.rs`) and the volume of the
//! programs (`mixer/`) both wait for. The callbacks run on Windows' own threads: `tell` only wakes a worker.

use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator},
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::{PCWSTR, Result, implement},
};

type Tell = Box<dyn Fn() + Send + Sync>;

/// Playback or recording devices came, went or changed places.
#[implement(IMMNotificationClient)]
struct Devices(EDataFlow, Tell);

impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { (self.1)(); Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) } // its state change follows
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { (self.1)(); Ok(()) }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        if flow == self.0 {
            (self.1)();
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

/// The device list, with `tell` called after every change while this lives.
pub(crate) struct Watched {
    pub(crate) list: IMMDeviceEnumerator,
    client: IMMNotificationClient,
}

impl Watched {
    pub(crate) unsafe fn new(flow: EDataFlow, tell: impl Fn() + Send + Sync + 'static) -> Option<Watched> {
        let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let client: IMMNotificationClient = Devices(flow, Box::new(tell)).into();
        list.RegisterEndpointNotificationCallback(&client).ok()?;
        Some(Watched { list, client })
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        unsafe { _ = self.list.UnregisterEndpointNotificationCallback(&self.client) };
    }
}

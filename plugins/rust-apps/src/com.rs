//! COM on a worker thread, for as long as the value lives.
use windows::Win32::System::Com::{COINIT, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub struct Com(bool);

impl Com {
    /// For the shell's objects.
    pub fn start() -> Com {
        Self::with(COINIT_APARTMENTTHREADED)
    }

    /// For Windows' own app packages.
    pub fn shared() -> Com {
        Self::with(COINIT_MULTITHREADED)
    }

    fn with(model: COINIT) -> Com {
        Com(unsafe { CoInitializeEx(None, model) }.is_ok()) // already started otherwise: nothing to undo
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

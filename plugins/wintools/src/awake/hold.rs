//! The hold itself: the power request, and what ends it. Windows drops the request with the process.
use super::plan::{Choices, Download, Mode, secs_until};
use crate::gui::*;
use std::time::{Duration, SystemTime};
use windows_sys::Win32::{
    NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
    System::{Power::*, SystemInformation::*, Threading::*},
};
use winrust_common::t;

/// The request shown by `powercfg /requests`; an old system without it gets the thread's execution state.
struct Power(HANDLE);

impl Power {
    fn new(screen: bool) -> Power {
        let mut reason = w("WinRust: wintools awake");
        let mut c: REASON_CONTEXT = unsafe { std::mem::zeroed() };
        c.Flags = POWER_REQUEST_CONTEXT_SIMPLE_STRING;
        c.Reason.SimpleReasonString = reason.as_mut_ptr();
        let h = unsafe { PowerCreateRequest(&c) };
        let ok = h != INVALID_HANDLE_VALUE && !h.is_null() && unsafe { PowerSetRequest(h, PowerRequestSystemRequired) } != 0;
        if ok {
            if screen {
                unsafe { PowerSetRequest(h, PowerRequestDisplayRequired) };
            }
            return Power(h);
        }
        if h != INVALID_HANDLE_VALUE && !h.is_null() {
            unsafe { CloseHandle(h) };
        }
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | if screen { ES_DISPLAY_REQUIRED } else { 0 }) };
        Power(std::ptr::null_mut())
    }
}

impl Drop for Power {
    fn drop(&mut self) {
        unsafe {
            if self.0.is_null() {
                SetThreadExecutionState(ES_CONTINUOUS);
            } else {
                CloseHandle(self.0); // closing it takes the requests back
            }
        }
    }
}

pub struct Process(HANDLE, pub String);

impl Drop for Process {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Process {
    /// Holding the handle keeps the id from being given to another program.
    pub fn open(pid: u32, name: String) -> Option<Process> {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        let h = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        (!h.is_null()).then_some(Process(h, name))
    }

    fn gone(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) != WAIT_TIMEOUT }
    }
}

pub enum End {
    /// Milliseconds of `GetTickCount64`, which also runs while the PC sleeps.
    Tick(u64),
    /// A time of day, so it follows the clock.
    Time(SystemTime),
    Never,
    Program(Process),
    Download(Download),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Time,
    Program,
    Download,
    Battery,
}

pub struct Hold {
    _power: Power,
    pub battery: bool,
    pub end: End,
}

pub fn ticks() -> u64 {
    unsafe { GetTickCount64() }
}

/// Bytes received by the real adapters since Windows started.
pub fn received() -> u64 {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) } != 0 || table.is_null() {
        return 0;
    }
    let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
    // bit 0: a hardware interface; filters and tunnels would count the same bytes again
    let total = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == IfOperStatusUp).fold(0u64, |n, r| n.saturating_add(r.InOctets));
    unsafe { FreeMibTable(table.cast()) };
    total
}

/// Running on the battery with less than a fifth left.
fn battery_low() -> bool {
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut s) != 0 && is_low(s.ACLineStatus, s.BatteryLifePercent) }
}

fn is_low(line: u8, percent: u8) -> bool {
    line == 0 && percent < 20 // 255: not known
}

/// Seconds since local midnight.
fn day_seconds() -> u32 {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    t.wHour as u32 * 3600 + t.wMinute as u32 * 60 + t.wSecond as u32
}

impl Hold {
    fn new(screen: bool, battery: bool, end: End) -> Result<Hold, Reason> {
        if battery && battery_low() {
            return Err(Reason::Battery);
        }
        Ok(Hold { _power: Power::new(screen), battery, end })
    }

    pub fn minutes(minutes: u32, c: &Choices) -> Result<Hold, Reason> {
        Self::new(c.screen, c.battery, End::Tick(ticks() + minutes as u64 * 60_000))
    }

    /// `program` is used by that mode only. Err: it would end at once.
    pub fn chosen(c: &Choices, program: Option<Process>) -> Result<Hold, Reason> {
        let end = match c.mode {
            Mode::Half => return Self::minutes(30, c),
            Mode::Hour => return Self::minutes(60, c),
            Mode::TwoHours => return Self::minutes(120, c),
            Mode::Clock => End::Time(SystemTime::now() + Duration::from_secs(secs_until(day_seconds(), c.until) as u64)),
            Mode::Program => End::Program(program.ok_or(Reason::Program)?),
            Mode::Download => End::Download(Download::new(c.rate, received(), ticks() / 1000)),
            Mode::Forever => End::Never,
        };
        Self::new(c.screen, c.battery, end)
    }

    pub fn secs_left(&self) -> Option<u64> {
        match &self.end {
            End::Tick(at) => Some(at.saturating_sub(ticks()) / 1000),
            End::Time(at) => Some(at.duration_since(SystemTime::now()).map_or(0, |d| d.as_secs())),
            _ => None,
        }
    }

    pub fn extend(&mut self, minutes: u64) {
        match &mut self.end {
            End::Tick(at) => *at += minutes * 60_000,
            End::Time(at) => *at += Duration::from_secs(minutes * 60),
            _ => {}
        }
    }

    /// Why it is over, when it is.
    pub fn over(&mut self) -> Option<Reason> {
        if self.battery && battery_low() {
            return Some(Reason::Battery);
        }
        match &mut self.end {
            End::Tick(at) => (ticks() >= *at).then_some(Reason::Time),
            End::Time(at) => (SystemTime::now() >= *at).then_some(Reason::Time),
            End::Never => None,
            End::Program(p) => p.gone().then_some(Reason::Program),
            End::Download(d) => (!d.feed(received(), ticks() / 1000)).then_some(Reason::Download),
        }
    }

    /// One line for the window and the tray's tip.
    pub fn text(&self) -> String {
        match &self.end {
            End::Never => t!("Не засыпает, пока вы не выключите.", "Staying awake until you switch it off.", tw: "保持喚醒，直到您關閉。", uk: "Не засинає, доки ви не вимкнете.", es: "Activo hasta que lo apague.", pt: "Acordado até você desligar.", de: "Bleibt wach, bis Sie es ausschalten.", fr: "Reste éveillé jusqu’à ce que vous l’arrêtiez.").to_string(),
            End::Program(p) => winrust_common::tf!("Не засыпает, пока работает {0}.", "Staying awake while {0} runs.", tw: "{0} 執行期間保持喚醒。", uk: "Не засинає, поки працює {0}.", es: "Activo mientras {0} esté en ejecución.", pt: "Acordado enquanto {0} estiver em execução.", de: "Bleibt wach, solange {0} läuft.", fr: "Reste éveillé tant que {0} fonctionne.", p.1),
            End::Download(_) => t!("Не засыпает, пока идёт загрузка.", "Staying awake while the download goes on.", tw: "下載進行期間保持喚醒。", uk: "Не засинає, поки триває завантаження.", es: "Activo mientras dure la descarga.", pt: "Acordado enquanto o download continuar.", de: "Bleibt wach, solange heruntergeladen wird.", fr: "Reste éveillé pendant le téléchargement.").to_string(),
            _ => {
                let left = super::plan::left(self.secs_left().unwrap_or(0));
                winrust_common::tf!("Не засыпает ещё {0} (ч:мм).", "Staying awake for {0} more (h:mm).", tw: "還會保持喚醒 {0}（時:分）。", uk: "Не засинатиме ще {0} (г:хх).", es: "Activo {0} más (h:mm).", pt: "Acordado por mais {0} (h:mm).", de: "Bleibt noch {0} wach (h:mm).", fr: "Encore éveillé {0} (h:mm).", left)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_battery_only_without_the_charger() {
        assert!(is_low(0, 19));
        assert!(!is_low(0, 20) && !is_low(1, 5) && !is_low(255, 5) && !is_low(0, 255));
    }
}

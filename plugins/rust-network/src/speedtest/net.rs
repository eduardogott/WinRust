//! The card the test goes through, and whether Windows counts the connection as metered. Nothing is sent.
use windows::Win32::{
    Networking::NetworkListManager::{INetworkCostManager, NetworkListManager},
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
};
use windows::core::Interface;
use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry2, MIB_IF_ROW2};
use winrust_gui::gui::from_w;

/// The name of the card that leads to the internet ("Wi-Fi", "Ethernet"); empty when it cannot be told.
pub fn adapter() -> String {
    let mut index = 0;
    // 1.1.1.1 only picks the route; nothing goes there
    if unsafe { GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut index) } != 0 {
        return String::new();
    }
    let mut row: MIB_IF_ROW2 = unsafe { std::mem::zeroed() };
    row.InterfaceIndex = index;
    if unsafe { GetIfEntry2(&mut row) } != 0 {
        return String::new();
    }
    from_w(&row.Alias)
}

/// Fixed or per-byte plans, roaming and a passed data limit (NLM_CONNECTION_COST).
fn counts(cost: u32) -> bool {
    cost & (0x2 | 0x4 | 0x1_0000 | 0x4_0000 | 0x8_0000) != 0
}

/// On a thread of its own: COM.
pub fn metered() -> bool {
    std::thread::spawn(|| unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return false;
        }
        let cost = CoCreateInstance::<_, windows::core::IUnknown>(&NetworkListManager, None, CLSCTX_ALL)
            .and_then(|m| m.cast::<INetworkCostManager>())
            .and_then(|m| {
                let mut cost = 0;
                m.GetCost(&mut cost, std::ptr::null()).map(|()| cost)
            });
        CoUninitialize();
        cost.is_ok_and(counts)
    }).join().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_costs() {
        assert!(!super::counts(0) && !super::counts(1));
        assert!(super::counts(2) && super::counts(4) && super::counts(0x4_0000));
        let _ = (super::adapter(), super::metered());
    }
}

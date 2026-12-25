//! The GPU widget's number.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32};

/// The last reading; a worker takes the next one: Windows goes through every process's engines for it, too slow for the
/// bar's own thread.
pub(super) fn percent() -> u32 {
    static BUSY: AtomicBool = AtomicBool::new(false);
    static LAST: AtomicU32 = AtomicU32::new(0);
    crate::shared::spawn_one(&BUSY, || LAST.store(load(), Relaxed));
    LAST.load(Relaxed)
}

/// Busy percent of the graphics card as Task Manager counts it: the processes of one engine add up, the busiest engine wins.
fn load() -> u32 {
    use windows_sys::Win32::System::Performance::*;
    static QUERY: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
    let &Some((query, counter)) = QUERY.get_or_init(|| unsafe {
        let (mut q, mut c) = (std::ptr::null_mut(), std::ptr::null_mut());
        let path = wide(r"\GPU Engine(*)\Utilization Percentage");
        (PdhOpenQueryW(null(), 0, &mut q) == 0 && PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) == 0).then_some((q as usize, c as usize))
    }) else { return 0 };
    unsafe {
        if PdhCollectQueryData(query as _) != 0 {
            return 0;
        }
        let (mut size, mut count) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(counter as _, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) != PDH_MORE_DATA || size == 0 {
            return 0;
        }
        let mut buf = vec![0u64; size as usize / 8 + 8]; // u64: the alignment the items need
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(counter as _, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
            return 0;
        }
        busiest_engine((0..count as usize).filter_map(|i| {
            let it = &*items.add(i);
            if it.szName.is_null() || it.FmtValue.CStatus != 0 {
                return None;
            }
            let v = it.FmtValue.Anonymous.doubleValue;
            if v == 0.0 {
                return None; // idle, as most of the hundreds are: it adds nothing to its engine
            }
            let n = (0..).take_while(|&n| *it.szName.add(n) != 0).count();
            Some((String::from_utf16_lossy(std::slice::from_raw_parts(it.szName, n)), v))
        }))
    }
}

/// Instances are "pid_1_luid_A_B_phys_0_eng_3_engtype_3D": one engine is everything after the process id.
fn busiest_engine(items: impl Iterator<Item = (String, f64)>) -> u32 {
    let mut sum = std::collections::HashMap::new();
    for (name, v) in items {
        let engine = name.find("luid_").map_or(name.as_str(), |i| &name[i..]).to_string();
        *sum.entry(engine).or_insert(0.0) += v;
    }
    sum.into_values().fold(0.0, f64::max).clamp(0.0, 100.0).round() as u32
}

#[cfg(test)]
mod tests {
    #[test]
    fn processes_of_one_engine_add_up() {
        let v = [("pid_1_luid_A_eng_0_engtype_3D", 20.0), ("pid_2_luid_A_eng_0_engtype_3D", 30.0), ("pid_1_luid_A_eng_1_engtype_Copy", 40.0)];
        assert_eq!(super::busiest_engine(v.iter().map(|&(n, x)| (n.to_string(), x))), 50);
    }
}

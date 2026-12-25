//! Things out of an archive as real files, for the clipboard, drag and "open with": the caller waits for the answer.
use super::*;
use super::walk::adopt;
use crate::{arc, exact as fs, zipx};
use std::{path::PathBuf, sync::atomic::AtomicUsize, time::Duration};
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_PAINT, QS_SENDMESSAGE, WM_PAINT};

const QUICK: Duration = Duration::from_millis(400); // work that ends within this needs no progress window

/// Lets the window paint and answer other threads (the password question comes that way) for a moment, but take no input.
fn breathe() {
    unsafe {
        MsgWaitForMultipleObjectsEx(0, std::ptr::null(), 10, QS_SENDMESSAGE | QS_PAINT, MWMO_INPUTAVAILABLE);
        let mut m: MSG = std::mem::zeroed();
        // also delivers what other threads sent; a window that cannot paint now must not keep us here
        for _ in 0..8 {
            if PeekMessageW(&mut m, std::ptr::null_mut(), WM_PAINT, WM_PAINT, PM_REMOVE) == 0 { break; }
            DispatchMessageW(&m);
        }
    }
}

/// Runs `f` on a worker and waits for it. Longer work gets the progress window with its Cancel button, unless that one is
/// busy with another job.
pub(crate) fn wait_for<T: Send>(what: String, f: impl FnOnce(&Progress) -> Result<T, String> + Send) -> Result<T, String> {
    let p = Progress::new(what);
    let r = std::thread::scope(|s| {
        let worker = s.spawn(|| { let r = f(&p); unsafe { crate::progress::job_ended() }; r });
        let since = Instant::now();
        while !worker.is_finished() && since.elapsed() < QUICK { breathe(); }
        let shown = !worker.is_finished() && adopt(&p);
        if shown { crate::progress::wait_for_result(|| worker.is_finished()); }
        while !worker.is_finished() { breathe(); }
        let r = worker.join().unwrap_or_else(|_| Err("panic".into()));
        if shown { complete(&p, r.is_err() && !p.cancelled()); }
        r
    });
    if p.cancelled() { return Err(String::new()); } // the user knows
    r
}

/// Extracts `names` of an archive into a temp folder; one path per name. Folders of earlier days are cleaned up here.
/// An empty error: called off by the user.
pub(crate) fn materialize(from: &Path, names: &[String]) -> Result<Vec<PathBuf>, String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    wait_for(extract_label(&from.file_name().unwrap_or_default().to_string_lossy()), |p| {
        let root = std::env::temp_dir().join("WinRust-zip");
        clean_up(&root);
        // never into a folder an earlier run (same process id) left behind
        let out = loop {
            let out = root.join(format!("{}-{}", std::process::id(), N.fetch_add(1, Relaxed)));
            if !out.exists() { break out; }
        };
        p.set_current(from);
        arc::extract(from, &out, Some(names), |t| p.total_bytes.store(t, Relaxed), |n| { p.bytes.fetch_add(n, Relaxed); p.wait() })
            .inspect_err(|_| _ = fs::remove_dir_all(&out))?;
        let _ = std::fs::write(out.with_extension("done"), ""); // newer than anything just taken out
        Ok(names.iter().map(|n| out.join(zipx::plain_name(n.rsplit('/').next().unwrap_or(n)))).collect())
    })
}

fn clean_up(root: &Path) {
    for e in fs::read_dir(root).into_iter().flatten().flatten() {
        if e.path().is_dir() && e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(86_400)) {
            // a folder somebody has worked in stays: those edits exist nowhere else
            let marker = e.path().with_extension("done");
            let since = fs::metadata(&marker).and_then(|m| m.modified())
                .or_else(|_| e.metadata().and_then(|m| m.created()).map(|t| t + Duration::from_secs(60)));
            if since.is_ok_and(|since| !changed_after(&e.path(), since)) {
                let _ = fs::remove_dir_all(e.path());
                let _ = fs::remove_file(marker);
            }
        }
    }
}

/// Some file under `dir` was written after `since`.
fn changed_after(dir: &Path, since: std::time::SystemTime) -> bool {
    fs::read_dir(dir).into_iter().flatten().flatten().any(|e| match e.metadata() {
        Ok(m) if m.is_dir() => changed_after(&e.path(), since),
        Ok(m) => m.modified().is_ok_and(|t| t > since),
        Err(_) => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caller_gets_the_answer_and_a_cancel_is_a_silent_error() {
        assert_eq!(wait_for("x".into(), |_| Ok(5)), Ok(5));
        assert_eq!(wait_for::<()>("x".into(), |_| Err("no".into())), Err("no".into()));
        assert_eq!(wait_for::<()>("x".into(), |p| { p.cancel.store(true, Relaxed); Err("cancelled".into()) }), Err(String::new()));
    }

    #[test]
    fn an_edited_temp_folder_is_noticed() {
        let d = std::env::temp_dir().join(format!("rx-edited-{}", std::process::id()));
        fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/a.txt"), "a").unwrap();
        let now = std::time::SystemTime::now();
        let hour = std::time::Duration::from_secs(3600);
        assert!(!changed_after(&d, now + hour));
        assert!(changed_after(&d, now - hour));
        let _ = fs::remove_dir_all(&d);
    }
}

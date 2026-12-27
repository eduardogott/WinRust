//! "Secure delete": the selection is looked at on a worker, asked about with No as the answer, then each file is written
//! over once with random bytes, renamed and deleted (jobs/shred.rs). Nothing goes to the Recycle Bin or to undo.
pub(crate) mod disk;
pub(crate) mod rules;
pub(crate) mod scan;
pub(crate) mod texts;

use crate::*;
use rules::Kind;
use scan::Plan;

static LOOKING: AtomicBool = AtomicBool::new(false);

/// Rows of a drive or folder on disk; not drives themselves.
pub(crate) fn can(paths: &[PathBuf]) -> bool { !paths.is_empty() && paths.iter().all(|p| p.parent().is_some() && p.is_absolute()) }

/// Looks through the selection away from the window; the answer comes back as WM_SHRED.
pub(crate) fn start(h: HWND, paths: Vec<PathBuf>) {
    if LOOKING.swap(true, Relaxed) { return; }
    let h = h as isize;
    std::thread::spawn(move || {
        let plan = scan::plan(&paths, &scan::Guard::system(), scan::MAX_ITEMS);
        LOOKING.store(false, Relaxed);
        let _ = wm::SHRED.post(h, plan);
    });
}

fn question(plan: &Plan) -> String {
    let mut s = format!("{}\n\n{}", texts::question(plan.count(Kind::File), plan.count(Kind::Folder), &size_text(plan.bytes)), texts::warning());
    let links = plan.count(Kind::Link);
    if links > 0 { s += &format!("\n\n{}", texts::links(links)); }
    if !plan.left.is_empty() { s += &format!("\n\n{}{}", texts::left_alone(plan.left.len()), texts::listed(&plan.left)); }
    s
}

/// On the window's thread: the question, No unless said otherwise.
pub(crate) fn answered(h: HWND, plan: Plan) {
    if plan.too_many { return warn(h, &texts::too_many(scan::MAX_ITEMS)); }
    if plan.items.is_empty() {
        if !plan.left.is_empty() { warn(h, &format!("{}{}", texts::left_alone(plan.left.len()), texts::listed(&plan.left))); }
        return;
    }
    let yes = unsafe { MessageBoxW(h, w(&question(&plan)).as_ptr(), w(texts::title()).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND) } == IDYES;
    if yes { jobs::shred(h as isize, plan); }
}

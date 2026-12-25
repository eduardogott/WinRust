//! What needs COM: the Task Scheduler (its files are for administrators only) and shortcuts.
use winrust_common::autostart::{Item, Source, at_start, parse_task, tag};
use windows::{
    Win32::{
        Foundation::VARIANT_BOOL,
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, STGM_READ},
            TaskScheduler::{ITaskFolder, ITaskService, TASK_ENUM_HIDDEN, TaskScheduler},
            Variant::VARIANT,
        },
        UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink},
    },
    core::{BSTR, HSTRING, Interface, Result},
};

/// COM for this thread while it lives. Every worker makes its own.
pub struct Apartment(bool);

impl Apartment {
    pub fn new() -> Self {
        Apartment(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

const MAX_TASKS: usize = 5000;
/// Windows' own tasks. The rest of \Microsoft (Office, Visual Studio) is shown.
const WINDOWS: &str = r"\Microsoft\Windows";

fn service() -> Result<ITaskService> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        Ok(s)
    }
}

/// (command, enabled) of a task that starts at sign-in or boot. One that calls a component shows the component's id.
fn command(xml: &str) -> Option<String> {
    parse_task(xml).map(|t| t.0).or_else(|| at_start(xml).then(|| tag(xml, "ClassId").map(|id| format!("COM {}", id.trim())))?)
}

fn collect(folder: &ITaskFolder, out: &mut Vec<Item>, depth: usize) -> Result<()> {
    unsafe {
        let tasks = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        for i in 1..=tasks.Count()? {
            let Ok(t) = tasks.get_Item(&VARIANT::from(i)) else { continue };
            let (Ok(path), Ok(xml)) = (t.Path(), t.Xml()) else { continue };
            if let Some(command) = command(&xml.to_string()) {
                out.push(Item { name: path.to_string(), command, source: Source::Task, enabled: t.Enabled().is_ok_and(|e| e.as_bool()) });
            }
        }
        if depth == 0 || out.len() > MAX_TASKS {
            return Ok(());
        }
        let folders = folder.GetFolders(0)?;
        for i in 1..=folders.Count()? {
            let Ok(f) = folders.get_Item(&VARIANT::from(i)) else { continue };
            if !f.Path().is_ok_and(|p| p.to_string().eq_ignore_ascii_case(WINDOWS)) {
                let _ = collect(&f, out, depth - 1); // a folder that may not be read hides only itself
            }
        }
        Ok(())
    }
}

/// The tasks this user may see. None: the Task Scheduler does not answer.
pub fn tasks() -> Option<Vec<Item>> {
    let mut out = vec![];
    let root = service().and_then(|s| unsafe { s.GetFolder(&BSTR::from("\\")) }).ok()?;
    collect(&root, &mut out, 16).ok()?;
    Some(out)
}

fn code(e: windows::core::Error) -> u32 {
    // HRESULT_FROM_WIN32 back to the plain code
    let c = e.code().0 as u32;
    if c >> 16 == 0x8007 { c & 0xffff } else { c }
}

fn root() -> std::result::Result<ITaskFolder, u32> {
    service().and_then(|s| unsafe { s.GetFolder(&BSTR::from("\\")) }).map_err(code)
}

pub fn set_task(path: &str, on: bool) -> std::result::Result<(), u32> {
    unsafe { root()?.GetTask(&BSTR::from(path)).and_then(|t| t.SetEnabled(VARIANT_BOOL::from(on))).map_err(code) }
}

pub fn task_xml(path: &str) -> std::result::Result<String, u32> {
    unsafe { root()?.GetTask(&BSTR::from(path)).and_then(|t| t.Xml()).map(|x| x.to_string()).map_err(code) }
}

pub fn delete_task(path: &str) -> std::result::Result<(), u32> {
    unsafe { root()?.DeleteTask(&BSTR::from(path), 0).map_err(code) }
}

/// What a shortcut starts, (file, arguments) as written in it: nothing is searched for, no window comes up.
pub fn shortcut(lnk: &str) -> Option<(String, String)> {
    let mut path = [0u16; 1024];
    let mut args = [0u16; 2048];
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        link.GetPath(&mut path, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let _ = link.GetArguments(&mut args);
    }
    let (path, args) = (winrust_gui::gui::from_w(&path), winrust_gui::gui::from_w(&args));
    (!path.is_empty()).then_some((path, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_without_a_program_shows_its_component() {
        let xml = "<Task><Triggers><BootTrigger/></Triggers><Actions><ComHandler><ClassId>{A-1}</ClassId></ComHandler></Actions></Task>";
        assert_eq!(command(xml).as_deref(), Some("COM {A-1}"));
        assert_eq!(command(&xml.replace("BootTrigger", "TimeTrigger")), None);
        assert_eq!(command("<Triggers><LogonTrigger/></Triggers>"), None);
        assert_eq!(command("<Triggers><LogonTrigger/></Triggers><Exec><Command>a.exe</Command></Exec>").as_deref(), Some("a.exe"));
    }

    #[test]
    fn error_codes_are_plain() {
        let e = |hr: i32| code(windows::core::HRESULT(hr).into());
        assert_eq!((e(0x80070005u32 as i32), e(0x80041318u32 as i32)), (5, 0x80041318));
    }

    #[test]
    fn the_scheduler_answers_or_not_but_never_panics() {
        let _com = Apartment::new();
        for t in tasks().unwrap_or_default() {
            assert!(t.name.starts_with('\\') && t.source == Source::Task);
        }
        assert!(set_task(r"\no such task winrust", false).is_err() && task_xml("").is_err());
        assert_eq!(shortcut(r"C:\no\such.lnk"), None);
    }
}

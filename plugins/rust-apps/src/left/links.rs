//! Leftover shortcuts in the start menu and on the desktop, and start menu folders that hold nothing else.
use super::{Item, Kind, Why, scan::Search};
use std::{os::windows::fs::MetadataExt, path::Path};
use windows::{Win32::{Storage::FileSystem::WIN32_FIND_DATAW, System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ}, UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink}}, core::{HSTRING, Interface}};
use winrust_common::{apps::is_gone, programs::expand};

const MAX_FILES: usize = 4000;
const MAX_DEPTH: u32 = 4;

/// Where a shortcut leads, as written in it: nothing is searched for or repaired. None: not to a file.
pub fn target(lnk: &str) -> Option<String> {
    let path = unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        let (mut b, mut data) = ([0u16; 1024], WIN32_FIND_DATAW::default());
        link.GetPath(&mut b, &mut data, SLGP_RAWPATH.0 as u32).ok()?;
        String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0)?])
    };
    let path = expand(&path);
    (path.as_bytes().get(1..3) == Some(b":\\")).then_some(path)
}

/// The files below `dir` (full paths); None when there are too many, a link among them, or something cannot be read.
fn files(dir: &Path, depth: u32, out: &mut Vec<String>) -> Option<()> {
    for e in std::fs::read_dir(dir).ok()? {
        let e = e.ok()?;
        let m = e.metadata().ok()?;
        if m.file_attributes() & 0x400 != 0 || depth > MAX_DEPTH || out.len() > MAX_FILES {
            return None;
        }
        if m.is_dir() { files(&e.path(), depth + 1, out)? } else { out.push(e.path().into_os_string().into_string().ok()?) }
    }
    Some(())
}

fn is_lnk(f: &str) -> bool {
    f.get(f.len().saturating_sub(4)..).is_some_and(|e| e.eq_ignore_ascii_case(".lnk"))
}

/// Holds the start menu folder nothing but shortcuts, all of which lead nowhere any more (or to where `ours` says)?
pub fn dead_menu(dir: &str, ours: impl Fn(&str) -> bool) -> bool {
    let mut v = vec![];
    if files(Path::new(dir), 0, &mut v).is_none() {
        return false;
    }
    let mut dead = 0;
    for f in &v {
        let low = f.to_lowercase();
        if is_lnk(f) {
            // one that leads to no file (a web page, a control panel page) may be somebody else's
            if !target(f).is_some_and(|t| ours(&t) || is_gone(&t)) {
                return false;
            }
            dead += 1;
        } else if !low.ends_with(".url") && !low.ends_with(r"\desktop.ini") {
            return false;
        }
    }
    dead > 0 || v.is_empty()
}

pub fn find(s: &mut Search) {
    let _com = crate::com::Com::start();
    let roots: Vec<String> = s.world.links.iter().chain(&s.world.shared_links).cloned().collect();
    for root in roots {
        let menu = root.contains(r"\start menu\");
        if menu {
            for d in super::scan::dirs(&root) {
                let path = format!(r"{root}\{d}");
                if (s.who.names.is_name(&d) || (s.who.names.is_publisher(&d) && !s.who.names.hands_off())) && s.world.link(&path, true, false).is_ok() && dead_menu(&path, |t| s.in_sure(t)) {
                    s.add(Item::new(Kind::Menu, path), Why::Named, true, None);
                }
            }
        }
        let mut v = vec![];
        if menu {
            let _ = files(Path::new(&root), 0, &mut v); // what was read until something was in the way still counts
        } else if let Ok(rd) = std::fs::read_dir(&root) {
            v.extend(rd.flatten().take(MAX_FILES).filter_map(|e| e.path().into_os_string().into_string().ok()));
        }
        for f in v.into_iter().filter(|f| is_lnk(f)) {
            let Some(t) = target(&f).filter(|t| s.inside(t)) else { continue };
            if s.world.link(&f, false, false).is_ok() && s.world.points(&t).is_ok() {
                let sure = s.in_sure(&t) || is_gone(&t);
                s.add(Item::new(Kind::Link, f), Why::Points, sure, None);
            }
        }
    }
}

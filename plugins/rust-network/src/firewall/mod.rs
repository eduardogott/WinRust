//! Windows Firewall through its COM API: is it on, which programs did we block, and the elevated copy of this exe that
//! adds and removes the rules.
pub mod ask;
pub mod rules;

use rules::*;
use std::path::Path;
use windows::{
    Win32::{
        Foundation::VARIANT_TRUE,
        NetworkManagement::WindowsFirewall::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IDispatch},
            Ole::IEnumVARIANT,
            Variant::VARIANT,
        },
    },
    core::{BSTR, Interface, Result},
};

/// Whether a block has any effect right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Health {
    #[default]
    Works,
    /// Switched off for a network this PC is on.
    Off,
    /// A policy of the organization makes Windows ignore local rules.
    Policy,
    /// The firewall service does not answer.
    Unknown,
}

#[derive(Clone, Default, Debug)]
pub struct Firewall {
    pub health: Health,
    pub blocks: Vec<Block>,
}

/// Call once on every thread that uses this module; the thread ends with the program.
pub fn init_thread() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn policy() -> Result<INetFwPolicy2> {
    unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }
}

fn health(p: &INetFwPolicy2) -> Result<Health> {
    unsafe {
        let active = p.CurrentProfileTypes()?;
        for profile in [NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC] {
            if active & profile.0 != 0 && !p.get_FirewallEnabled(profile)?.as_bool() {
                return Ok(Health::Off);
            }
        }
        Ok(if p.LocalPolicyModifyState()? == NET_FW_MODIFY_STATE_GP_OVERRIDE { Health::Policy } else { Health::Works })
    }
}

/// Every rule of ours. An error on the way is an error of the whole: "none left" must never be a half-read list.
fn ours(p: &INetFwPolicy2) -> Result<Vec<Rule>> {
    let mut found = vec![];
    unsafe {
        let all: IEnumVARIANT = p.Rules()?._NewEnum()?.cast()?;
        loop {
            let mut item = [VARIANT::default()];
            let mut n = 0;
            all.Next(&mut item, &mut n).ok()?;
            if n == 0 {
                return Ok(found);
            }
            let r: INetFwRule = IDispatch::try_from(&item[0])?.cast()?;
            let name = r.Name()?.to_string();
            if !name.starts_with(PREFIX) {
                continue;
            }
            let works = r.Enabled()?.as_bool() && r.Action()? == NET_FW_ACTION_BLOCK;
            found.extend(Rule::new(name, &r.ApplicationName()?.to_string(), r.Direction()? == NET_FW_RULE_DIR_OUT, works));
        }
    }
}

/// The state for the window; needs no administrator rights.
pub fn read() -> Firewall {
    let state = policy().and_then(|p| Ok(Firewall { health: health(&p)?, blocks: blocks(&ours(&p)?) }));
    let mut state = state.unwrap_or(Firewall { health: Health::Unknown, blocks: vec![] });
    state.blocks.iter_mut().for_each(|b| b.gone = !Path::new(&b.path).exists());
    state
}

fn add(p: &INetFwPolicy2, path: &str, out: bool) -> Result<()> {
    unsafe {
        let r: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
        r.SetName(&BSTR::from(rule_name(path, out)))?;
        r.SetGrouping(&BSTR::from(GROUP))?;
        r.SetApplicationName(&BSTR::from(path))?;
        r.SetDirection(if out { NET_FW_RULE_DIR_OUT } else { NET_FW_RULE_DIR_IN })?;
        r.SetAction(NET_FW_ACTION_BLOCK)?;
        r.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
        r.SetEnabled(VARIANT_TRUE)?;
        p.Rules()?.Add(&r)
    }
}

/// Removes our rules that `which` picks, then looks again: Remove takes one rule of a name and says nothing when
/// there was none.
fn remove(p: &INetFwPolicy2, which: impl Fn(&Rule) -> bool) -> Result<i32> {
    for _ in 0..4 {
        let left: Vec<Rule> = ours(p)?.into_iter().filter(&which).collect();
        if left.is_empty() {
            return Ok(OK);
        }
        for r in left {
            unsafe { p.Rules()?.Remove(&BSTR::from(r.name.as_str()))? };
        }
    }
    Ok(NOT_DONE)
}

fn block(p: &INetFwPolicy2, path: &str) -> Result<i32> {
    let whole = |p| Ok::<_, windows::core::Error>(blocks(&ours(p)?).iter().any(|b| same_path(&b.path, path) && b.whole()));
    if whole(p)? {
        return Ok(OK);
    }
    remove(p, |r| same_path(&r.app, path))?; // half a block, or one switched off in Windows' own window
    if let Err(e) = add(p, path, true).and_then(|_| add(p, path, false)) {
        let _ = remove(p, |r| same_path(&r.app, path));
        return Err(e);
    }
    Ok(if whole(p)? { OK } else { NOT_DONE })
}

/// The rules as the registry keeps them, for when the firewall service is off and its API does not answer: with none
/// of ours there is nothing to take back, and uninstalling WinRust must not fail over it.
fn none_in_registry() -> bool {
    const KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
    winrust_common::reg::values(KEY).iter().all(|(_, ty, data)| winrust_common::reg::text(*ty, data).is_none_or(|rule| !ours_in_registry(&rule)))
}

/// What the elevated copy of this exe does; the result is its exit code. No window, no message: the caller reports.
pub fn run(action: Action) -> i32 {
    init_thread();
    if let Action::Block { path, windows } = &action {
        if !Path::new(path).is_file() {
            return BAD_ARGUMENT;
        }
        if !windows && part_of_windows(path, &windows_dir()) {
            return PART_OF_WINDOWS;
        }
    }
    let admin = winrust_common::proc::elevated();
    if action == Action::UnblockAll {
        // looked up first: with nothing to remove no rights are needed
        match policy().and_then(|p| ours(&p)) {
            Ok(rules) if rules.is_empty() => return OK,
            Err(e) => return if none_in_registry() { OK } else { code(&e) },
            _ => {}
        }
    }
    if !admin {
        return NOT_ADMIN;
    }
    let done = policy().and_then(|p| match &action {
        Action::Block { path, .. } => block(&p, path),
        Action::Unblock(path) => remove(&p, |r| same_path(&r.app, path)),
        Action::UnblockAll => remove(&p, |_| true),
    });
    done.unwrap_or_else(|e| code(&e))
}

fn code(e: &windows::core::Error) -> i32 {
    if e.code().0 == 0 { NOT_DONE } else { e.code().0 }
}

pub fn windows_dir() -> String {
    let explorer = winrust_common::launch::system_program("explorer.exe");
    explorer.rsplit_once('\\').map_or(explorer.clone(), |p| p.0.to_string())
}

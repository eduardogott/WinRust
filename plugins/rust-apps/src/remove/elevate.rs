//! The administrator copy of this program and the pipe to it.
//!
//! What the copy believes: nothing. Any program of the user can start it (Windows asks first) and say anything to it, so it
//! shows the list it got in a window of its own, which other programs cannot click in, and removes only what the user
//! agrees to there and what its own reading of this PC allows: folders below Program Files and ProgramData, HKLM keys,
//! services and tasks that belong to no program still installed (`left/policy.rs`, asked again right before each removal).
//! No file is passed that somebody could swap; what comes afterwards through the pipe can only shorten the list.
use super::{Done, apply, os, wire, world};
use crate::left::Item;
use std::{fs::File, io::{self, Read, Write}, os::windows::{fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}}, time::Duration};
use windows_sys::Win32::{
    Foundation::*,
    Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION},
    System::{Pipes::*, Threading::{GetProcessId, WaitForSingleObject}},
    UI::{Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW}, WindowsAndMessaging::SW_SHOW},
};
use winrust_common::{proc, t};

/// The first argument of the administrator copy; the second is the end of the pipe's name.
pub const ARG: &str = "--remove";
/// Longest message: 1000 items of a path of the longest kind would still fit.
const MAX: usize = 4 << 20;

fn pipe_name(id: &str) -> String {
    format!(r"\\.\pipe\winrust-apps-{id}")
}

fn send(p: &mut File, s: &str) -> io::Result<()> {
    if s.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    p.write_all(&(s.len() as u32).to_le_bytes())?;
    p.write_all(s.as_bytes())
}

fn receive(p: &mut impl Read) -> io::Result<String> {
    let mut n = [0u8; 4];
    p.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut b = vec![];
    p.take(n as u64).read_to_end(&mut b)?;
    if b.len() != n {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    String::from_utf8(b).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn lost() -> String {
    t!("Связь с копией с правами администратора прервалась. Проверьте, что удалено", "The connection to the administrator copy was lost. Check what was removed", ja: "管理者権限のコピーとの接続が失われました。何が削除されたか確認してください", pt: "A conexão com a cópia de administrador foi perdida. Verifique o que foi removido", zh: "与管理员副本的连接已断开。请检查删除了哪些内容", es: "Se perdió la conexión con la copia de administrador. Compruebe qué se quitó", de: "Die Verbindung zur Kopie mit Administratorrechten ist abgebrochen. Prüfen Sie, was entfernt wurde", fr: "La connexion avec la copie administrateur a été perdue. Vérifiez ce qui a été supprimé", tr: "Yönetici kopyasıyla bağlantı kesildi. Nelerin kaldırıldığını denetleyin", tw: "與系統管理員權限複本的連線已中斷。請檢查已移除的項目", ko: "관리자 복사본과의 연결이 끊어졌습니다. 제거된 항목을 확인하세요", uk: "Зв’язок із копією з правами адміністратора перервано. Перевірте, що видалено").into()
}

fn random() -> Option<String> {
    let mut b = [0u8; 16];
    let ok = unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), 16, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } >= 0;
    ok.then(|| b.iter().map(|b| format!("{b:02x}")).collect())
}

/// The administrator copy after the user has agreed to the list.
pub struct Helper {
    pipe: File,
    len: usize,
    _process: OwnedHandle,
}

impl Helper {
    /// Starts it (Windows asks), hands it the list and waits for the user's answer. Err: see `remove::run`.
    pub fn ask(owner: isize, label: &str, list: &[Item]) -> Result<Helper, String> {
        let odd = || t!("Не удалось передать список копии с правами администратора", "The list could not be passed to the administrator copy", ja: "一覧を管理者権限のコピーに渡せませんでした", pt: "Não foi possível passar a lista para a cópia de administrador", zh: "无法将列表传给管理员副本", es: "No se pudo pasar la lista a la copia de administrador", de: "Die Liste konnte nicht an die Kopie mit Administratorrechten übergeben werden", fr: "La liste n’a pas pu être transmise à la copie administrateur", tr: "Liste yönetici kopyasına aktarılamadı", tw: "無法將清單傳給系統管理員權限的複本", ko: "목록을 관리자 복사본에 전달할 수 없습니다", uk: "Не вдалося передати список копії з правами адміністратора").to_string();
        let text = wire::encode(list).filter(|_| list.len() <= wire::MAX_ITEMS).ok_or_else(odd)?;
        let id = random().ok_or_else(odd)?;
        let (pipe, handle) = unsafe {
            let name: Vec<u16> = pipe_name(&id).encode_utf16().chain([0]).collect();
            let h = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 65536, 65536, 0, std::ptr::null());
            if h == INVALID_HANDLE_VALUE {
                return Err(os(GetLastError()));
            }
            (File::from_raw_handle(h), h)
        };
        let process = start(owner, &id)?;
        let mut pipe = connect(pipe, handle, &process).ok_or_else(odd)?;
        let answer = send(&mut pipe, &text).and_then(|()| send(&mut pipe, label)).and_then(|()| receive(&mut pipe)).map_err(|_| odd())?;
        if answer == "1" { Ok(Helper { pipe, len: list.len(), _process: process }) } else { Err(if answer == "0" { String::new() } else { odd() }) }
    }

    /// Lets it remove the items of `mask`. An answer for each item; those not in `mask` say nothing.
    pub fn finish(mut self, mask: &[bool]) -> Vec<Done> {
        let r = send(&mut self.pipe, &wire::unmask(mask)).and_then(|()| receive(&mut self.pipe));
        r.ok().and_then(|s| wire::read_results(&s, self.len)).unwrap_or_else(|| vec![Err(lost()); self.len])
    }
}

fn start(owner: isize, id: &str) -> Result<OwnedHandle, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file, args) = (w("runas"), w(&exe.to_string_lossy()), w(&format!("{ARG} {id}")));
    unsafe {
        let mut e: SHELLEXECUTEINFOW = std::mem::zeroed();
        e.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        e.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        e.hwnd = owner as HWND;
        (e.lpVerb, e.lpFile, e.lpParameters) = (verb.as_ptr(), file.as_ptr(), args.as_ptr());
        e.nShow = SW_SHOW;
        if ShellExecuteExW(&mut e) == 0 {
            let code = GetLastError();
            return Err(if code == ERROR_CANCELLED { String::new() } else { os(code) });
        }
        if e.hProcess.is_null() {
            return Err(os(ERROR_INVALID_HANDLE));
        }
        Ok(OwnedHandle::from_raw_handle(e.hProcess))
    }
}

/// Waits until the copy is at the other end, or has ended. Somebody else at the other end: None.
fn connect(pipe: File, h: HANDLE, process: &OwnedHandle) -> Option<File> {
    unsafe {
        loop {
            if ConnectNamedPipe(h, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED {
                break;
            }
            if GetLastError() != ERROR_PIPE_LISTENING || WaitForSingleObject(process.as_raw_handle(), 50) != WAIT_TIMEOUT {
                return None;
            }
        }
        let (mut pid, mode) = (0, PIPE_READMODE_BYTE | PIPE_WAIT);
        let same = GetNamedPipeClientProcessId(h, &mut pid) != 0 && pid != 0 && pid == GetProcessId(process.as_raw_handle());
        (same && SetNamedPipeHandleState(h, &mode, std::ptr::null(), std::ptr::null()) != 0).then_some(pipe)
    }
}

/// The administrator copy: `args` are what follows `ARG`. The process' exit code.
pub fn child(args: &[String]) -> i32 {
    let [id] = args else { return 2 };
    if !proc::elevated() || id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return 2;
    }
    let mut open = std::fs::OpenOptions::new();
    // whoever made the pipe may see who we are, not act as us
    open.read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION);
    let mut pipe = None;
    for _ in 0..20 {
        pipe = open.open(pipe_name(id)).ok();
        if pipe.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    pipe.and_then(|p| serve(p).ok()).map_or(1, |()| 0)
}

fn serve(mut pipe: File) -> io::Result<()> {
    let list = wire::decode(&receive(&mut pipe)?).ok_or(io::ErrorKind::InvalidData)?;
    let label: String = receive(&mut pipe)?.chars().filter(|c| !c.is_control()).take(200).collect();
    let yes = crate::ui::ask::ask(std::ptr::null_mut(), &label, &list);
    send(&mut pipe, if yes { "1" } else { "0" })?;
    if !yes {
        return Ok(());
    }
    let mask = wire::mask(&receive(&mut pipe)?, list.len()).ok_or(io::ErrorKind::InvalidData)?;
    let w = world(&list, true);
    let done = apply(&list, &w, true, |i| mask[i] && list[i].is_machine(&w));
    send(&mut pipe, &wire::results(&done.into_iter().map(|r| r.unwrap_or(Ok(()))).collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_whole_and_bounded() {
        let msg = |n: u32, b: &[u8]| receive(&mut [&n.to_le_bytes()[..], b].concat().as_slice());
        assert_eq!(msg(2, "ü".as_bytes()).unwrap(), "ü");
        assert_eq!(msg(0, b"").unwrap(), "");
        assert!(msg(5, b"abc").is_err() && msg(u32::MAX, b"abc").is_err() && msg(1, &[0xFF]).is_err());
        assert!(receive(&mut &b"ab"[..]).is_err());
    }

    #[test]
    fn the_copy_runs_only_with_a_pipe_of_ours() {
        let (a, b) = (random().unwrap(), random().unwrap());
        assert!(a.len() == 32 && a != b);
        for bad in [&[][..], &["x".to_string()], &[r"..\other-pipe-with-32-characters!".to_string()], &[a, b]] {
            assert_eq!(child(bad), 2);
        }
    }
}

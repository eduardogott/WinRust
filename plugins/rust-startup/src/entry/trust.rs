//! Who signed a file: WinVerifyTrust on the file itself, else on the catalog of Windows that lists it. Never asks the network.
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE},
    Security::{Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW, Catalog::*}, WinTrust::*},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_DELETE, FILE_SHARE_READ, OPEN_EXISTING},
};
use winrust_gui::gui::{from_w, w};

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Sign {
    /// Not looked at yet.
    #[default]
    Pending,
    /// A valid signature of this name.
    By(String),
    No,
    /// Signed, but the file was changed or the certificate is not trusted.
    Broken,
    Unknown,
}

/// Windows itself and Microsoft's programs. Not "Microsoft Windows Hardware Compatibility Publisher": that one signs drivers of others.
pub fn microsoft(name: &str) -> bool {
    matches!(name, "Microsoft Corporation" | "Microsoft Windows" | "Microsoft Windows Publisher")
}

/// Programs that run whatever they are given: Microsoft's signature on them says nothing about the entry.
pub fn runs_others(file: &str) -> bool {
    const HOSTS: [&str; 24] = [
        "cmd", "powershell", "powershell_ise", "pwsh", "wscript", "cscript", "mshta", "rundll32", "regsvr32", "msiexec", "msbuild", "installutil",
        "regasm", "regsvcs", "forfiles", "conhost", "explorer", "schtasks", "bash", "wsl", "wt", "hh", "pcalua", "control",
    ];
    let name = file.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    HOSTS.contains(&name.strip_suffix(".exe").unwrap_or(&name))
}

const NO_SIGNATURE: u32 = 0x800B_0100;
const NOT_SIGNABLE: [u32; 2] = [0x800B_0003, 0x800B_0001]; // the format has no signatures

pub fn check(path: &str) -> Sign {
    // a file that is not there has no signature to call invalid
    if std::fs::metadata(path).is_err() {
        return Sign::Unknown;
    }
    let path = w(path);
    let mut file = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: path.as_ptr(), hFile: null_mut(), pgKnownSubject: null_mut() };
    match verify(WTD_CHOICE_FILE, WINTRUST_DATA_0 { pFile: &mut file }) {
        Sign::No | Sign::Unknown => by_catalog(&path),
        s => s,
    }
}

fn verify(choice: WINTRUST_DATA_UNION_CHOICE, what: WINTRUST_DATA_0) -> Sign {
    unsafe {
        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = choice;
        data.Anonymous = what;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let rc = WinVerifyTrust(INVALID_HANDLE_VALUE, &mut action, (&mut data as *mut WINTRUST_DATA).cast()) as u32; // no window
        let sign = match rc {
            0 => signer(data.hWVTStateData).map_or(Sign::Unknown, Sign::By),
            NO_SIGNATURE => Sign::No,
            c if NOT_SIGNABLE.contains(&c) => Sign::Unknown,
            _ => Sign::Broken,
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(INVALID_HANDLE_VALUE, &mut action, (&mut data as *mut WINTRUST_DATA).cast());
        sign
    }
}

unsafe fn signer(state: HANDLE) -> Option<String> {
    unsafe {
        let prov = WTHelperProvDataFromStateData(state);
        if prov.is_null() {
            return None;
        }
        let s = WTHelperGetProvSignerFromChain(prov, 0, 0, 0);
        if s.is_null() || (*s).csCertChain == 0 || (*s).pasCertChain.is_null() {
            return None;
        }
        let cert = (*(*s).pasCertChain).pCert;
        if cert.is_null() {
            return None;
        }
        let mut name = [0u16; 256];
        CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, null(), name.as_mut_ptr(), name.len() as u32);
        Some(from_w(&name)).filter(|n| !n.is_empty())
    }
}

/// Most files of Windows carry no signature of their own: their hash is in a signed catalog.
fn by_catalog(path: &[u16]) -> Sign {
    unsafe {
        let file = CreateFileW(path.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_DELETE, null(), OPEN_EXISTING, 0, null_mut());
        if file == INVALID_HANDLE_VALUE {
            return Sign::Unknown;
        }
        let mut result = Sign::No;
        for algorithm in ["SHA256", "SHA1"] {
            let mut admin = 0isize;
            if CryptCATAdminAcquireContext2(&mut admin, null(), w(algorithm).as_ptr(), null(), 0) == 0 {
                continue;
            }
            result = in_catalog(admin, file, path);
            CryptCATAdminReleaseContext(admin, 0);
            if result != Sign::No {
                break;
            }
        }
        CloseHandle(file);
        result
    }
}

unsafe fn in_catalog(admin: isize, file: HANDLE, path: &[u16]) -> Sign {
    unsafe {
        let (mut hash, mut len) = ([0u8; 64], 64u32);
        if CryptCATAdminCalcHashFromFileHandle2(admin, file, &mut len, hash.as_mut_ptr(), 0) == 0 {
            return Sign::No;
        }
        let context = CryptCATAdminEnumCatalogFromHash(admin, hash.as_ptr(), len, 0, null_mut());
        if context == 0 {
            return Sign::No;
        }
        let mut info: CATALOG_INFO = std::mem::zeroed();
        info.cbStruct = size_of::<CATALOG_INFO>() as u32;
        let mut sign = Sign::No;
        if CryptCATCatalogInfoFromContext(context, &mut info, 0) != 0 {
            // the member is found by its hash, written out
            let tag = w(&hash[..len as usize].iter().map(|b| format!("{b:02X}")).collect::<String>());
            let mut c: WINTRUST_CATALOG_INFO = std::mem::zeroed();
            c.cbStruct = size_of::<WINTRUST_CATALOG_INFO>() as u32;
            c.pcwszCatalogFilePath = info.wszCatalogFile.as_ptr();
            c.pcwszMemberTag = tag.as_ptr();
            c.pcwszMemberFilePath = path.as_ptr();
            c.hMemberFile = file;
            c.pbCalculatedFileHash = hash.as_mut_ptr();
            c.cbCalculatedFileHash = len;
            c.hCatAdmin = admin;
            sign = verify(WTD_CHOICE_CATALOG, WINTRUST_DATA_0 { pCatalog: &mut c });
        }
        CryptCATAdminReleaseCatalogContext(admin, context, 0);
        sign
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microsoft_is_only_microsoft() {
        assert!(microsoft("Microsoft Corporation") && microsoft("Microsoft Windows"));
        for other in ["Microsoft Windows Hardware Compatibility Publisher", "microsoft corporation", "Microsoft Corporation Ltd", ""] {
            assert!(!microsoft(other), "{other}");
        }
    }

    #[test]
    fn hosts_do_not_vouch_for_what_they_run() {
        assert!(runs_others(r"C:\Windows\System32\RunDLL32.exe") && runs_others("cmd") && runs_others("C:/x/pwsh.EXE"));
        assert!(!runs_others(r"C:\Users\a\AppData\Local\Microsoft\OneDrive\OneDrive.exe") && !runs_others(""));
    }

    #[test]
    fn a_check_ends_with_an_answer() {
        assert_eq!(check(r"C:\no\such\file.exe"), Sign::Unknown);
        let own = std::env::current_exe().unwrap();
        assert!(!matches!(check(&own.to_string_lossy()), Sign::By(_) | Sign::Pending));
    }
}

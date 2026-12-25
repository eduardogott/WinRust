//! Data only this Windows account can read back (DPAPI): safe in a backup, on a stolen disk and from the PC's other accounts.
//! Not from programs that run as the same user: those may ask Windows to decrypt it just as we do.
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
};

pub fn seal(data: &[u8]) -> Option<Vec<u8>> {
    call(data, |i, o| unsafe { CryptProtectData(i, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, o) })
}

/// None when it was sealed by another account, or changed since.
pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    call(data, |i, o| unsafe { CryptUnprotectData(i, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, o) })
}

fn call(data: &[u8], f: impl Fn(*const CRYPT_INTEGER_BLOB, *mut CRYPT_INTEGER_BLOB) -> i32) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len().try_into().ok()?, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    if f(&input, &mut out) == 0 || out.pbData.is_null() {
        return None;
    }
    unsafe {
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
        LocalFree(out.pbData as _);
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_data_comes_back_and_does_not_show() {
        for text in ["", "hunter2 пароль", &"x".repeat(300_000)] {
            let sealed = seal(text.as_bytes()).unwrap();
            assert_eq!(open(&sealed).unwrap(), text.as_bytes());
            assert!(text.is_empty() || !sealed.windows(text.len().min(8)).any(|w| w == &text.as_bytes()[..text.len().min(8)]));
        }
        assert_eq!(open(b"not sealed"), None);
    }
}

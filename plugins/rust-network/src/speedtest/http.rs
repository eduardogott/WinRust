//! The requests of the speed test, through WinHTTP: HTTPS with the usual certificate checks, no cookies, no sign-in, no
//! redirects, and nothing in them but the User-Agent `WinRust`. The proxy is the one Windows uses.
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;
use winrust_gui::gui::w;

const AGENT: &str = "WinRust";

/// Where to measure. Only tests can make one that is not Cloudflare over HTTPS.
#[derive(Clone)]
pub struct Target {
    host: &'static str,
    port: u16,
    secure: bool,
}

impl Target {
    pub fn cloudflare() -> Target {
        Target { host: "speed.cloudflare.com", port: 443, secure: true }
    }

    #[cfg(test)]
    pub fn local(port: u16) -> Target {
        Target { host: "127.0.0.1", port, secure: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    /// The Windows error of the network.
    Net(u32),
    /// The server answered, and not with 200.
    Http(u32),
}

struct Handle(*mut c_void);

impl Handle {
    fn new(p: *mut c_void) -> Result<Handle, Fail> {
        if p.is_null() { Err(last()) } else { Ok(Handle(p)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last() -> Fail {
    Fail::Net(std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32)
}

fn did(r: i32) -> Result<(), Fail> {
    if r == 0 { Err(last()) } else { Ok(()) }
}

/// One connection, kept for the requests that follow each other on it.
pub struct Client {
    // closed in this order
    connect: Handle,
    _session: Handle,
    secure: bool,
}

impl Client {
    pub fn new(t: &Target) -> Result<Client, Fail> {
        // a test talks to this PC, whatever proxy is set
        let proxy = if t.secure { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY };
        unsafe {
            let session = Handle::new(WinHttpOpen(w(AGENT).as_ptr(), proxy, null(), null(), 0))?;
            did(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000))?;
            let connect = Handle::new(WinHttpConnect(session.0, w(t.host).as_ptr(), t.port, 0))?;
            Ok(Client { connect, _session: session, secure: t.secure })
        }
    }

    fn open(&self, method: &str, path: &str) -> Result<Handle, Fail> {
        let flags = if self.secure { WINHTTP_FLAG_SECURE } else { 0 };
        unsafe {
            let r = Handle::new(WinHttpOpenRequest(self.connect.0, w(method).as_ptr(), w(path).as_ptr(), null(), null(), null(), flags))?;
            let off = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS;
            did(WinHttpSetOption(r.0, WINHTTP_OPTION_DISABLE_FEATURE, (&off as *const u32).cast(), 4))?;
            Ok(r)
        }
    }

    fn answer(r: &Handle) -> Result<(), Fail> {
        unsafe {
            did(WinHttpReceiveResponse(r.0, null_mut()))?;
            let (mut code, mut n) = (0u32, 4u32);
            did(WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut code as *mut u32).cast(), &mut n, null_mut()))?;
            if code != 200 { Err(Fail::Http(code)) } else { Ok(()) }
        }
    }

    fn drain(r: &Handle, buf: &mut [u8], got: &mut dyn FnMut(u64) -> bool) -> Result<(), Fail> {
        loop {
            let mut n = 0;
            did(unsafe { WinHttpReadData(r.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) })?;
            if n == 0 || !got(n as u64) {
                return Ok(());
            }
        }
    }

    /// Reads the answer and throws it away; `got` hears each piece and ends the reading by returning false.
    pub fn get(&self, path: &str, buf: &mut [u8], got: &mut dyn FnMut(u64) -> bool) -> Result<(), Fail> {
        let r = self.open("GET", path)?;
        did(unsafe { WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) })?;
        Client::answer(&r)?;
        Client::drain(&r, buf, got)
    }

    /// Sends `length` zeros; `sent` as `got` above.
    pub fn post(&self, path: &str, length: u32, buf: &mut [u8], sent: &mut dyn FnMut(u64) -> bool) -> Result<(), Fail> {
        let r = self.open("POST", path)?;
        did(unsafe { WinHttpSendRequest(r.0, null(), 0, null(), 0, length, 0) })?;
        buf.fill(0);
        let mut left = length;
        while left > 0 {
            let mut n = 0;
            did(unsafe { WinHttpWriteData(r.0, buf.as_ptr().cast(), left.min(buf.len() as u32), &mut n) })?;
            if n == 0 {
                return Err(last());
            }
            left -= n.min(left);
            if !sent(n as u64) {
                return Ok(());
            }
        }
        Client::answer(&r)?;
        Client::drain(&r, buf, &mut |_| true)
    }
}

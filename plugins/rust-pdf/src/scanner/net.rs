//! Requests to a device in the local network, through WinHTTP. Only for scanners: see `Net` for what is different from the web.
use pdf_core::scan::{Answer, Net, Request};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;
use winrust_gui::gui::{from_w, w};

pub struct Device;

struct Handle(*mut c_void);

impl Handle {
    fn new(p: *mut c_void) -> Result<Handle, String> {
        if p.is_null() { Err(last()) } else { Ok(Handle(p)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last() -> String {
    std::io::Error::last_os_error().to_string()
}

fn did(r: i32) -> Result<(), String> {
    if r == 0 { Err(last()) } else { Ok(()) }
}

/// Scheme, host, port and path.
fn parts(url: &str) -> Option<(bool, String, u16, String)> {
    let (secure, rest) = match url.split_once("://")? {
        (s, r) if s.eq_ignore_ascii_case("https") => (true, r),
        (s, r) if s.eq_ignore_ascii_case("http") => (false, r),
        _ => return None,
    };
    let (host, path) = rest.split_once('/').map_or((rest, String::from("/")), |(h, p)| (h, format!("/{p}")));
    let plain = if secure { 443 } else { 80 };
    // [::1]:80 keeps its brackets, which WinHTTP wants
    let (host, port) = match host.rsplit_once(':') {
        Some((h, p)) if !p.contains(']') => (h, p.parse().ok()?),
        _ => (host, plain),
    };
    (!host.is_empty() && !host.contains(['@', ' '])).then(|| (secure, host.into(), port, path))
}

fn header(r: &Handle, what: u32) -> Option<String> {
    let mut b = vec![0u16; 2048];
    let mut n = (b.len() * 2) as u32;
    let done = unsafe { WinHttpQueryHeaders(r.0, what, null(), b.as_mut_ptr().cast(), &mut n, null_mut()) };
    (done != 0).then(|| from_w(&b))
}

impl Net for Device {
    fn send(&self, q: &Request) -> Result<Answer, String> {
        let (secure, host, port, path) = parts(q.url).ok_or("URL")?;
        let ms = |d: std::time::Duration| d.as_millis().clamp(100, 600_000) as i32;
        unsafe {
            let s = Handle::new(WinHttpOpen(w("Scanner").as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, null(), null(), 0))?;
            did(WinHttpSetTimeouts(s.0, ms(q.connect), ms(q.connect), ms(q.answer), ms(q.answer)))?;
            let c = Handle::new(WinHttpConnect(s.0, w(&host).as_ptr(), port, 0))?;
            let r = Handle::new(WinHttpOpenRequest(c.0, w(q.method).as_ptr(), w(&path).as_ptr(), null(), null(), null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }))?;
            let off = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            did(WinHttpSetOption(r.0, WINHTTP_OPTION_DISABLE_FEATURE, (&off as *const u32).cast(), 4))?;
            if secure {
                // a scanner makes its certificate itself: there is nobody who could vouch for it
                let any = SECURITY_FLAG_IGNORE_UNKNOWN_CA | SECURITY_FLAG_IGNORE_CERT_CN_INVALID | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID | SECURITY_FLAG_IGNORE_CERT_WRONG_USAGE;
                did(WinHttpSetOption(r.0, WINHTTP_OPTION_SECURITY_FLAGS, (&any as *const u32).cast(), 4))?;
            }
            let mut heads = String::new();
            if let Some(h) = q.host.filter(|h| !h.contains(['\r', '\n'])) {
                heads += &format!("Host: {h}\r\n");
            }
            if !q.body.is_empty() {
                heads += "Content-Type: text/xml; charset=UTF-8\r\n";
            }
            let wide = w(&heads);
            let heads = if heads.is_empty() { (null(), 0) } else { (wide.as_ptr(), u32::MAX) };
            let n = q.body.len() as u32;
            did(WinHttpSendRequest(r.0, heads.0, heads.1, if n == 0 { null() } else { q.body.as_ptr().cast() }, n, n, 0))?;
            did(WinHttpReceiveResponse(r.0, null_mut()))?;
            let code = header(&r, WINHTTP_QUERY_STATUS_CODE).and_then(|c| c.trim().parse().ok()).unwrap_or(0);
            let mut a = Answer { code, location: header(&r, WINHTTP_QUERY_LOCATION), server: header(&r, WINHTTP_QUERY_SERVER), body: Vec::new() };
            let mut b = vec![0u8; 1 << 16];
            loop {
                let mut n = 0;
                did(WinHttpReadData(r.0, b.as_mut_ptr().cast(), b.len() as u32, &mut n))?;
                if n == 0 {
                    return Ok(a);
                }
                if a.body.len() + n as usize > q.most {
                    return Err("answer too long".into());
                }
                a.body.extend_from_slice(&b[..n as usize]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::time::Duration;

    #[test]
    fn addresses_come_apart() {
        assert_eq!(parts("http://10.0.0.5/eSCL/x?y=1"), Some((false, "10.0.0.5".into(), 80, "/eSCL/x?y=1".into())));
        assert_eq!(parts("HTTPS://[fe80::1]:8443"), Some((true, "[fe80::1]".into(), 8443, "/".into())));
        assert_eq!(parts("https://[fe80::1]/a").map(|p| (p.1, p.2)), Some(("[fe80::1]".into(), 443)));
        assert_eq!((parts("ftp://a/"), parts("http:///"), parts("http://u@h/")), (None, None, None));
    }

    #[test]
    fn a_request_goes_there_and_back() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/eSCL/ScanJobs", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = Vec::new();
            let mut b = [0u8; 4096];
            while !String::from_utf8_lossy(&got).contains("<a/>") {
                let n = s.read(&mut b).unwrap();
                got.extend_from_slice(&b[..n]);
            }
            s.write_all(b"HTTP/1.1 201 Created\r\nLocation: http://other/1\r\nServer: Box\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc").unwrap();
            String::from_utf8_lossy(&got).into_owned()
        });
        let q = Request { method: "POST", url: &url, host: Some("scanner.local"), body: "<a/>", connect: Duration::from_secs(5), answer: Duration::from_secs(10), most: 100 };
        let a = Device.send(&q).unwrap();
        let got = t.join().unwrap();
        assert!(got.starts_with("POST /eSCL/ScanJobs ") && got.contains("Host: scanner.local") && got.contains("text/xml"), "{got}");
        assert_eq!((a.code, a.location.as_deref(), a.server.as_deref(), &a.body[..]), (201, Some("http://other/1"), Some("Box"), &b"abc"[..]));
    }
}

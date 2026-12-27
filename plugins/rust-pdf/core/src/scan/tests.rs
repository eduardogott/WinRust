use super::*;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// HTTP as plain as it gets, for the tests.
struct Plain;

impl Net for Plain {
    fn send(&self, r: &Request) -> Result<Answer, String> {
        let rest = r.url.strip_prefix("http://").ok_or("only http here")?;
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let mut s = TcpStream::connect(host).map_err(|e| e.to_string())?;
        s.write_all(format!("{} /{path} HTTP/1.0\r\nHost: {}\r\nContent-Length: {}\r\n\r\n{}", r.method, r.host.unwrap_or(host), r.body.len(), r.body).as_bytes()).map_err(|e| e.to_string())?;
        let mut all = Vec::new();
        s.read_to_end(&mut all).map_err(|e| e.to_string())?;
        let cut = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no answer")?;
        let head = String::from_utf8_lossy(&all[..cut]).into_owned();
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k).map(|v| v.trim().to_string()));
        Ok(Answer { code: head[9..12].parse().unwrap(), location: get("Location:"), server: get("Server:"), body: all[cut + 4..].to_vec() })
    }
}

const CAPS: &str = r#"<?xml version="1.0"?><scan:ScannerCapabilities xmlns:scan="s" xmlns:pwg="p"><pwg:Version>2.63</pwg:Version><pwg:MakeAndModel>HP Test</pwg:MakeAndModel>
<scan:Platen><scan:PlatenInputCaps><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3508</scan:MaxHeight><scan:ColorModes><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes>
<pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat><scan:DiscreteResolution><scan:XResolution>300</scan:XResolution></scan:DiscreteResolution><scan:DiscreteResolution><scan:XResolution>150</scan:XResolution></scan:DiscreteResolution></scan:PlatenInputCaps></scan:Platen>
<scan:Adf><scan:AdfSimplexInputCaps><scan:MaxWidth>2550</scan:MaxWidth></scan:AdfSimplexInputCaps><scan:AdfDuplexInputCaps/></scan:Adf></scan:ScannerCapabilities>"#;

/// A scanner that takes only requests that come "from itself", without an intent; sends 503 before each of its pages.
fn scanner(state: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mine = log.clone();
    std::thread::spawn(move || {
        let mut polls = 0;
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut b = Vec::new();
            let mut buf = [0; 4096];
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                b.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&b);
                let done = t.split_once("\r\n\r\n").is_some_and(|(h, r)| h.lines().find_map(|l| l.strip_prefix("Content-Length: ")).is_some_and(|l| r.len() >= l.parse().unwrap()));
                if n == 0 || done { break; }
            }
            let t = String::from_utf8_lossy(&b).into_owned();
            let first = t.lines().next().unwrap_or("").to_string();
            let (code, more, body) = if first.contains("ScannerCapabilities") { (200, "", CAPS.to_string()) }
                else if first.contains("ScannerStatus") { (200, "", format!("<a><State>Idle</State>{state}</a>")) }
                else if first.starts_with("POST") {
                    if t.contains("Host: localhost") && !t.contains("Intent") && state.is_empty() { (201, "Location: http://10.9.9.9/eSCL/ScanJobs/7\r\n", String::new()) } else { (409, "", String::new()) }
                }
                else if first.contains("/eSCL/ScanJobs/7/NextDocument") {
                    polls += 1;
                    match polls { 1 | 3 => (503, "", String::new()), 2 | 4 => (200, "", format!("page {polls}")), _ => (404, "", String::new()) }
                }
                else { (if first.starts_with("DELETE") { 200 } else { 404 }, "", String::new()) };
            mine.lock().unwrap().push(first);
            let _ = s.write_all(format!("HTTP/1.0 {code} X\r\n{more}\r\n{body}").as_bytes());
        }
    });
    (base, log)
}

const WANTED: Wanted = Wanted { feed: Feed::Glass, colour: Colour::Colour, dpi: 300, paper: Paper::Whole };

#[test]
fn a_choosy_scanner_gives_all_its_pages() {
    let (base, log) = scanner("");
    let (c, able) = Client::connect(Arc::new(Plain), &base).unwrap();
    assert_eq!((able.name.as_str(), able.both_sides, able.glass.as_ref().unwrap().dpi.clone()), ("HP Test", true, vec![150, 300]));
    let job = c.start(&WANTED, &able, &|| false, &|| {}).unwrap();
    assert_eq!(job, format!("{base}/eSCL/ScanJobs/7"), "its own address, not the one it names");
    let mut pages = Vec::new();
    while let Some(p) = c.page(&job, &|| false).unwrap() {
        pages.push(String::from_utf8(p).unwrap());
    }
    assert_eq!(pages, ["page 2", "page 4"]);
    c.end(&job);
    let posts = |log: &Mutex<Vec<String>>| log.lock().unwrap().iter().filter(|l| l.starts_with("POST")).count();
    let first = posts(&log);
    assert!(c.start(&WANTED, &able, &|| false, &|| {}).is_ok());
    assert_eq!(posts(&log), first + 1, "what was taken once is asked first");
    assert!(log.lock().unwrap().iter().any(|l| l.starts_with("DELETE")));
}

#[test]
fn troubles_have_names() {
    let feeder = Wanted { feed: Feed::BothSides, ..WANTED };
    let go = |state, w: &Wanted, stop: bool| {
        let (c, able) = Client::connect(Arc::new(Plain), &scanner(state).0).unwrap();
        c.start(w, &able, &|| stop, &|| {}).unwrap_err()
    };
    assert_eq!(go("<AdfState>ScannerAdfEmpty</AdfState>", &feeder, false), Trouble::EmptyFeeder);
    assert_eq!(go("<AdfState>ScannerAdfEmpty</AdfState>", &WANTED, false), Trouble::Refused(409));
    assert_eq!(go("<StateReason>PowerDown</StateReason>", &WANTED, true), Trouble::Stopped);
    assert!(matches!(Client::connect(Arc::new(Plain), "http://127.0.0.1:1"), Err(Trouble::Silent(_))));
}

#[test]
fn an_address_is_asked_for_a_scanner() {
    let base = scanner("").0;
    let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
    let f = discover::one(&Plain, Ipv4Addr::LOCALHOST, [1, port]).unwrap();
    assert_eq!((f.address, f.name), (base, "HP Test".to_string()));
    assert_eq!(discover::one(&Plain, Ipv4Addr::LOCALHOST, [1, 2]), None);
}

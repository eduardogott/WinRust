//! Talking to a scanner: what it can do, a scan, its pages one after the other.
use super::{Answer, Net, Request, xml};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

mod form;
use form::FORMS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feed { #[default] Glass, Feeder, BothSides }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colour { #[default] Colour, Grey }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Paper {
    /// All the scanner can see.
    #[default]
    Whole,
    /// Millimetres.
    Mm(f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wanted { pub feed: Feed, pub colour: Colour, pub dpi: u32, pub paper: Paper }

/// One place where paper can lie. Sizes in 1/300 inch; an empty list: the scanner did not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place { pub width: u32, pub height: u32, pub dpi: Vec<u32>, colours: Vec<String>, formats: Vec<String> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Able { pub name: String, version: String, intents: Vec<String>, pub glass: Option<Place>, pub feeder: Option<Place>, pub both_sides: bool }

/// Why there is no page. What is said about it is up to the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// Nobody there, or not in time.
    Silent(String),
    NoScanner,
    /// It is there, but scanning over the network is switched off or taken (503).
    Off,
    Login,
    EmptyFeeder,
    Busy,
    /// It saves power and did not wake up from here.
    Asleep,
    /// It takes none of the forms of the request, or has no JPEG.
    Refused(u16),
    Stopped,
}

impl Able {
    pub fn place(&self, f: Feed) -> Option<&Place> {
        if f == Feed::Glass { self.glass.as_ref() } else { self.feeder.as_ref() }
    }

    pub fn read(x: &str) -> Option<Able> {
        let place = |x: &str| {
            let mut dpi: Vec<u32> = xml::parts(x, "DiscreteResolution").filter_map(|r| xml::number(r, "XResolution")).collect();
            dpi.sort_unstable();
            dpi.dedup();
            let mut formats = xml::texts(x, "DocumentFormat");
            formats.extend(xml::texts(x, "DocumentFormatExt"));
            Place { width: xml::number(x, "MaxWidth").unwrap_or(0), height: xml::number(x, "MaxHeight").unwrap_or(0), dpi, colours: xml::texts(x, "ColorMode"), formats }
        };
        let adf = xml::parts(x, "Adf").next();
        let a = Able {
            name: xml::text(x, "MakeAndModel").unwrap_or_default().chars().filter(|c| !c.is_control()).take(100).collect(),
            version: xml::text(x, "Version").filter(|v| v.len() < 9 && v.chars().all(|c| c.is_ascii_digit() || c == '.')).unwrap_or_default(),
            intents: xml::texts(x, "Intent"),
            glass: xml::parts(x, "PlatenInputCaps").next().map(place),
            feeder: adf.and_then(|a| xml::parts(a, "AdfSimplexInputCaps").next()).map(place),
            both_sides: adf.is_some_and(|a| xml::parts(a, "AdfDuplexInputCaps").next().is_some() || xml::texts(a, "AdfOption").iter().any(|o| o == "Duplex")),
        };
        (a.glass.is_some() || a.feeder.is_some()).then_some(a)
    }
}

#[derive(Clone)]
pub struct Client {
    net: Arc<dyn Net + Send + Sync>,
    /// Like `https://10.0.0.5`.
    pub base: String,
    /// The form of the request that was taken last.
    form: Arc<AtomicUsize>,
    /// HP's larger devices refuse jobs unless the header says the request comes from the device itself.
    localhost: Arc<AtomicBool>,
}

const XML: usize = 4 << 20;
const PAGE: usize = 512 << 20;

impl Client {
    /// An address, a name, or either with `http://` or `https://`; without them, the safe way is tried first.
    pub fn connect(net: Arc<dyn Net + Send + Sync>, address: &str) -> Result<(Client, Able), Trouble> {
        let a = address.trim().trim_end_matches('/');
        let bases = if a.starts_with("http://") || a.starts_with("https://") { vec![a.to_string()] } else { vec![format!("https://{a}"), format!("http://{a}")] };
        let mut why = Trouble::Silent(String::new());
        for base in bases {
            let c = Client { net: net.clone(), base, form: Arc::default(), localhost: Arc::default() };
            match c.able() {
                Ok(able) => return Ok((c, able)),
                // an answer says more than silence
                Err(e) => if matches!(why, Trouble::Silent(_)) { why = e },
            }
        }
        Err(why)
    }

    fn ask(&self, method: &str, url: &str, body: &str, host: Option<&str>, answer: u64, most: usize) -> Result<Answer, Trouble> {
        self.net.send(&Request { method, url, host, body, connect: Duration::from_secs(5), answer: Duration::from_secs(answer), most }).map_err(Trouble::Silent)
    }

    fn read(&self, what: &str) -> Result<String, Trouble> {
        let a = self.ask("GET", &format!("{}/eSCL/{what}", self.base), "", None, 20, XML)?;
        if a.server.as_deref() == Some("HP_Compact_Server") {
            self.localhost.store(true, Relaxed);
        }
        match a.code {
            200 => Ok(String::from_utf8_lossy(&a.body).into_owned()),
            503 => Err(Trouble::Off),
            401 | 403 => Err(Trouble::Login),
            _ => Err(Trouble::NoScanner),
        }
    }

    pub fn able(&self) -> Result<Able, Trouble> {
        Able::read(&self.read("ScannerCapabilities")?).ok_or(Trouble::NoScanner)
    }

    /// Starts a scan and returns the address of the job. A device that saves power refuses until it is awake; each request wakes
    /// it a little, so it is asked for a minute. `stop` is asked in between.
    pub fn start(&self, w: &Wanted, able: &Able, stop: &dyn Fn() -> bool, waking: &dyn Fn()) -> Result<String, Trouble> {
        if able.place(w.feed).is_some_and(|p| !p.formats.is_empty() && !p.formats.iter().any(|f| f.eq_ignore_ascii_case("image/jpeg"))) {
            return Err(Trouble::Refused(415));
        }
        let from = Instant::now();
        loop {
            let code = match self.offer(w, able, stop)? {
                Ok(job) => return Ok(job),
                Err(code) => code,
            };
            let state = self.read("ScannerStatus").unwrap_or_default();
            let says = |tag: &str, words: &[&str]| xml::texts(&state, tag).iter().any(|t| words.iter().any(|w| t.to_ascii_lowercase().contains(w)));
            if w.feed != Feed::Glass && says("AdfState", &["empty"]) {
                return Err(Trouble::EmptyFeeder);
            }
            if !says("StateReason", &["powerdown", "sleep", "powersaver"]) {
                return Err(if says("State", &["processing"]) { Trouble::Busy } else if code == 503 { Trouble::Off } else { Trouble::Refused(code) });
            }
            if from.elapsed() > Duration::from_secs(60) {
                return Err(Trouble::Asleep);
            }
            waking();
            rest(4000, stop)?;
        }
    }

    /// The request in one form after the other, until one is taken. The inner error: the last refusal.
    fn offer(&self, w: &Wanted, able: &Able, stop: &dyn Fn() -> bool) -> Result<Result<String, u16>, Trouble> {
        let (first, from) = (self.form.load(Relaxed), Instant::now());
        let mut last = 0;
        let host = self.localhost.load(Relaxed);
        for localhost in [host, !host] {
            for form in std::iter::once(first).chain((0..FORMS).filter(|f| *f != first)) {
                let body = form::request(w, able, form);
                loop {
                    let a = self.ask("POST", &format!("{}/eSCL/ScanJobs", self.base), &body, localhost.then_some("localhost"), 60, XML)?;
                    last = a.code;
                    match a.code {
                        200 | 201 => {
                            self.form.store(form, Relaxed);
                            self.localhost.store(localhost, Relaxed);
                            return a.location.map(|l| Ok(self.job(&l))).ok_or(Trouble::Refused(a.code));
                        }
                        503 if from.elapsed() < Duration::from_secs(30) => rest(2000, stop)?,
                        503 => return Ok(Err(503)),
                        401 | 403 => return Err(Trouble::Login),
                        400 | 409 | 415 | 422 => break,
                        c => return Err(Trouble::Refused(c)),
                    }
                }
            }
        }
        Ok(Err(last))
    }

    /// Devices name themselves in strange ways here, also another device could be named: only the path is taken.
    fn job(&self, location: &str) -> String {
        let path = location.split_once("://").map_or(location, |(_, r)| r.find('/').map_or("/", |i| &r[i..]));
        if path.starts_with('/') { format!("{}{path}", self.base) } else { format!("{}/eSCL/ScanJobs/{path}", self.base) }
    }

    /// The next page, as a JPEG. None: that was the last.
    pub fn page(&self, job: &str, stop: &dyn Fn() -> bool) -> Result<Option<Vec<u8>>, Trouble> {
        let (url, from) = (format!("{}/NextDocument", job.trim_end_matches('/')), Instant::now());
        loop {
            let a = self.ask("GET", &url, "", None, 180, PAGE)?;
            match a.code {
                200 => return Ok(Some(a.body).filter(|b| !b.is_empty())),
                404 | 410 => return Ok(None),
                503 if from.elapsed() < Duration::from_secs(300) => rest(800, stop)?,
                c => return Err(Trouble::Refused(c)),
            }
        }
    }

    /// The end of a job, before its last page or after it.
    pub fn end(&self, job: &str) {
        let _ = self.ask("DELETE", job, "", None, 10, XML);
    }
}

fn rest(ms: u64, stop: &dyn Fn() -> bool) -> Result<(), Trouble> {
    for _ in 0..ms.div_ceil(100) {
        if stop() {
            return Err(Trouble::Stopped);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if stop() { Err(Trouble::Stopped) } else { Ok(()) }
}

//! A finished recording as a GIF, for chats and pages that play no video. Asked for on the recording's notice or in the
//! settings; a worker reads the MP4 back through Media Foundation and writes the GIF next to it, a small window shows how
//! far it is and stops it. Nothing touches the bar's thread: it gets SNIP 14 at the end (`gif_notice`).
use super::*;
use std::io::Write;
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};

mod film;
mod palette;
mod progress;
mod shrink;
mod source;
use source::{say, Source};

/// The GIF, or why there is none (taken by `gif_notice`). Nothing is left here when the user stopped it.
pub(crate) static DONE: Mutex<Option<Result<String, String>>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static PART: AtomicI64 = AtomicI64::new(0); // percent, below 0 when the film does not say how long it is

/// Only what Windows' Media Foundation wrote or can read; the notice and the file dialog offer nothing else.
pub(crate) fn can(file: &Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
}

/// One at a time: nothing happens while another is made (its window is on screen).
pub(crate) fn start(file: PathBuf) {
    shared::spawn_one(&BUSY, move || {
        CANCEL.store(false, Relaxed);
        PART.store(0, Relaxed);
        let result = unsafe { session(file) };
        if let Some(result) = result.transpose() {
            if let Ok(mut d) = DONE.lock() {
                *d = Some(result);
            }
            unsafe { PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 14, 0) };
        }
    });
}

/// The bar is closing: half a GIF is of no use, so it is stopped and its file removed.
pub(super) fn finish() {
    CANCEL.store(true, Relaxed);
    for _ in 0..40 {
        if !BUSY.load(Relaxed) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Ok(None): stopped by the user.
unsafe fn session(film: PathBuf) -> Result<Option<String>, String> {
    SetThreadDpiAwarenessContext(-4isize as _);
    let window = progress::open();
    let to = window as isize;
    let worker = thread::Builder::new().spawn(move || {
        let result = make(&film);
        if to != 0 { PostMessageW(to as HWND, progress::OVER, 0, 0); }
        result
    }).map_err(|e| e.to_string())?;
    if !window.is_null() {
        let mut m: MSG = zeroed();
        while winrust_common::msg::next(&mut m) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    let made = worker.join().unwrap_or_else(|_| Err("panic".into()))?;
    Ok(made.map(|p| p.to_string_lossy().into_owned()))
}

/// The GIF's file: the recording's name, in its folder, never over another one.
fn create(film: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    let stem = film.file_stem().unwrap_or_default().to_string_lossy();
    let mut n = 1;
    loop {
        let path = film.with_file_name(if n == 1 { format!("{stem}.gif") } else { format!("{stem} ({n}).gif") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => n += 1,
            opened => return opened.map(|f| (path, f)),
        }
    }
}

/// Reads `film` and writes the GIF. What was written of a GIF that was stopped or failed is removed.
unsafe fn make(film: &Path) -> Result<Option<PathBuf>, String> {
    let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    let mf = mp4::Mf::load().ok_or("Media Foundation")?;
    let source = Source::open(&mf, film).map_err(say)?;
    let (path, file) = create(film).map_err(|e| e.to_string())?;
    let result = write(&source, std::io::BufWriter::new(file));
    if !matches!(result, Ok(true)) {
        let _ = std::fs::remove_file(&path);
    }
    result.map(|whole| whole.then_some(path))
}

/// False: stopped by the user.
unsafe fn write(source: &Source, file: impl Write) -> Result<bool, String> {
    let to = shrink::size(source.size.0, source.size.1);
    let mut shrink = shrink::Shrink::new(source.size, to);
    let mut out = film::Film::new(file, to.0, to.1).map_err(|e| e.to_string())?;
    let (mut slot, mut end) = (-1, 0);
    while let Some((time, sample)) = source.next().map_err(say)? {
        if CANCEL.load(Relaxed) {
            return Ok(false);
        }
        PART.store(source.percent(time), Relaxed);
        let at = (time / 100_000).max(0); // hundredths of a second
        end = end.max(at);
        if at / film::STEP > slot {
            slot = at / film::STEP;
            source.pixels(&sample, |px, stride| out.push(shrink.run(px, stride), slot * film::STEP).map_err(|e| e.to_string()))?;
        }
    }
    if slot < 0 {
        return Err(say(windows::Win32::Media::MediaFoundation::MF_E_INVALID_STREAM_DATA.into())); // not one picture in it
    }
    let mut file = out.finish(end + 100 / plan::FPS).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gif_never_takes_the_place_of_another_file() {
        let dir = std::env::temp_dir().join(format!("winrust-gif-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let film = dir.join("Recording 1.5.mp4");
        std::fs::write(dir.join("Recording 1.5.gif"), b"mine").unwrap();
        let (path, file) = create(&film).unwrap();
        drop(file);
        assert_eq!(path, dir.join("Recording 1.5 (2).gif"));
        assert_eq!(std::fs::read(dir.join("Recording 1.5.gif")).unwrap(), b"mine");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(can(&film) && can(Path::new("a.MP4")) && !can(Path::new("a.gif")) && !can(Path::new("mp4")));
    }
    /// A film with quarters of different colours and a moving bar, made and read by Windows itself. A build server may lack
    /// its encoders: `cargo test -p topbar --bin topbar recording_ -- --ignored --test-threads 1`
    #[test]
    #[ignore]
    fn recording_becomes_a_gif() {
        const QUARTERS: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]]; // RGB
        unsafe {
            let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            let mf = mp4::Mf::load().unwrap();
            for (w, h) in [(642usize, 360usize), (1920, 1080)] {
                let film = std::env::temp_dir().join(format!("winrust-gif-{}-{h}.mp4", std::process::id()));
                let out = mp4::Mp4::create(&mf, &film, w as i32, h as i32, false, None).unwrap();
                for n in 0..60 {
                    let bar = n as usize * 10;
                    let px: Vec<u8> = (0..w * h).flat_map(|i| {
                        let (x, y) = (i % w, i / w);
                        let [r, g, b] = if (bar..bar + 6).contains(&x) { [0; 3] } else { QUARTERS[y * 2 / h * 2 + x * 2 / w] };
                        [b, g, r, 255]
                    }).collect();
                    out.frame(&px, n).unwrap();
                }
                out.finish().unwrap();
                let made = make(&film);
                let _ = std::fs::remove_file(&film);
                let made = made.unwrap().unwrap();
                let bytes = std::fs::read(&made).unwrap();
                let _ = std::fs::remove_file(&made);
                let mut o = ::gif::DecodeOptions::new();
                o.set_color_output(::gif::ColorOutput::RGBA);
                let mut d = o.read_info(&bytes[..]).unwrap();
                let (tw, th) = shrink::size(w, h);
                assert_eq!((d.width() as usize, d.height() as usize), (tw, th));
                let first = d.read_next_frame().unwrap().unwrap().clone();
                for (q, want) in QUARTERS.iter().enumerate() {
                    let at = ((q / 2 * 2 + 1) * th / 4 * tw + (q % 2 * 2 + 1) * tw / 4) * 4;
                    let got = &first.buffer[at..at + 3];
                    assert!((0..3).all(|c| got[c].abs_diff(want[c]) < 24), "{w}x{h} quarter {q}: {got:?} for {want:?}");
                }
                let (mut frames, mut time) = (1, first.delay as u32);
                while let Some(f) = d.read_next_frame().unwrap() {
                    (frames, time) = (frames + 1, time + f.delay as u32);
                }
                assert!((23..=26).contains(&frames) && (190..=210).contains(&time), "{frames} pictures, {time} hundredths");
            }
        }
    }
}

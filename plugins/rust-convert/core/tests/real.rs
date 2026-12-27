//! Runs a real FFmpeg on small files made here. Without one on the PATH nothing is checked, and the test says so.
use convert_core::args::{Job, many, plan};
use convert_core::caps::Caps;
use convert_core::opts::Opts;
use convert_core::presets::{PRESETS, options};
use convert_core::probe::{self, Info, Media};
use convert_core::progress::Progress;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

struct Set {
    dir: PathBuf,
    caps: Caps,
}

fn ffmpeg(args: &[String]) -> Result<String, String> {
    let o = Command::new("ffmpeg").args(args).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&o.stderr).into_owned()) }
}

fn make(args: &str, out: &Path) {
    let mut v: Vec<String> = format!("-v error -y {args}").split(' ').map(String::from).collect();
    v.push(out.to_string_lossy().into_owned());
    ffmpeg(&v).unwrap();
}

fn set() -> Option<&'static Set> {
    static SET: OnceLock<Option<Set>> = OnceLock::new();
    SET.get_or_init(|| {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("no ffmpeg on the PATH: nothing is checked");
            return None;
        }
        let dir = std::env::temp_dir().join(format!("convert-real-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let srt = dir.join("it's, [a]; 100% b.srt");
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:04,000\nHELLO\n").unwrap();
        make("-f lavfi -i testsrc2=s=321x181:r=25:d=4 -f lavfi -i sine=d=4 -f lavfi -i sine=f=200:d=4 -map 0 -map 1 -map 2 -c:v libx264 -pix_fmt yuv444p -preset ultrafast", &dir.join("a 100%.mkv"));
        make("-f lavfi -i testsrc=s=180x320:r=30:d=2 -pix_fmt yuv420p -preset ultrafast", &dir.join("mute.mp4"));
        make("-f lavfi -i sine=r=44100:d=4 -ac 2", &dir.join("s.flac"));
        make("-f lavfi -i color=red@0.0:s=101x51,format=rgba -frames:v 1", &dir.join("p.png"));
        let mut v: Vec<String> = vec!["-v".into(), "error".into(), "-i".into(), dir.join("a 100%.mkv").to_string_lossy().into_owned(), "-i".into(), srt.to_string_lossy().into_owned()];
        v.extend("-map 0:v -map 0:a:0 -map 1 -c copy -c:s srt".split(' ').map(String::from));
        v.push(dir.join("subs.mkv").to_string_lossy().into_owned());
        ffmpeg(&v).unwrap();
        Some(Set { dir, caps: Caps::parse(&ffmpeg(&["-hide_banner".into(), "-encoders".into()]).unwrap()) })
    })
    .as_ref()
}

fn info(p: &Path) -> Info {
    let o = Command::new("ffprobe").args(probe::ARGS).arg(p).output().unwrap();
    probe::parse(&String::from_utf8_lossy(&o.stdout))
}

/// Converts and returns the results: one file, or those in the folder.
fn go(input: &str, name: &str, pairs: &[(&str, &str)]) -> Option<Vec<PathBuf>> {
    let s = set()?;
    let o = Opts::default().with(pairs);
    Some(go_with(s, input, name, &o))
}

fn go_with(s: &Set, input: &str, name: &str, o: &Opts) -> Vec<PathBuf> {
    let (input, notes) = (s.dir.join(input), s.dir.join(format!("{name}-notes")));
    let i = info(&input);
    let folder = many(o, i.media().unwrap());
    let out = s.dir.join(if folder { format!("{name} 50%") } else { format!("{name} 50%.{}", o.get("out")) });
    if folder {
        std::fs::create_dir_all(&out).unwrap();
    }
    let p = plan(&Job { input: &input, info: &i, opts: o, caps: &s.caps, out: &out, stem: "x 5%", notes: &notes, charset: "" }).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    for a in &p.passes {
        let text = ffmpeg(a).unwrap_or_else(|e| panic!("{name}: {e}\n{}", convert_core::names::command_line("ffmpeg", a)));
        let mut pr = Progress::default();
        text.lines().for_each(|l| {
            pr.line(l);
        });
        assert!(pr.end, "{name}: {text}");
    }
    if folder {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&out).unwrap().map(|f| f.unwrap().path()).collect();
        v.sort();
        v
    } else {
        vec![out]
    }
}

#[test]
fn every_preset() {
    let Some(s) = set() else { return };
    for p in &PRESETS {
        let o = options(p.id).unwrap();
        let input = if p.id.starts_with("photo") || p.id == "picture" { "p.png" } else { "a 100%.mkv" };
        // the source is not a film an MP4 can hold unchanged
        let out = go_with(s, input, p.id, &o);
        assert!(!out.is_empty() && out.iter().all(|f| info(f).media().is_some()), "{}", p.id);
    }
}

#[test]
fn every_kind_of_video() {
    let Some(s) = set() else { return };
    for out in ["mp4", "mkv", "mov", "webm", "avi", "ts"] {
        for v in convert_core::args::video_codecs(out) {
            let o = Opts::default().with(&[("out", out), ("vcodec", v), ("speed", "1"), ("end", "1")]);
            let i = info(&go_with(s, "a 100%.mkv", &format!("v-{out}-{v}"), &o)[0]);
            assert_eq!(i.media(), Some(Media::Video), "{out} {v}");
            assert!((i.length - 1.0).abs() < 0.3 && i.audio.len() == 1, "{out} {v}: {}", i.length);
        }
    }
}

#[test]
fn every_kind_of_sound() {
    let Some(s) = set() else { return };
    for out in ["mp4", "mkv", "mov", "webm", "avi", "ts", "mp3", "m4a", "opus", "ogg", "flac", "wav", "ac3"] {
        for a in convert_core::args::sound_codecs(out) {
            let o = Opts::default().with(&[("out", out), ("acodec", a), ("speed", "1"), ("arate", "96000"), ("achan", "6"), ("end", "1")]);
            assert!(!info(&go_with(s, "a 100%.mkv", &format!("a-{out}-{a}"), &o)[0]).audio.is_empty(), "{out} {a}");
        }
    }
}

#[test]
fn pictures() {
    for out in ["jpg", "png", "webp", "avif", "bmp", "tiff"] {
        let Some(v) = go("p.png", &format!("p-{out}"), &[("out", out), ("turn", "90")]) else { return };
        let i = info(&v[0]);
        let p = i.video.unwrap();
        assert!(p.w.abs_diff(51) < 2 && p.h.abs_diff(101) < 2, "{out} {}x{}", p.w, p.h);
    }
    let one = go("a 100%.mkv", "frame", &[("out", "png"), ("start", "2")]).unwrap();
    assert_eq!(info(&one[0]).media(), Some(Media::Image));
    let v = go("a 100%.mkv", "series", &[("out", "jpg"), ("every", "1")]).unwrap();
    assert_eq!(v.len(), 4);
    assert_eq!(v[0].file_name().unwrap(), "x 5% 001.jpg");
    assert_eq!(go("a 100%.mkv", "anim", &[("out", "webp"), ("height", "240")]).unwrap().len(), 1);
    // what was see-through is white
    let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&go("p.png", "white", &[("out", "jpg")]).unwrap()[0]).args(["-f", "rawvideo", "-pix_fmt", "gray", "-"]).output().unwrap();
    assert!(raw.stdout.iter().all(|b| *b > 250), "{:?}", &raw.stdout[..8]);
}

#[test]
fn many_filters_at_once() {
    let Some(s) = set() else { return };
    let logo = s.dir.join("p.png");
    let o = [
        ("crop", "300:160:10:10"), ("turn", "90"), ("fliph", "1"), ("deint", "1"), ("gray", "1"), ("denoise", "light"), ("sharpen", "strong"), ("bright", "10"), ("contrast", "-5"),
        ("satur", "20"), ("rate", "2"), ("volume", "50"), ("norm", "1"), ("fadein", "0.5"), ("fadeout", "0.5"), ("height", "custom"), ("w", "200"), ("h", "200"), ("fit", "pad"),
        ("logo", logo.to_str().unwrap()), ("title", "A = \"b\""), ("meta", "remove"), ("fps", "12,5"), ("threads", "2"), ("outargs", "-metadata \"comment=x y\""), ("start", "1"), ("subs", "burn"),
    ];
    let i = info(&go("subs.mkv", "all", &o).unwrap()[0]);
    let v = i.video.unwrap();
    assert_eq!((v.w, v.h, v.fps), (200, 200, 12.5));
    assert!((i.length - 1.5).abs() < 0.2, "{}", i.length);
}

#[test]
fn subtitles() {
    let Some(s) = set() else { return };
    let srt = s.dir.join("it's, [a]; 100% b.srt");
    let with = |name: &str, out: &str, subs: &str, start: &str| go("mute.mp4", name, &[("out", out), ("subs", subs), ("subfile", srt.to_str().unwrap()), ("start", start), ("speed", "1")]).unwrap().remove(0);
    for out in ["mp4", "mkv", "mov", "webm"] {
        assert_eq!(info(&with(&format!("soft-{out}"), out, "keep", "")).subs.len(), 1, "{out}");
    }
    assert_eq!(info(&go("subs.mkv", "kept", &[("speed", "1")]).unwrap()[0]).subs[0].codec, "mov_text");
    // burnt in: the picture is different from one without, also after a cut
    let frame = |f: &Path| Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(f).args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"]).output().unwrap().stdout;
    let (a, b) = (frame(&with("burnt", "mkv", "burn", "1")), frame(&with("plain", "mkv", "none", "1")));
    let different = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 60).count();
    assert!(a.len() == b.len() && different > 100, "{different}");
}

#[test]
fn meets_the_size_and_cuts_parts() {
    let Some(s) = set() else { return };
    let f = go("a 100%.mkv", "size", &[("vmode", "size"), ("size", "0.1")]).unwrap();
    let n = std::fs::metadata(&f[0]).unwrap().len();
    assert!((30_000..=104_000).contains(&n), "{n}");
    let parts = go("a 100%.mkv", "parts", &[("split", "2"), ("speed", "1")]).unwrap();
    assert_eq!(parts.len(), 2);
    assert!((info(&parts[1]).length - 2.0).abs() < 0.2);
    // and files one after another, one of them silent and upright
    let (a, b) = (s.dir.join("a 100%.mkv"), s.dir.join("mute.mp4"));
    let (ia, ib) = (info(&a), info(&b));
    for out in ["mp4", "mp3"] {
        let to = s.dir.join(format!("joined.{out}"));
        let p = convert_core::args::join(&[(&a, &ia), (&b, &ib)], &Opts::default().with(&[("out", out), ("speed", "1")]), &s.caps, &to).unwrap();
        ffmpeg(&p.passes[0]).unwrap();
        assert!((info(&to).length - 6.0).abs() < 0.3, "{out}");
    }
}

#[test]
fn a_playlist_reaches_nothing_outside() {
    let Some(s) = set() else { return };
    let trap = s.dir.join("trap.m3u8");
    std::fs::write(&trap, "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\nhttp://127.0.0.1:9/x.ts\n#EXT-X-ENDLIST\n").unwrap();
    let mut a: Vec<String> = ["-v", "error"].iter().chain(&convert_core::args::LOCAL).map(|s| s.to_string()).collect();
    a.extend(["-i".into(), trap.to_string_lossy().into_owned(), "-f".into(), "null".into(), "-".into()]);
    let e = ffmpeg(&a).unwrap_err();
    assert!(e.contains("not on whitelist"), "{e}");
}

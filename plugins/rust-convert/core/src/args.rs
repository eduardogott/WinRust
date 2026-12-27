//! From the options of a file to FFmpeg's command lines.
use crate::caps::Caps;
use crate::filters::{self, Burn, Picture};
use crate::opts::{Opts, Problem};
use crate::probe::{Info, Media, Sound};
use crate::time::number;
use crate::{audio, image, video};
use std::path::Path;

pub use crate::audio::choices as sound_codecs;
pub use crate::join::plan as join;
pub use crate::video::{choices as video_codecs, quality};

/// Nothing a file says makes FFmpeg fetch something: a "film" can be a playlist with addresses in it.
pub const LOCAL: [&str; 2] = ["-protocol_whitelist", "file,crypto,data,subfile,concat"];

pub struct Job<'a> {
    pub input: &'a Path,
    pub info: &'a Info,
    pub opts: &'a Opts,
    pub caps: &'a Caps,
    /// The file to write, or the folder when `many` says so.
    pub out: &'a Path,
    /// The first part of the names in that folder.
    pub stem: &'a str,
    /// Where the first of two passes keeps its notes.
    pub notes: &'a Path,
    /// The code page of the subtitle file; empty for UTF-8.
    pub charset: &'a str,
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub passes: Vec<Vec<String>>,
    /// Seconds of the result, for the progress.
    pub length: f64,
    /// The size of the picture, when the wanted file size made it smaller.
    pub smaller: Option<(u32, u32)>,
}

pub fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

pub fn start_of(o: &Opts) -> Vec<String> {
    let mut a = strings(&["-hide_banner", "-nostdin", "-n", "-loglevel", "warning", "-nostats", "-progress", "pipe:1"]);
    if o.on("hwdec") {
        a.extend(strings(&["-hwaccel", "auto"]));
    }
    a
}

/// The result is a folder of files: a film cut in parts, or a picture every few seconds.
pub fn many(o: &Opts, media: Media) -> bool {
    let out = o.get("out");
    let film = media == Media::Video;
    if image::STILL.contains(&out) { film && !o.get("every").is_empty() } else { out != "gif" && media != Media::Image && !o.get("split").is_empty() }
}

/// What the wanted size leaves for picture and sound, in kbit/s.
fn budget(o: &Opts, length: f64, sounds: &[&Sound]) -> Result<(f64, Option<f64>), Problem> {
    let megabytes = o.within("size", 0.01, 1e6)?.ok_or(Problem::Field("size"))?;
    if length <= 0.0 {
        return Err(Problem::Length);
    }
    let total = megabytes * 8000.0 * 0.96 / length; // the rest is for the container
    let wanted: f64 = sounds.iter().map(|s| audio::kbit(o, s)).sum();
    // sound never takes more than a sixth, but stays understandable
    let sound = if sounds.is_empty() { None } else { Some((wanted.min(total / 6.0) / sounds.len() as f64).clamp(24.0, 512.0)) };
    let picture = total - sound.unwrap_or(0.0) * sounds.len() as f64;
    if picture < 30.0 { Err(Problem::Small) } else { Ok((picture, sound)) }
}

/// The largest usual size at which this many kbit/s still look decent.
fn affordable(kbit: f64, w: u32, h: u32, fps: f64) -> Option<u32> {
    let (w, h) = (f64::from(w), f64::from(h));
    let short = w.min(h);
    let good = |s: f64| kbit * 1000.0 / (w * h * (s / short).powi(2) * if fps > 0.0 { fps } else { 30.0 }) >= 0.035;
    if good(short) { None } else { [1080.0, 720.0, 540.0, 480.0, 360.0, 240.0].into_iter().filter(|s| *s < short).find(|s| good(*s) || *s == 240.0).map(|s| s as u32) }
}

pub fn plan(j: &Job) -> Result<Plan, Problem> {
    let (o, i) = (j.opts, j.info);
    let media = i.media().ok_or(Problem::NoVideo)?;
    let out = o.get("out");
    let still = image::STILL.contains(&out);
    let only = audio::ONLY.contains(&out) || (media == Media::Audio && o.get("vcodec") == "none");
    let many = many(o, media);
    let every = if many && still { Some(o.within("every", 0.001, 86400.0)?.ok_or(Problem::Field("every"))?) } else { None };
    // a moving WebP out of a film, unless single pictures are asked for
    let moving = out == "gif" || (out == "webp" && media == Media::Video && every.is_none());
    let one = still && !moving && every.is_none();

    let start = filters::at(o, "start")?.unwrap_or(0.0);
    let end = filters::at(o, "end")?.or((i.length > 0.0).then_some(i.length));
    let cut = end.map(|e| if i.length > 0.0 { e.min(i.length) - start } else { e - start });
    if cut.is_some_and(|c| c <= 0.0) && media != Media::Image && !one {
        return Err(Problem::Range);
    }
    let whole = start == 0.0 && filters::at(o, "end")?.is_none() && !many;
    let length = cut.unwrap_or(0.0) / filters::rate(o);

    let mut head = start_of(o);
    if start > 0.0 {
        head.extend(strings(&["-ss", &number(start)]));
    }
    if let (Some(c), false, false) = (cut, whole, one) {
        head.extend(strings(&["-t", &number(c)]));
    }
    head.extend(crate::names::split_args(o.get("inargs")));
    head.extend(strings(&LOCAL));
    head.extend(["-i".into(), j.input.to_string_lossy().into_owned()]);
    let mut inputs = 1;
    let mut maps: Vec<String> = vec![];
    let mut codecs: Vec<String> = vec![];
    let mut graph = String::new();
    let (mut twice, mut smaller) = (false, None);

    // which sounds go in
    let sounds: Vec<(usize, &Sound)> = match (o.get("acodec"), o.get("atrack")) {
        _ if still || out == "gif" => vec![],
        ("none", _) => vec![],
        (_, "all") if !only => i.audio.iter().enumerate().collect(),
        (_, t) => t.parse::<usize>().map_or(i.audio.first().map(|s| (0, s)), |t| i.audio.get(t - 1).map(|s| (t - 1, s))).into_iter().collect(),
    };
    if only && sounds.is_empty() {
        return Err(Problem::NoSound);
    }

    let picture = !only && o.get("vcodec") != "none";
    let mut sound_kbit = None;
    if picture {
        let src = i.video.as_ref().ok_or(Problem::NoVideo)?;
        let film = !still && out != "gif";
        let kbit = if film && o.get("vmode") == "size" && o.get("vcodec") != "copy" {
            let list: Vec<&Sound> = sounds.iter().map(|s| s.1).collect();
            let (picture, sound) = budget(o, length, &list)?;
            sound_kbit = sound;
            Some(picture)
        } else {
            None
        };
        let track = o.get("subtrack").parse::<usize>().unwrap_or(1) - 1;
        let burn = match (o.get("subs"), o.get("subfile"), i.subs.get(track)) {
            ("burn", "", None) => return Err(Problem::NoSubs),
            ("burn", "", Some(s)) if s.drawn() => Burn::Drawn(track),
            ("burn", "", Some(_)) => Burn::Text(j.input, track, ""),
            ("burn", f, _) => Burn::Text(Path::new(f), 0, j.charset),
            _ => Burn::None,
        };
        let logo = if o.get("logo").is_empty() { None } else {
            head.extend(strings(&LOCAL));
            head.extend(strings(&["-i", o.get("logo")]));
            inputs += 1;
            Some(inputs - 1)
        };
        let at_most = kbit.filter(|_| o.get("height") == "same").and_then(|k| affordable(k, src.w, src.h, o.number("fps").ok().flatten().unwrap_or(src.fps)));
        let flat = if film { video::shallow(o, src.deep) } else { true };
        let g = filters::graph(&Picture { src, opts: o, burn, logo, start, length, at_most, tonemap: src.hdr && (o.on("hdr") || flat) && o.get("vcodec") != "copy" })?;
        smaller = at_most.map(|_| (g.w, g.h));
        if film && o.get("vcodec") == "copy" {
            if g.changes {
                return Err(Problem::Copy);
            }
            if !video::holds(out, &src.codec) {
                return Err(Problem::Codec);
            }
            maps.extend(["-map".into(), format!("0:v:{}", src.nth)]);
            codecs.extend(strings(&["-c:v", "copy"]));
            if src.codec == "hevc" && matches!(out, "mp4" | "mov") {
                codecs.extend(strings(&["-tag:v", "hvc1"]));
            }
        } else {
            graph = g.text;
            if film {
                let v = video::args(o, j.caps, src.deep, kbit)?;
                twice = v.twice;
                codecs.extend(v.args);
                if g.w % 2 + g.h % 2 > 0 {
                    // cut off one row rather than stretch everything
                    graph += &format!(",crop={}:{}:0:0", (g.w & !1).max(2), (g.h & !1).max(2));
                }
                if many {
                    codecs.extend(strings(&["-force_key_frames", &format!("expr:gte(t,n_forced*{})", number(o.within("split", 1.0, 1e6)?.unwrap_or(1.0)))]));
                }
            } else {
                if out == "gif" && o.get("fps").is_empty() && src.fps > 15.0 {
                    graph += ",fps=15";
                }
                if let Some(e) = every {
                    graph += &format!(r",select=isnan(prev_selected_t)+gte(t-prev_selected_t\,{})", number(e));
                    codecs.extend(strings(&["-fps_mode", "passthrough"]));
                }
                if src.alpha && out == "jpg" {
                    // what was see-through becomes white, not black
                    graph += &format!(",format=rgba[top];color=white:s={}x{}[page];[page][top]overlay=shortest=1:format=auto", g.w, g.h);
                }
                if out == "avif" && g.w % 2 + g.h % 2 > 0 {
                    graph += &format!(",crop={}:{}:0:0", (g.w & !1).max(2), (g.h & !1).max(2));
                }
                if out == "gif" {
                    graph += &format!(",{}", image::gif(o));
                }
                codecs.extend(image::args(o, j.caps, moving)?);
                if one {
                    codecs.extend(strings(&["-frames:v", "1", "-update", "1"]));
                }
            }
            graph += "[v]";
            maps.extend(strings(&["-map", "[v]"]));
        }
        if film {
            inputs = soft_subs(j, &mut head, &mut maps, &mut codecs, inputs);
        }
    } else if i.cover.is_some() && matches!(out, "mp3" | "m4a" | "flac") && o.get("meta") == "keep" && !many {
        maps.extend(["-map".into(), format!("0:{}", i.cover.unwrap_or(0))]);
        codecs.extend(strings(&["-c:v", "copy", "-disposition:v:0", "attached_pic"]));
    }
    let _ = inputs;
    for (nth, (at, sound)) in sounds.iter().enumerate() {
        maps.extend(["-map".into(), format!("0:a:{at}")]);
        codecs.extend(audio::args(o, j.caps, &audio::Track { sound, nth, length, whole, kbit: sound_kbit, only })?);
    }
    if maps.is_empty() {
        return Err(Problem::NoVideo);
    }

    let mut common = head;
    if !graph.is_empty() {
        common.extend(["-filter_complex".into(), graph]);
    }
    let mut last = common.clone();
    last.extend(maps.iter().cloned());
    last.extend(codecs.iter().cloned());
    last.extend(tail(o, whole)?);
    if many && !still {
        let every = o.within("split", 1.0, 1e6)?.ok_or(Problem::Field("split"))?;
        last.extend(strings(&["-f", "segment", "-segment_time", &number(every), "-reset_timestamps", "1"]));
    }
    let mut passes = vec![];
    if twice {
        let notes = j.notes.to_string_lossy().into_owned();
        let mut first = common;
        first.extend(strings(&["-map", "[v]"]));
        first.extend(codecs.iter().take_while(|c| !c.starts_with("-c:a") && !c.starts_with("-c:s")).cloned());
        first.extend(strings(&["-pass", "1", "-passlogfile", &notes, "-an", "-sn", "-f", "null", "-"]));
        passes.push(first);
        last.extend(strings(&["-pass", "2", "-passlogfile", &notes]));
    }
    let literal = |s: &str| s.replace('%', "%%");
    last.push(if many { literal(&j.out.join(j.stem).to_string_lossy()) + &format!(" %03d.{out}") } else { j.out.to_string_lossy().into_owned() });
    passes.push(last);
    Ok(Plan { passes, length, smaller })
}

/// Subtitles that can be switched on and off in the player.
fn soft_subs(j: &Job, head: &mut Vec<String>, maps: &mut Vec<String>, codecs: &mut Vec<String>, mut inputs: usize) -> usize {
    let (o, out) = (j.opts, j.opts.get("out"));
    let codec = match out {
        "mp4" | "mov" => "mov_text",
        "webm" => "webvtt",
        "mkv" => "copy",
        _ => return inputs,
    };
    // at another speed they would no longer fit
    if o.get("subs") != "keep" || filters::rate(o) != 1.0 {
        return inputs;
    }
    let mut nth = 0;
    let mut add = |map: String, codec: &str| {
        maps.extend(["-map".into(), map]);
        codecs.extend([format!("-c:s:{nth}"), codec.into()]);
        nth += 1;
    };
    for (k, s) in j.info.subs.iter().enumerate().filter(|(_, s)| !s.drawn() || out == "mkv") {
        add(format!("0:s:{k}"), if out == "mkv" && s.codec == "mov_text" { "srt" } else { codec });
    }
    if !o.get("subfile").is_empty() {
        if !j.charset.is_empty() {
            head.extend(strings(&["-sub_charenc", j.charset]));
        }
        head.extend(strings(&LOCAL));
        head.extend(strings(&["-i", o.get("subfile")]));
        add(format!("{inputs}:s:0"), if out == "mkv" { "srt" } else { codec });
        inputs += 1;
    }
    inputs
}

pub fn tail(o: &Opts, whole: bool) -> Result<Vec<String>, Problem> {
    let mut a = vec![];
    if o.get("meta") == "remove" {
        a.extend(strings(&["-map_metadata", "-1", "-fflags", "+bitexact"]));
    }
    if o.get("chapters") == "remove" || o.get("meta") == "remove" || filters::rate(o) != 1.0 {
        a.extend(strings(&["-map_chapters", "-1"]));
    }
    if !o.get("title").is_empty() {
        a.extend(["-metadata".into(), format!("title={}", o.get("title"))]);
    }
    if o.on("web") && matches!(o.get("out"), "mp4" | "mov" | "m4a") {
        a.extend(strings(&["-movflags", "+faststart"]));
    }
    if !whole {
        a.extend(strings(&["-avoid_negative_ts", "make_zero"]));
    }
    if let Some(t) = o.within("threads", 1.0, 256.0)? {
        a.extend(strings(&["-threads", &number(t.round())]));
    }
    a.extend(crate::names::split_args(o.get("outargs")));
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::{Pictures, Sub};

    fn film() -> Info {
        Info {
            length: 100.0, format: "mov,mp4".into(), video: Some(Pictures { codec: "h264".into(), w: 1920, h: 1080, fps: 30.0, ..Pictures::default() }),
            audio: vec![Sound { codec: "aac".into(), rate: 48000, channels: 2, ..Sound::default() }], subs: vec![Sub { codec: "hdmv_pgs_subtitle".into(), ..Sub::default() }], ..Info::default()
        }
    }

    fn run(i: &Info, pairs: &[(&str, &str)]) -> Result<Plan, Problem> {
        let (o, p) = (Opts::default().with(pairs), Path::new("in.mp4"));
        plan(&Job { input: p, info: i, opts: &o, caps: &Caps::default(), out: Path::new("out"), stem: "s", notes: Path::new("n"), charset: "" })
    }

    #[test]
    fn a_small_size_means_a_smaller_picture() {
        let p = run(&film(), &[("vmode", "size"), ("size", "10")]).unwrap();
        assert_eq!((p.passes.len(), p.smaller), (2, Some((960, 540))));
        assert_eq!(run(&film(), &[("vmode", "size"), ("size", "500")]).unwrap().smaller, None);
        assert_eq!(run(&film(), &[("vmode", "size"), ("size", "0.3")]), Err(Problem::Small));
        assert_eq!(run(&film(), &[("vmode", "size")]), Err(Problem::Field("size")));
    }

    #[test]
    fn says_what_is_wrong() {
        let f = film();
        for (o, e) in [
            (&[("start", "50"), ("end", "20")][..], Problem::Range), (&[("start", "x")], Problem::Field("start")), (&[("vcodec", "copy"), ("gray", "1")], Problem::Copy),
            (&[("vcodec", "copy"), ("out", "webm")], Problem::Codec), (&[("subs", "burn"), ("subtrack", "2")], Problem::NoSubs), (&[("vcodec", "none"), ("acodec", "none")], Problem::NoVideo),
            (&[("out", "mp3"), ("atrack", "3")], Problem::NoSound), (&[("split", "0")], Problem::Field("split")),
        ] {
            assert_eq!(run(&f, o), Err(e), "{o:?}");
        }
        assert_eq!(run(&Info { video: None, ..film() }, &[]), Err(Problem::NoVideo));
        assert!(run(&f, &[("subs", "burn")]).unwrap().passes[0].iter().any(|a| a.starts_with("[0:v:0][0:s:0]overlay")));
    }
}

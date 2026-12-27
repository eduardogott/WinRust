//! Several files one after another in one: all are brought to the size, speed and sound of the first.
use crate::args::{LOCAL, Plan, start_of, strings};
use crate::extras::tail;
use crate::audio::{self, Track};
use crate::caps::Caps;
use crate::filters::{self, Burn, Picture};
use crate::opts::{Opts, Problem};
use crate::probe::{Info, Sound};
use crate::time::number;
use crate::video;
use std::path::Path;

pub fn plan(files: &[(&Path, &Info)], o: &Opts, caps: &Caps, out: &Path) -> Result<Plan, Problem> {
    let only = audio::ONLY.contains(&o.get("out"));
    if files.len() < 2 || crate::image::STILL.contains(&o.get("out")) || o.get("out") == "gif" {
        return Err(Problem::Join);
    }
    if [o.get("vcodec"), o.get("acodec")].contains(&"copy") {
        return Err(Problem::Copy);
    }
    let length: f64 = files.iter().map(|f| f.1.length).sum();
    let sound = !(o.get("acodec") == "none") && files.iter().any(|f| !f.1.audio.is_empty());
    let mut a = start_of(o);
    for (path, info) in files {
        if info.length <= 0.0 {
            return Err(Problem::Length); // silence for a file without sound needs it
        }
        a.extend(strings(&LOCAL));
        a.extend(["-i".into(), path.to_string_lossy().into_owned()]);
    }
    let mut size = None;
    if !only {
        // only the size of the picture is taken from the options: it is that of the first film
        let first = files[0].1.video.as_ref().ok_or(Problem::Join)?;
        let g = filters::graph(&Picture { src: first, opts: &Opts::default().with(&["height", "w", "h"].map(|k| (k, o.get(k)))), burn: Burn::None, logo: None, start: 0.0, length, at_most: None, tonemap: false })?;
        size = Some((g.w & !1, g.h & !1, if first.fps > 0.0 { first.fps } else { 30.0 }));
    }
    let (mut graph, mut ends) = (String::new(), String::new());
    for (n, (_, info)) in files.iter().enumerate() {
        if let Some((w, h, fps)) = size {
            let v = info.video.as_ref().ok_or(Problem::Join)?;
            graph += &format!("[{n}:v:{}]scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={},format=yuv420p[v{n}];", v.nth, number(fps));
            ends += &format!("[v{n}]");
        }
        if sound {
            graph += &if info.audio.is_empty() { format!("anullsrc=r=48000:cl=stereo,atrim=duration={}", number(info.length)) } else { format!("[{n}:a:0]aresample=48000,aformat=channel_layouts=stereo") };
            graph += &format!("[a{n}];");
            ends += &format!("[a{n}]");
        }
    }
    if ends.is_empty() {
        return Err(Problem::NoSound);
    }
    graph += &format!("{ends}concat=n={}:v={}:a={}{}{}", files.len(), u8::from(!only), u8::from(sound), if only { "" } else { "[v]" }, if sound { "[a]" } else { "" });
    a.extend(["-filter_complex".into(), graph]);
    if !only {
        a.extend(strings(&["-map", "[v]"]));
        a.extend(video::args(o, caps, false, None)?.args);
    }
    if sound {
        let s = Sound { codec: "pcm".into(), rate: 48000, channels: 2, ..Sound::default() };
        a.extend(strings(&["-map", "[a]"]));
        let plain = ["volume", "norm", "fadein", "fadeout", "rate", "quiet"].iter().fold(o.clone(), |mut o, k| {
            o.set(k, crate::opts::field(k).map_or("", |f| f.default()));
            o
        });
        a.extend(audio::args(&plain, caps, &Track { sound: &s, nth: 0, length, whole: false, kbit: None, only })?);
    }
    a.extend(tail(o, true)?);
    a.extend(strings(&["-map_chapters", "-1"]));
    a.push(out.to_string_lossy().into_owned());
    Ok(Plan { passes: vec![a], length, smaller: None })
}

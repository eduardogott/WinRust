//! Encoders of the picture and their settings.
use crate::caps::{Caps, HARDWARE};
use crate::opts::{Opts, Problem};

struct Codec {
    key: &'static str,
    /// The first one this FFmpeg has is used.
    software: &'static [&'static str],
    /// The name graphics cards have it under: `<this>_nvenc`.
    hardware: &'static str,
    holds: &'static [&'static str],
    /// How FFmpeg names it in a file.
    stream: &'static [&'static str],
    /// Best and worst quality number and the usual one.
    quality: (f64, f64, f64),
}

const CODECS: [Codec; 9] = [
    Codec { key: "h264", software: &["libx264", "libopenh264", "h264_mf"], hardware: "h264", holds: &["mp4", "mkv", "mov", "avi", "ts"], stream: &["h264"], quality: (0.0, 51.0, 22.0) },
    Codec { key: "hevc", software: &["libx265", "hevc_mf"], hardware: "hevc", holds: &["mp4", "mkv", "mov", "ts"], stream: &["hevc"], quality: (0.0, 51.0, 26.0) },
    Codec { key: "av1", software: &["libsvtav1", "libaom-av1"], hardware: "av1", holds: &["mp4", "mkv", "webm"], stream: &["av1"], quality: (0.0, 63.0, 32.0) },
    Codec { key: "vp9", software: &["libvpx-vp9"], hardware: "", holds: &["mp4", "mkv", "webm"], stream: &["vp9", "vp8"], quality: (0.0, 63.0, 32.0) },
    Codec { key: "mpeg4", software: &["mpeg4"], hardware: "", holds: &["mp4", "mkv", "mov", "avi", "ts"], stream: &["mpeg4"], quality: (1.0, 31.0, 4.0) },
    Codec { key: "mpeg2", software: &["mpeg2video"], hardware: "", holds: &["mp4", "mkv", "mov", "avi", "ts"], stream: &["mpeg2video", "mpeg1video"], quality: (1.0, 31.0, 4.0) },
    Codec { key: "prores", software: &["prores_ks"], hardware: "", holds: &["mov", "mkv"], stream: &["prores"], quality: (0.0, 0.0, 0.0) },
    Codec { key: "dnxhr", software: &["dnxhd"], hardware: "", holds: &["mov", "mkv"], stream: &["dnxhd"], quality: (0.0, 0.0, 0.0) },
    Codec { key: "ffv1", software: &["ffv1"], hardware: "", holds: &["mkv", "avi"], stream: &["ffv1"], quality: (0.0, 0.0, 0.0) },
];

pub struct Video {
    pub args: Vec<String>,
    /// The bitrate is met by going over the film twice.
    pub twice: bool,
}

/// The codecs a container can hold, for the form.
pub fn choices(out: &str) -> Vec<&'static str> {
    CODECS.iter().filter(|c| c.holds.contains(&out)).map(|c| c.key).collect()
}

/// Best and worst quality number and the usual one; None where there is nothing to choose.
pub fn quality(o: &Opts) -> Option<(f64, f64, f64)> {
    codec(o).map(|c| c.quality).filter(|q| q.1 > 0.0)
}

/// Whether a stream can go into `out` as it is.
pub fn holds(out: &str, stream: &str) -> bool {
    out == "mkv" || CODECS.iter().any(|c| c.stream.contains(&stream) && c.holds.contains(&out))
}

fn codec(o: &Opts) -> Option<&'static Codec> {
    let key = match (o.get("vcodec"), o.get("out")) {
        ("auto", "webm") => "vp9",
        ("auto", "avi") => "mpeg4", // what old players expect in this container
        ("auto", _) => "h264",
        (k, _) => k,
    };
    CODECS.iter().find(|c| c.key == key)
}

/// From fastest to slowest.
fn speed(o: &Opts) -> usize {
    o.get("speed").parse::<usize>().unwrap_or(4).clamp(1, 7) - 1
}

/// The result has 8 bits per colour.
pub fn shallow(o: &Opts, deep: bool) -> bool {
    match (o.get("depth"), codec(o).map_or("", |c| c.key)) {
        ("10", _) | (_, "prores") => false,
        ("8", _) => true,
        (_, "h264" | "mpeg4" | "mpeg2" | "dnxhr") => true,
        _ => !deep,
    }
}

/// `kbit`: a bitrate worked out from the wanted size; else what the options say.
pub fn args(o: &Opts, caps: &Caps, deep: bool, kbit: Option<f64>) -> Result<Video, Problem> {
    let c = codec(o).ok_or(Problem::Codec)?;
    if !c.holds.contains(&o.get("out")) {
        return Err(Problem::Codec);
    }
    let shallow = shallow(o, deep);
    let ten = !shallow;
    if ten && matches!(c.key, "mpeg4" | "mpeg2") {
        return Err(Problem::Field("depth"));
    }
    let q = if c.quality.1 > 0.0 { o.within("crf", c.quality.0, c.quality.1)?.unwrap_or(c.quality.2) } else { 0.0 };
    let kbit = match (kbit, o.get("vmode")) {
        (None, "bitrate") => Some(o.within("vbit", 10.0, 800_000.0)?.ok_or(Problem::Field("vbit"))?),
        (k, _) => k,
    }
    .filter(|_| c.quality.1 > 0.0);
    let n = crate::time::number;
    let mut a: Vec<String> = vec![];
    let mut push = |v: &[&str]| a.extend(v.iter().map(|s| s.to_string()));
    let chroma = o.get("chroma");
    let hardware = HARDWARE.iter().find(|h| h.0 == o.get("device")).filter(|_| !c.hardware.is_empty());
    let encoder: &'static str;
    if let Some((device, suffix)) = hardware {
        let list = ["h264_nvenc", "hevc_nvenc", "av1_nvenc", "h264_qsv", "hevc_qsv", "av1_qsv", "h264_amf", "hevc_amf", "av1_amf"];
        encoder = list.into_iter().find(|e| *e == format!("{}_{suffix}", c.hardware)).filter(|e| caps.has(e)).ok_or(Problem::Encoder)?;
        if chroma != "420" || (ten && c.key == "h264") {
            return Err(Problem::Codec);
        }
        push(&["-c:v", encoder]);
        let s = speed(o);
        match *device {
            "nvidia" => push(&["-preset", ["p1", "p2", "p3", "p4", "p5", "p6", "p7"][s]]),
            "intel" => push(&["-preset", ["veryfast", "faster", "fast", "medium", "slow", "slower", "veryslow"][s]]),
            _ => push(&["-quality", ["speed", "speed", "speed", "balanced", "quality", "quality", "quality"][s]]),
        }
        match (kbit, *device) {
            (Some(k), "nvidia") => push(&["-rc", "vbr", "-b:v", &rate(k), "-maxrate", &rate(k * 1.5), "-bufsize", &rate(k * 2.0)]),
            (Some(k), _) => push(&["-b:v", &rate(k), "-maxrate", &rate(k * 1.5), "-bufsize", &rate(k * 2.0)]),
            (None, "nvidia") => push(&["-rc", "vbr", "-cq", &n(q), "-b:v", "0"]),
            (None, "intel") => push(&["-global_quality", &n(q)]),
            // AMD counts to 255 for AV1
            (None, _) => {
                let q = n(if c.key == "av1" { (q * 4.0).min(255.0) } else { q }.round());
                push(&["-rc", "cqp", "-qp_i", &q, "-qp_p", &q]);
            }
        }
        push(&["-pix_fmt", if ten { "p010le" } else { "nv12" }]);
    } else {
        encoder = caps.first(c.software).ok_or(Problem::Encoder)?;
        push(&["-c:v", encoder]);
        software(&mut push, o, encoder, q, kbit);
        push(&["-pix_fmt", &pixels(encoder, chroma, ten)?]);
    }
    if c.key == "hevc" && matches!(o.get("out"), "mp4" | "mov") {
        push(&["-tag:v", "hvc1"]); // Apple's players know it only by this name
    }
    if let Some(g) = o.within("gop", 1.0, 10_000.0)? {
        push(&["-g", &n(g.round())]);
    }
    let able = matches!(encoder, "libx264" | "libx265" | "libvpx-vp9" | "libaom-av1" | "mpeg4" | "mpeg2video");
    let twice = able && kbit.is_some() && (o.on("twopass") || o.get("vmode") == "size");
    Ok(Video { args: a, twice })
}

fn rate(k: f64) -> String {
    format!("{}k", k.round().max(1.0))
}

fn software(push: &mut impl FnMut(&[&str]), o: &Opts, encoder: &str, q: f64, kbit: Option<f64>) {
    let (s, q) = (speed(o), crate::time::number(q));
    let whole = crate::time::number(q.parse::<f64>().unwrap_or(0.0).round());
    let tune = o.get("tune");
    match encoder {
        "libx264" | "libx265" => {
            push(&["-preset", ["ultrafast", "veryfast", "fast", "medium", "slow", "slower", "veryslow"][s]]);
            if tune != "none" && (encoder == "libx264" || matches!(tune, "animation" | "grain" | "fastdecode" | "zerolatency")) {
                push(&["-tune", tune]);
            }
            if kbit.is_none() {
                push(&["-crf", &q]);
            }
        }
        "libsvtav1" => {
            push(&["-preset", ["12", "10", "9", "8", "6", "4", "2"][s]]);
            if kbit.is_none() {
                push(&["-crf", &whole]);
            }
        }
        "libvpx-vp9" | "libaom-av1" => {
            let steps = if encoder == "libaom-av1" { ["8", "7", "6", "5", "4", "3", "2"] } else { ["8", "5", "4", "3", "2", "1", "0"] };
            push(&["-deadline", if encoder == "libvpx-vp9" && s == 0 { "realtime" } else { "good" }, "-cpu-used", steps[s], "-row-mt", "1"]);
            if kbit.is_none() {
                push(&["-crf", &whole, "-b:v", "0"]);
            }
        }
        "mpeg4" | "mpeg2video" if kbit.is_none() => push(&["-q:v", &q]),
        "prores_ks" => push(&["-profile:v", if o.get("chroma") == "444" { "4" } else { "3" }, "-vendor", "apl0"]),
        "dnxhd" => push(&["-profile:v", if o.get("depth") == "10" { "dnxhr_hqx" } else { "dnxhr_hq" }]),
        "ffv1" => push(&["-level", "3", "-slices", "16", "-slicecrc", "1"]),
        _ => {}
    }
    match kbit {
        Some(k) if matches!(encoder, "libx264" | "libx265" | "mpeg4" | "mpeg2video") => push(&["-b:v", &rate(k), "-maxrate", &rate(k * 2.0), "-bufsize", &rate(k * 4.0)]),
        Some(k) => push(&["-b:v", &rate(k)]),
        None => {}
    }
}

fn pixels(encoder: &str, chroma: &str, ten: bool) -> Result<String, Problem> {
    Ok(match encoder {
        "prores_ks" => if chroma == "444" { "yuv444p10le" } else { "yuv422p10le" }.into(),
        "dnxhd" => if ten { "yuv422p10le" } else { "yuv422p" }.into(),
        // these know only the usual kind
        "libsvtav1" | "libopenh264" | "mpeg4" | "h264_mf" | "hevc_mf" if chroma != "420" => return Err(Problem::Field("chroma")),
        "mpeg2video" if chroma == "444" => return Err(Problem::Field("chroma")),
        "libopenh264" | "h264_mf" | "hevc_mf" if ten => return Err(Problem::Field("depth")),
        _ => format!("yuv{chroma}p{}", if ten { "10le" } else { "" }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pairs: &[(&str, &str)]) -> Result<String, Problem> {
        args(&Opts::default().with(pairs), &Caps::default(), false, None).map(|v| v.args.join(" "))
    }

    #[test]
    fn usual_ones() {
        assert_eq!(run(&[]), Ok("-c:v libx264 -preset medium -crf 22 -pix_fmt yuv420p".into()));
        assert_eq!(run(&[("vcodec", "hevc"), ("crf", "20"), ("depth", "10"), ("tune", "film")]), Ok("-c:v libx265 -preset medium -crf 20 -pix_fmt yuv420p10le -tag:v hvc1".into()));
        assert_eq!(run(&[("device", "nvidia"), ("vmode", "bitrate"), ("vbit", "4000")]), Ok("-c:v h264_nvenc -preset p4 -rc vbr -b:v 4000k -maxrate 6000k -bufsize 8000k -pix_fmt nv12".into()));
        assert_eq!(run(&[("out", "webm")]), Ok("-c:v libvpx-vp9 -deadline good -cpu-used 3 -row-mt 1 -crf 32 -b:v 0 -pix_fmt yuv420p".into()));
    }

    #[test]
    fn refuses_what_does_not_go_together() {
        assert_eq!(run(&[("out", "webm"), ("vcodec", "h264")]), Err(Problem::Codec));
        assert_eq!(run(&[("vcodec", "mpeg4"), ("depth", "10")]), Err(Problem::Field("depth")));
        assert_eq!(run(&[("crf", "60")]), Err(Problem::Field("crf")));
        assert_eq!(run(&[("vmode", "bitrate")]), Err(Problem::Field("vbit")));
        let caps = Caps::parse(" V....D libx264 x");
        assert!(matches!(args(&Opts::default().with(&[("vcodec", "av1")]), &caps, false, None), Err(Problem::Encoder)));
        assert!(holds("mkv", "anything") && holds("mp4", "h264") && !holds("webm", "h264"));
    }
}

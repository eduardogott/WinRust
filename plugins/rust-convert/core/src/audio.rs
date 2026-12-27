//! Encoders of the sound and their settings.
use crate::caps::Caps;
use crate::filters::{fade, rate};
use crate::opts::{Opts, Problem};
use crate::probe::Sound;
use crate::time::number;

struct Codec {
    key: &'static str,
    encoders: &'static [&'static str],
    holds: &'static [&'static str],
    stream: &'static [&'static str],
    /// Usual kbit/s for two channels; 0 = without loss.
    kbit: f64,
    channels: u32,
    /// The sample rates it takes; empty = any.
    rates: &'static [u32],
}

const CODECS: [Codec; 10] = [
    Codec { key: "aac", encoders: &["aac"], holds: &["mp4", "mkv", "mov", "avi", "ts", "m4a"], stream: &["aac"], kbit: 160.0, channels: 8, rates: &[] },
    Codec { key: "mp3", encoders: &["libmp3lame", "mp3_mf"], holds: &["mp4", "mkv", "mov", "avi", "ts", "mp3"], stream: &["mp3"], kbit: 192.0, channels: 2, rates: &[22050, 44100, 48000] },
    Codec { key: "opus", encoders: &["libopus", "opus"], holds: &["mp4", "mkv", "webm", "opus", "ogg"], stream: &["opus"], kbit: 128.0, channels: 8, rates: &[48000] },
    Codec { key: "vorbis", encoders: &["libvorbis"], holds: &["mkv", "webm", "ogg"], stream: &["vorbis"], kbit: 160.0, channels: 8, rates: &[22050, 44100, 48000] },
    Codec { key: "flac", encoders: &["flac"], holds: &["mp4", "mkv", "flac", "ogg"], stream: &["flac"], kbit: 0.0, channels: 8, rates: &[] },
    Codec { key: "alac", encoders: &["alac"], holds: &["mp4", "mkv", "mov", "m4a"], stream: &["alac"], kbit: 0.0, channels: 8, rates: &[] },
    Codec { key: "pcm16", encoders: &["pcm_s16le"], holds: &["mkv", "mov", "avi", "wav"], stream: &["pcm_s16le", "pcm_f32le"], kbit: 0.0, channels: 16, rates: &[] },
    Codec { key: "pcm24", encoders: &["pcm_s24le"], holds: &["mkv", "mov", "avi", "wav"], stream: &["pcm_s24le"], kbit: 0.0, channels: 16, rates: &[] },
    Codec { key: "ac3", encoders: &["ac3"], holds: &["mp4", "mkv", "mov", "avi", "ts", "ac3"], stream: &["ac3"], kbit: 192.0, channels: 6, rates: &[44100, 48000] },
    Codec { key: "eac3", encoders: &["eac3"], holds: &["mp4", "mkv", "mov", "ts"], stream: &["eac3"], kbit: 160.0, channels: 6, rates: &[44100, 48000] },
];

/// The containers that hold nothing but sound.
pub const ONLY: [&str; 7] = ["mp3", "m4a", "opus", "ogg", "flac", "wav", "ac3"];

pub fn choices(out: &str) -> Vec<&'static str> {
    CODECS.iter().filter(|c| c.holds.contains(&out)).map(|c| c.key).collect()
}

pub fn holds(out: &str, stream: &str) -> bool {
    CODECS.iter().any(|c| c.stream.contains(&stream) && c.holds.contains(&out))
}

fn codec(o: &Opts) -> Option<&'static Codec> {
    let key = match (o.get("acodec"), o.get("out")) {
        ("auto", "webm" | "opus") => "opus",
        ("auto", "avi" | "mp3") => "mp3",
        ("auto", "ogg") => "vorbis",
        ("auto", "flac") => "flac",
        ("auto", "wav") => "pcm16",
        ("auto", "ac3") => "ac3",
        ("auto", _) => "aac",
        (k, _) => k,
    };
    CODECS.iter().find(|c| c.key == key)
}

/// kbit/s of one track, as chosen or as usual for its channels.
pub fn kbit(o: &Opts, s: &Sound) -> f64 {
    let Some(c) = codec(o) else { return s.bitrate as f64 / 1000.0 };
    let channels = channels(o, c, s);
    match o.get("abit").parse::<f64>() {
        _ if c.kbit == 0.0 => f64::from(s.rate.max(44100)) * f64::from(channels) * 16.0 / 1000.0,
        Ok(k) => k,
        Err(_) => c.kbit * match channels {
            1 => 0.5,
            0 | 2 => 1.0,
            _ => 2.5,
        },
    }
}

fn channels(o: &Opts, c: &Codec, s: &Sound) -> u32 {
    o.get("achan").parse().unwrap_or(s.channels).min(c.channels)
}

pub fn filters(o: &Opts, s: &Sound, length: f64, only: bool) -> Result<Vec<String>, Problem> {
    let mut v = vec![];
    if o.on("quiet") && only {
        v.push("silenceremove=start_periods=1:start_threshold=-50dB:stop_periods=-1:stop_duration=1:stop_threshold=-50dB".to_string());
    }
    let mut speed = rate(o);
    while speed < 0.5 {
        v.push("atempo=0.5".into());
        speed *= 2.0;
    }
    if speed != 1.0 {
        v.push(format!("atempo={}", number(speed)));
    }
    if let Some(p) = o.within("volume", 0.0, 1000.0)?.filter(|p| *p != 100.0) {
        v.push(format!("volume={}", number(p / 100.0)));
    }
    if o.on("norm") {
        // it works at 192 kHz inside and would leave it like that
        v.push(format!("loudnorm=I=-16:TP=-1.5:LRA=11,aresample={}", s.rate.clamp(22050, 48000)));
    }
    for (key, kind) in [("fadein", "in"), ("fadeout", "out")] {
        if let Some((at, len)) = fade(o, key, length)? {
            v.push(format!("afade=t={kind}:st={at}:d={len}"));
        }
    }
    Ok(v)
}

pub struct Track<'a> {
    pub sound: &'a Sound,
    /// Its number in the result.
    pub nth: usize,
    /// Seconds of the result.
    pub length: f64,
    /// Whole and at its own pace: then it may be taken over as it is.
    pub whole: bool,
    /// kbit/s that the wanted size leaves.
    pub kbit: Option<f64>,
    /// The result has no picture.
    pub only: bool,
}

pub fn args(o: &Opts, caps: &Caps, t: &Track) -> Result<Vec<String>, Problem> {
    let (out, s, n) = (o.get("out"), t.sound, t.nth);
    let filters = filters(o, s, t.length, t.only)?;
    let same = filters.is_empty() && o.get("arate") == "same" && o.get("achan") == "same";
    let copy = vec![format!("-c:a:{n}"), "copy".to_string()];
    match o.get("acodec") {
        "copy" if !same => return Err(Problem::Copy),
        "copy" if out != "mkv" && !holds(out, &s.codec) => return Err(Problem::Codec),
        "copy" => return Ok(copy),
        // nothing to do to it: no reason to lose quality
        "auto" if same && t.whole && t.kbit.is_none() && o.get("abit") == "auto" && holds(out, &s.codec) => return Ok(copy),
        _ => {}
    }
    let c = codec(o).filter(|c| c.holds.contains(&out)).ok_or(Problem::Codec)?;
    let encoder = caps.first(c.encoders).ok_or(Problem::Encoder)?;
    let mut a = vec![format!("-c:a:{n}"), encoder.to_string()];
    if encoder == "opus" {
        a.extend(["-strict".to_string(), "-2".to_string()]);
    }
    if c.kbit > 0.0 {
        a.extend([format!("-b:a:{n}"), format!("{}k", t.kbit.unwrap_or_else(|| kbit(o, s)).round())]);
    }
    let want = channels(o, c, s);
    if want != s.channels && want > 0 {
        a.extend([format!("-ac:a:{n}"), want.to_string()]);
    }
    let rate = o.get("arate").parse::<u32>().unwrap_or(s.rate);
    // the next one up that it takes, or its highest
    let fits = if c.rates.is_empty() { rate } else { c.rates.iter().copied().find(|r| *r >= rate).or(c.rates.last().copied()).unwrap_or(rate) };
    if fits != s.rate && fits > 0 {
        a.extend([format!("-ar:a:{n}"), fits.to_string()]);
    }
    if !filters.is_empty() {
        a.extend([format!("-filter:a:{n}"), filters.join(",")]);
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pairs: &[(&str, &str)], codec: &str, channels: u32, rate: u32) -> Result<String, Problem> {
        let s = Sound { codec: codec.into(), channels, rate, ..Sound::default() };
        let t = Track { sound: &s, nth: 0, length: 60.0, whole: true, kbit: None, only: true };
        args(&Opts::default().with(pairs), &Caps::default(), &t).map(|v| v.join(" "))
    }

    #[test]
    fn copies_when_it_can() {
        assert_eq!(run(&[("out", "m4a")], "aac", 2, 48000), Ok("-c:a:0 copy".into()));
        assert_eq!(run(&[("out", "mp3")], "aac", 2, 48000), Ok("-c:a:0 libmp3lame -b:a:0 192k".into()));
        assert_eq!(run(&[("out", "m4a"), ("volume", "150")], "aac", 1, 48000), Ok("-c:a:0 aac -b:a:0 80k -filter:a:0 volume=1.5".into()));
        assert_eq!(run(&[("out", "mp3"), ("acodec", "copy")], "aac", 2, 48000), Err(Problem::Codec));
        assert_eq!(run(&[("out", "mp3"), ("acodec", "copy"), ("norm", "1")], "mp3", 2, 48000), Err(Problem::Copy));
    }

    #[test]
    fn keeps_to_what_the_encoder_takes() {
        assert_eq!(run(&[("out", "mp3")], "dts", 6, 96000), Ok("-c:a:0 libmp3lame -b:a:0 192k -ac:a:0 2 -ar:a:0 48000".into()));
        assert_eq!(run(&[("out", "opus"), ("arate", "44100")], "flac", 2, 44100), Ok("-c:a:0 libopus -b:a:0 128k -ar:a:0 48000".into()));
        assert_eq!(run(&[("out", "wav"), ("rate", "0.25")], "mp3", 2, 44100), Ok("-c:a:0 pcm_s16le -filter:a:0 atempo=0.5,atempo=0.5".into()));
    }
}

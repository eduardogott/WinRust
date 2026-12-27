//! What a file is: `ffprobe -v error -show_format -show_streams -of flat`.
use std::collections::HashMap;

pub const ARGS: [&str; 6] = ["-v", "error", "-show_format", "-show_streams", "-of", "flat"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Media {
    Video,
    Audio,
    Image,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Info {
    /// Seconds; 0 when it is not known.
    pub length: f64,
    pub bytes: u64,
    /// Bits per second of the whole file.
    pub bitrate: u64,
    pub format: String,
    pub video: Option<Pictures>,
    pub audio: Vec<Sound>,
    pub subs: Vec<Sub>,
    /// The index of a cover picture.
    pub cover: Option<usize>,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pictures {
    /// Its number among the video streams.
    pub nth: usize,
    pub codec: String,
    /// As shown: a turned phone video is taller than wide.
    pub w: u32,
    pub h: u32,
    pub fps: f64,
    pub deep: bool,
    pub hdr: bool,
    pub alpha: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Sound {
    pub codec: String,
    pub bitrate: u64,
    pub rate: u32,
    pub channels: u32,
    pub language: String,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Sub {
    pub codec: String,
    pub language: String,
}

impl Sub {
    /// Pictures of text, as on DVDs and Blu-rays.
    pub fn drawn(&self) -> bool {
        matches!(self.codec.as_str(), "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub")
    }
}

fn ratio(s: &str) -> f64 {
    let (a, b) = s.split_once('/').unwrap_or((s, "1"));
    let (a, b): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(0.0));
    if b > 0.0 { a / b } else { 0.0 }
}

pub fn parse(text: &str) -> Info {
    let map: HashMap<&str, String> = text
        .lines()
        .filter_map(|l| l.trim().split_once('='))
        .map(|(k, v)| (k, v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v).replace("\\\"", "\"").replace("\\\\", "\\")))
        .collect();
    let get = |k: &str| map.get(k).map_or("", |v| v.as_str());
    let num = |k: &str| get(k).parse::<f64>().unwrap_or(0.0);
    let mut i = Info {
        length: num("format.duration").max(0.0), bytes: num("format.size") as u64, bitrate: num("format.bit_rate") as u64, format: get("format.format_name").into(),
        ..Info::default()
    };
    let mut nth = 0;
    for n in 0.. {
        let at = |k: &str| format!("streams.stream.{n}.{k}");
        let s = |k: &str| get(&at(k)).to_string();
        if !map.contains_key(at("index").as_str()) {
            break;
        }
        match s("codec_type").as_str() {
            "video" => {
                if s("disposition.attached_pic") == "1" {
                    i.cover = i.cover.or(Some(n));
                } else if i.video.is_none() {
                    let (mut w, mut h) = (num(&at("width")) as u32, num(&at("height")) as u32);
                    let turned = (0..4).map(|k| num(&at(&format!("side_data_list.side_data.{k}.rotation")))).find(|r| *r != 0.0).unwrap_or(0.0);
                    if (turned as i32).rem_euclid(180) == 90 {
                        std::mem::swap(&mut w, &mut h);
                    }
                    let fps = [ratio(&s("avg_frame_rate")), ratio(&s("r_frame_rate"))].into_iter().find(|f| *f > 0.0 && *f < 1000.0).unwrap_or(0.0);
                    let pixels = s("pix_fmt");
                    i.video = Some(Pictures {
                        nth, codec: s("codec_name"), w, h, fps, deep: ["10", "12", "16"].iter().any(|d| pixels.contains(&format!("p{d}"))),
                        hdr: matches!(s("color_transfer").as_str(), "smpte2084" | "arib-std-b67"),
                        alpha: ["rgba", "bgra", "argb", "abgr", "gbrap", "yuva", "ya8", "ya16", "pal8"].iter().any(|a| pixels.starts_with(a)),
                    });
                }
                nth += 1;
            }
            "audio" => i.audio.push(Sound {
                codec: s("codec_name"), bitrate: num(&at("bit_rate")) as u64, rate: num(&at("sample_rate")) as u32, channels: num(&at("channels")) as u32,
                language: s("tags.language"),
            }),
            "subtitle" => i.subs.push(Sub { codec: s("codec_name"), language: s("tags.language") }),
            _ => {}
        }
    }
    i
}

impl Info {
    /// None: nothing FFmpeg could convert.
    pub fn media(&self) -> Option<Media> {
        let still = self.format.ends_with("_pipe") || matches!(self.format.as_str(), "image2" | "ico");
        match &self.video {
            Some(_) if still && self.audio.is_empty() => Some(Media::Image),
            // HEIC and AVIF are written like films of one picture
            Some(v) if self.audio.is_empty() && self.length < 0.05 && matches!(v.codec.as_str(), "hevc" | "av1" | "mjpeg" | "png" | "webp") => Some(Media::Image),
            Some(_) => Some(Media::Video),
            None if !self.audio.is_empty() => Some(Media::Audio),
            None => None,
        }
    }

    /// "1920×1080, 29.97 fps, h264, aac"
    pub fn summary(&self) -> String {
        let mut v = vec![];
        if let Some(p) = &self.video {
            v.push(format!("{}×{}", p.w, p.h));
            if self.media() == Some(Media::Video) && p.fps > 0.0 {
                v.push(format!("{} fps", ((p.fps * 100.0).round() / 100.0)));
            }
            v.push(p.codec.clone() + if p.hdr { " HDR" } else { "" });
        }
        if let Some(a) = self.audio.first() {
            v.push(a.codec.clone() + &if self.audio.len() > 1 { format!(" ×{}", self.audio.len()) } else { String::new() });
        }
        v.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_phone_video() {
        let i = parse("streams.stream.0.index=0\nstreams.stream.0.codec_name=\"hevc\"\nstreams.stream.0.codec_type=\"video\"\nstreams.stream.0.width=3840\nstreams.stream.0.height=2160\nstreams.stream.0.pix_fmt=\"yuv420p10le\"\nstreams.stream.0.color_transfer=\"arib-std-b67\"\nstreams.stream.0.avg_frame_rate=\"30000/1001\"\nstreams.stream.0.side_data_list.side_data.1.rotation=-90\nstreams.stream.1.index=1\r\nstreams.stream.1.codec_type=\"audio\"\nstreams.stream.1.codec_name=\"aac\"\nstreams.stream.1.bit_rate=\"128000\"\nstreams.stream.2.index=2\nstreams.stream.2.codec_type=\"subtitle\"\nstreams.stream.2.codec_name=\"hdmv_pgs_subtitle\"\nformat.format_name=\"mov,mp4\"\nformat.duration=\"12.5\"\nformat.size=\"1000\"");
        let v = i.video.as_ref().unwrap();
        assert_eq!((v.w, v.h, v.deep, v.hdr), (2160, 3840, true, true));
        assert_eq!(i.summary(), "2160×3840, 29.97 fps, hevc HDR, aac");
        assert!(i.subs[0].drawn() && i.media() == Some(Media::Video) && i.length == 12.5);
    }

    #[test]
    fn a_song_with_a_cover_is_a_song() {
        let i = parse("streams.stream.0.index=0\nstreams.stream.0.codec_type=\"audio\"\nstreams.stream.0.codec_name=\"mp3\"\nstreams.stream.1.index=1\nstreams.stream.1.codec_type=\"video\"\nstreams.stream.1.disposition.attached_pic=1\nformat.duration=\"N/A\"");
        assert_eq!((i.media(), i.cover, i.length), (Some(Media::Audio), Some(1), 0.0));
        assert_eq!(parse("").media(), None);
    }
}

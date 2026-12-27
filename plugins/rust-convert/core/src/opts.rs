//! Every option as key and value, and what the form needs to know about it. Labels are in the program's texts under the
//! same keys: `vcodec` and `vcodec.h264`.
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// One of these values; the first is the default.
    Choice(&'static [&'static str]),
    /// Typed; empty = as FFmpeg does it or not at all.
    Text,
    /// "1" or empty.
    Check,
    /// The path of a file, with a button to choose one.
    File,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Field {
    pub key: &'static str,
    pub page: Page,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Format,
    Video,
    Picture,
    Audio,
    Adds,
    Image,
    Extra,
}

pub const PAGES: [(Page, &str); 7] = [
    (Page::Format, "format"), (Page::Video, "video"), (Page::Picture, "picture"), (Page::Audio, "audio"), (Page::Adds, "adds"), (Page::Image, "image"),
    (Page::Extra, "extra"),
];

const fn f(page: Page, key: &'static str, kind: Kind) -> Field {
    Field { key, page, kind }
}

use Kind::{Check, Choice, File, Text};
use Page::{Adds, Audio, Extra, Format, Image, Picture, Video};

pub const FIELDS: [Field; 64] = [
    f(Format, "out", Choice(&[
        "mp4", "mkv", "mov", "webm", "avi", "ts", "gif", "mp3", "m4a", "opus", "ogg", "flac", "wav", "ac3", "jpg", "png", "webp", "avif", "bmp", "tiff",
    ])),
    f(Format, "start", Text),
    f(Format, "end", Text),
    f(Format, "split", Text),
    f(Format, "title", Text),
    f(Format, "meta", Choice(&["keep", "remove"])),
    f(Format, "chapters", Choice(&["keep", "remove"])),
    f(Format, "web", Check),
    f(Video, "vcodec", Choice(&["auto", "copy", "h264", "hevc", "av1", "vp9", "mpeg4", "mpeg2", "prores", "dnxhr", "ffv1", "none"])),
    f(Video, "device", Choice(&["cpu", "nvidia", "intel", "amd"])),
    f(Video, "vmode", Choice(&["quality", "bitrate", "size"])),
    f(Video, "crf", Text),
    f(Video, "vbit", Text),
    f(Video, "size", Text),
    f(Video, "twopass", Check),
    f(Video, "speed", Choice(&["4", "1", "2", "3", "5", "6", "7"])),
    f(Video, "tune", Choice(&["none", "film", "animation", "grain", "stillimage", "fastdecode", "zerolatency"])),
    f(Video, "depth", Choice(&["same", "8", "10"])),
    f(Video, "chroma", Choice(&["420", "422", "444"])),
    f(Video, "fps", Text),
    f(Video, "gop", Text),
    f(Picture, "height", Choice(&["same", "2160", "1440", "1080", "720", "576", "480", "360", "240", "custom"])),
    f(Picture, "w", Text),
    f(Picture, "h", Text),
    f(Picture, "fit", Choice(&["fit", "pad", "fill", "stretch"])),
    f(Picture, "crop", Text),
    f(Picture, "turn", Choice(&["0", "90", "180", "270"])),
    f(Picture, "fliph", Check),
    f(Picture, "flipv", Check),
    f(Picture, "deint", Check),
    f(Picture, "hdr", Check),
    f(Picture, "gray", Check),
    f(Picture, "denoise", Choice(&["none", "light", "medium", "strong"])),
    f(Picture, "sharpen", Choice(&["none", "light", "medium", "strong"])),
    f(Picture, "bright", Text),
    f(Picture, "contrast", Text),
    f(Picture, "satur", Text),
    f(Picture, "rate", Choice(&["1", "0.25", "0.5", "0.75", "1.25", "1.5", "2", "4", "8"])),
    f(Audio, "acodec", Choice(&["auto", "copy", "aac", "mp3", "opus", "vorbis", "flac", "alac", "pcm16", "pcm24", "ac3", "eac3", "none"])),
    f(Audio, "abit", Choice(&["auto", "64", "96", "128", "160", "192", "256", "320"])),
    f(Audio, "arate", Choice(&["same", "22050", "44100", "48000", "96000"])),
    f(Audio, "achan", Choice(&["same", "1", "2", "6"])),
    f(Audio, "atrack", Choice(&["first", "all", "2", "3", "4"])),
    f(Audio, "volume", Text),
    f(Audio, "norm", Check),
    f(Audio, "quiet", Check),
    f(Adds, "subs", Choice(&["keep", "burn", "none"])),
    f(Adds, "subfile", File),
    f(Adds, "subtrack", Choice(&["1", "2", "3", "4", "5"])),
    f(Adds, "logo", File),
    f(Adds, "logopos", Choice(&["br", "bl", "tr", "tl", "center"])),
    f(Adds, "logosize", Choice(&["15", "5", "10", "25", "50", "100"])),
    f(Adds, "fadein", Text),
    f(Adds, "fadeout", Text),
    f(Image, "quality", Text),
    f(Image, "every", Text),
    f(Image, "gifcolors", Choice(&["256", "128", "64", "32", "16"])),
    f(Image, "dither", Choice(&["sierra2_4a", "bayer", "floyd_steinberg", "none"])),
    f(Image, "loop", Choice(&["always", "once"])),
    f(Extra, "hwdec", Check),
    f(Extra, "threads", Text),
    f(Extra, "priority", Choice(&["low", "normal"])),
    f(Extra, "inargs", Text),
    f(Extra, "outargs", Text),
];

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

impl Field {
    pub fn default(&self) -> &'static str {
        match self.kind {
            Choice(c) => c[0],
            _ => "",
        }
    }
}

/// The options of one file. Only what differs from the default is kept.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Opts(BTreeMap<&'static str, String>);

impl Opts {
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or_else(|| field(key).map_or("", |f| f.default()), |v| v.as_str())
    }

    /// An unknown key or a value that is not among the choices changes nothing.
    pub fn set(&mut self, key: &str, value: &str) {
        let Some(f) = field(key) else { return };
        let value: String = value.chars().filter(|c| !c.is_control()).collect();
        let value = value.trim();
        if value == f.default() {
            self.0.remove(f.key);
        } else if match f.kind {
            Choice(c) => c.contains(&value),
            Check => value == "1",
            Text | File => true,
        } {
            self.0.insert(f.key, value.to_string());
        }
    }

    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }

    /// A number the user typed; a comma counts as the decimal point.
    pub fn number(&self, key: &'static str) -> Result<Option<f64>, Problem> {
        let s = self.get(key);
        if s.is_empty() {
            return Ok(None);
        }
        let n: f64 = s.replace(',', ".").parse().map_err(|_| Problem::Field(key))?;
        if n.is_finite() { Ok(Some(n)) } else { Err(Problem::Field(key)) }
    }

    /// The same, but only between the two.
    pub fn within(&self, key: &'static str, low: f64, high: f64) -> Result<Option<f64>, Problem> {
        match self.number(key)? {
            Some(n) if n < low || n > high => Err(Problem::Field(key)),
            n => Ok(n),
        }
    }

    pub fn write(&self) -> String {
        self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
    }

    pub fn read(text: &str) -> Opts {
        let mut o = Opts::default();
        text.lines().filter_map(|l| l.split_once('=')).for_each(|(k, v)| o.set(k.trim(), v));
        o
    }

    /// Takes over everything `other` sets, and nothing else.
    pub fn with(mut self, pairs: &[(&str, &str)]) -> Opts {
        pairs.iter().for_each(|(k, v)| self.set(k, v));
        self
    }
}

/// Why there is no command line. The texts are in the program under `problem.*`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Problem {
    /// The option with this key cannot be read or is out of range.
    Field(&'static str),
    /// This format cannot hold that kind of video or sound.
    Codec,
    /// Copying without converting and changing the picture or sound at the same time.
    Copy,
    /// The wanted size is too small for the length.
    Small,
    /// The length is not known, but needed.
    Length,
    NoSound,
    NoVideo,
    /// The end is not after the start.
    Range,
    /// The file has no such subtitles.
    NoSubs,
    /// Join needs at least two files with a picture, or only sounds.
    Join,
    /// This FFmpeg cannot write it.
    Encoder,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_every_page_has_some() {
        for (i, a) in FIELDS.iter().enumerate() {
            assert!(FIELDS[i + 1..].iter().all(|b| a.key != b.key), "{}", a.key);
        }
        for (p, _) in PAGES {
            let n = FIELDS.iter().filter(|f| f.page == p).count();
            assert!((3..=17).contains(&n), "{p:?} {n}");
        }
    }

    #[test]
    fn keeps_only_what_differs_and_refuses_nonsense() {
        let mut o = Opts::default();
        assert_eq!((o.get("out"), o.get("crf"), o.get("nothing")), ("mp4", "", ""));
        o.set("out", "mkv");
        o.set("out", "exe");
        o.set("crf", " 2\n0 ");
        o.set("web", "yes");
        o.set("nothing", "1");
        assert_eq!(o.write(), "crf=20\nout=mkv\n");
        assert_eq!(Opts::read(&o.write()), o);
        o.set("out", "mp4");
        o.set("crf", "");
        assert_eq!(o, Opts::default());
        assert_eq!(Opts::read("title=a=b\r\nbad"), Opts::default().with(&[("title", "a=b")]));
    }

    #[test]
    fn numbers() {
        let o = Opts::default().with(&[("crf", "21,5"), ("vbit", "abc"), ("size", "inf")]);
        assert_eq!(o.number("crf"), Ok(Some(21.5)));
        assert_eq!(o.number("vbit"), Err(Problem::Field("vbit")));
        assert_eq!(o.number("size"), Err(Problem::Field("size")));
        assert_eq!(o.number("gop"), Ok(None));
        assert_eq!(o.within("crf", 0.0, 20.0), Err(Problem::Field("crf")));
    }
}

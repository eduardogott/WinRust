//! Ready choices. A preset sets its options and puts all others back to normal, except the cut and the file's own things.
use crate::opts::Opts;

pub struct Preset {
    pub id: &'static str,
    pub sets: &'static [(&'static str, &'static str)],
}

const fn p(id: &'static str, sets: &'static [(&'static str, &'static str)]) -> Preset {
    Preset { id, sets }
}

pub const PRESETS: [Preset; 21] = [
    p("everywhere", &[("out", "mp4"), ("web", "1")]),
    p("small", &[("out", "mp4"), ("vcodec", "hevc"), ("crf", "28"), ("web", "1")]),
    p("smallest", &[("out", "mp4"), ("vcodec", "av1"), ("crf", "36"), ("acodec", "opus"), ("abit", "96"), ("web", "1")]),
    p("best", &[("out", "mkv"), ("crf", "16"), ("speed", "6"), ("atrack", "all")]),
    p("send10", &[("out", "mp4"), ("vmode", "size"), ("size", "10"), ("web", "1")]),
    p("send25", &[("out", "mp4"), ("vmode", "size"), ("size", "25"), ("web", "1")]),
    p("chat", &[("out", "mp4"), ("height", "720"), ("crf", "26"), ("abit", "128"), ("achan", "2"), ("web", "1")]),
    p("web", &[("out", "webm")]),
    p("tv", &[("out", "mp4"), ("height", "1080"), ("acodec", "ac3"), ("web", "1")]),
    p("edit", &[("out", "mov"), ("vcodec", "prores"), ("acodec", "pcm16")]),
    p("container", &[("out", "mkv"), ("vcodec", "copy"), ("acodec", "copy"), ("atrack", "all")]),
    p("mute", &[("out", "mp4"), ("vcodec", "copy"), ("acodec", "none")]),
    p("gif", &[("out", "gif"), ("fps", "15"), ("height", "360")]),
    p("sound", &[("out", "mp3"), ("abit", "320")]),
    p("music", &[("out", "m4a"), ("abit", "256")]),
    p("speech", &[("out", "opus"), ("abit", "64"), ("achan", "1"), ("norm", "1")]),
    p("lossless", &[("out", "flac")]),
    p("frames", &[("out", "jpg"), ("every", "10")]),
    p("photo", &[("out", "jpg"), ("quality", "88")]),
    p("photoweb", &[("out", "webp"), ("quality", "80"), ("height", "1440")]),
    p("picture", &[("out", "png")]),
];

/// Belong to this one file and survive a change of the preset.
pub const OWN: [&str; 8] = ["start", "end", "title", "crop", "turn", "subfile", "subs", "subtrack"];

pub fn apply(to: &Opts, sets: &Opts) -> Opts {
    let mut o = sets.clone();
    OWN.iter().filter(|k| sets.get(k) == crate::opts::field(k).map_or("", |f| f.default())).for_each(|k| o.set(k, to.get(k)));
    o
}

pub fn options(id: &str) -> Option<Opts> {
    PRESETS.iter().find(|p| p.id == id).map(|p| Opts::default().with(p.sets))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_is_one_the_option_knows() {
        for p in &PRESETS {
            let o = options(p.id).unwrap();
            assert!(p.sets.iter().all(|(k, v)| o.get(k) == *v), "{}", p.id);
        }
    }

    #[test]
    fn the_cut_stays() {
        let mine = Opts::default().with(&[("start", "5"), ("crf", "10")]);
        let o = apply(&mine, &options("sound").unwrap());
        assert_eq!((o.get("start"), o.get("crf"), o.get("out")), ("5", "", "mp3"));
    }
}

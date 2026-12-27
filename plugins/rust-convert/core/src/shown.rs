//! Which options matter for what was chosen so far, and which values go with it: the form greys the rest.
use crate::opts::{Field, Kind, Opts, Page, field};
use crate::{audio, image, video};

/// Whether changing this option changes the result.
pub fn applies(key: &str, o: &Opts) -> bool {
    let out = o.get("out");
    let (sound, still, gif) = (audio::ONLY.contains(&out), image::STILL.contains(&out), out == "gif");
    let film = !sound && !still && !gif;
    let (v, a) = (o.get("vcodec"), o.get("acodec"));
    let picture = !sound && !(film && matches!(v, "copy" | "none"));
    let page = field(key).map_or(Page::Extra, |f| f.page);
    match key {
        "split" | "chapters" => film || sound,
        "web" => matches!(out, "mp4" | "mov" | "m4a"),
        "vcodec" => film,
        "fps" => picture && (film || gif || out == "webp"),
        "device" => film && picture && matches!(v, "auto" | "h264" | "hevc" | "av1") && !(v == "auto" && matches!(out, "webm" | "avi")),
        "vmode" => film && picture && video::quality(o).is_some(),
        "crf" => film && picture && o.get("vmode") == "quality" && video::quality(o).is_some(),
        "vbit" | "twopass" => film && picture && o.get("vmode") == "bitrate" && video::quality(o).is_some(),
        "size" => film && picture && o.get("vmode") == "size" && video::quality(o).is_some(),
        "tune" => film && picture && o.get("device") == "cpu" && matches!(v, "auto" | "h264" | "hevc"),
        "speed" => film && picture && !matches!(v, "mpeg4" | "mpeg2" | "prores" | "dnxhr" | "ffv1"),
        "w" | "h" => picture && o.get("height") == "custom",
        "fit" => picture && o.get("height") == "custom" && !o.get("w").is_empty() && !o.get("h").is_empty(),
        "rate" => sound || (picture && !still),
        "deint" | "hdr" => picture && !still,
        "acodec" => film || sound,
        "atrack" => (film || sound) && a != "none",
        "abit" => (film || sound) && !matches!(a, "none" | "copy" | "flac" | "alac" | "pcm16" | "pcm24") && !matches!(out, "flac" | "wav"),
        "quiet" => sound && a != "copy",
        "subs" | "subfile" => film,
        "subtrack" => film && o.get("subs") == "burn" && o.get("subfile").is_empty(),
        "logo" => picture,
        "logopos" | "logosize" => picture && !o.get("logo").is_empty(),
        "fadein" | "fadeout" => !still,
        "quality" => matches!(out, "jpg" | "webp" | "avif"),
        "every" => still,
        "gifcolors" | "dither" => gif,
        "loop" => gif || out == "webp",
        _ => match page {
            Page::Video => film && picture,
            Page::Picture => picture,
            Page::Audio => (film || sound) && !matches!(a, "none" | "copy"),
            _ => true,
        },
    }
}

/// The values to choose from: only codecs the format can hold.
pub fn values(f: &Field, o: &Opts) -> Vec<&'static str> {
    let Kind::Choice(all) = f.kind else { return vec![] };
    let out = o.get("out");
    let of = match f.key {
        "vcodec" => video::choices(out),
        "acodec" => audio::choices(out),
        _ => return all.to_vec(),
    };
    let only = audio::ONLY.contains(&out);
    all.iter().copied().filter(|v| matches!(*v, "auto" | "copy") || (*v == "none" && !only) || of.contains(v)).collect()
}

/// After a change of the format: a codec it cannot hold goes back to automatic.
pub fn settle(o: &mut Opts) {
    for key in ["vcodec", "acodec"] {
        let Some(f) = field(key) else { continue };
        if !values(f, o).contains(&o.get(key)) {
            o.set(key, f.default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_format() {
        let o = |p: &[(&str, &str)]| Opts::default().with(p);
        assert!(applies("crf", &o(&[])) && !applies("size", &o(&[])) && !applies("gifcolors", &o(&[])));
        assert!(!applies("crf", &o(&[("out", "mp3")])) && applies("volume", &o(&[("out", "mp3")])) && applies("rate", &o(&[("out", "mp3")])));
        assert!(!applies("gray", &o(&[("vcodec", "copy")])) && !applies("volume", &o(&[("acodec", "none")])));
        assert!(applies("quality", &o(&[("out", "jpg")])) && !applies("subs", &o(&[("out", "jpg")])));
        let mut w = o(&[("out", "webm"), ("vcodec", "h264"), ("acodec", "opus")]);
        settle(&mut w);
        assert_eq!((w.get("vcodec"), w.get("acodec")), ("auto", "opus"));
    }
}

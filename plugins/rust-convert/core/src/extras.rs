//! What else goes into the result: subtitles, title, chapters, the user's own arguments.
use crate::args::{Job, LOCAL, strings};
use crate::filters;
use crate::opts::{Opts, Problem};
use crate::time::number;

/// Subtitles that can be switched on and off in the player.
pub fn soft_subs(j: &Job, head: &mut Vec<String>, maps: &mut Vec<String>, codecs: &mut Vec<String>, mut inputs: usize) -> usize {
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

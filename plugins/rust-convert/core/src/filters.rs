//! What happens to the picture between reading and writing, as an FFmpeg filter graph. Sizes are worked out here, so that
//! an encoder never gets an odd width it refuses.
use crate::opts::{Opts, Problem};
use crate::probe::Pictures;
use crate::time::{self, number};
use std::path::Path;

/// A subtitle that becomes part of the picture.
pub enum Burn<'a> {
    None,
    /// Text: the file it is in and its number among that file's subtitles.
    Text(&'a Path, usize, &'a str),
    /// Pictures of text, by number in the input.
    Drawn(usize),
}

pub struct Picture<'a> {
    pub src: &'a Pictures,
    pub opts: &'a Opts,
    pub burn: Burn<'a>,
    /// Which input the logo is.
    pub logo: Option<usize>,
    /// Cut off at the start, in seconds.
    pub start: f64,
    /// Seconds of the result; 0 when it is not known.
    pub length: f64,
    /// A shorter side that `Shrink to a size` wants.
    pub at_most: Option<u32>,
    /// The result cannot show HDR.
    pub tonemap: bool,
}

pub struct Graph {
    /// From `[0:v:n]` to `[v]`.
    pub text: String,
    pub w: u32,
    pub h: u32,
    /// Something was asked for that copying the picture cannot do.
    pub changes: bool,
}

/// A path inside a filter: escaped once for the option and once more for the graph.
pub fn path(p: &Path) -> String {
    let s = p.to_string_lossy();
    let s = if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() };
    let esc = |s: &str, of: &[char]| s.chars().flat_map(|c| of.contains(&c).then_some('\\').into_iter().chain([c])).collect::<String>();
    esc(&esc(&s, &['\\', '\'', ':']), &['\\', '\'', '[', ']', ',', ';'])
}

/// How much faster it plays.
pub fn rate(o: &Opts) -> f64 {
    o.get("rate").parse().unwrap_or(1.0)
}

fn even(n: f64) -> u32 {
    ((n / 2.0).round() as u32 * 2).max(2)
}

/// "width:height:left:top"
fn crop(s: &str, w: u32, h: u32) -> Option<[u32; 4]> {
    let v: Vec<u32> = s.split([':', 'x', ',', ' ']).filter(|p| !p.is_empty()).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [cw, ch, x, y] = v[..] else { return None };
    (cw > 0 && ch > 0 && cw.checked_add(x)? <= w && ch.checked_add(y)? <= h).then_some([cw, ch, x, y])
}

/// The size of the result and the filters that make it.
fn resize(p: &Picture, w: u32, h: u32) -> Result<(u32, u32, Option<String>), Problem> {
    let o = p.opts;
    let (fw, fh) = (f64::from(w), f64::from(h));
    let to = |tw: u32, th: u32| (tw, th, Some(format!("scale={tw}:{th}:flags=lanczos,setsar=1")));
    if o.get("height") == "custom" {
        let side = |k| o.within(k, 2.0, 16384.0);
        let (bw, bh) = match (side("w")?, side("h")?) {
            (None, None) => return Err(Problem::Field("w")),
            (Some(a), None) => return Ok(to(even(a), even(a * fh / fw))),
            (None, Some(b)) => return Ok(to(even(b * fw / fh), even(b))),
            (Some(a), Some(b)) => (even(a), even(b)),
        };
        let (small, large) = ((f64::from(bw) / fw).min(f64::from(bh) / fh), (f64::from(bw) / fw).max(f64::from(bh) / fh));
        return Ok(match o.get("fit") {
            "fit" => to(even(fw * small), even(fh * small)),
            "pad" => (bw, bh, Some(format!("scale={}:{}:flags=lanczos,setsar=1,pad={bw}:{bh}:(ow-iw)/2:(oh-ih)/2", even(fw * small).min(bw), even(fh * small).min(bh)))),
            "fill" => (bw, bh, Some(format!("scale={}:{}:flags=lanczos,setsar=1,crop={bw}:{bh}", even(fw * large).max(bw), even(fh * large).max(bh)))),
            _ => to(bw, bh),
        });
    }
    // "1080" is the shorter side, so that an upright video gets the same quality; it never makes a picture larger
    let want = o.get("height").parse::<u32>().ok().into_iter().chain(p.at_most).min();
    match want.filter(|s| *s < w.min(h)) {
        Some(s) => {
            let k = f64::from(s) / fw.min(fh);
            Ok(to(even(fw * k), even(fh * k)))
        }
        None => Ok((w, h, None)),
    }
}

pub fn graph(p: &Picture) -> Result<Graph, Problem> {
    let o = p.opts;
    let (mut w, mut h) = (p.src.w, p.src.h);
    if w == 0 || h == 0 {
        return Err(Problem::NoVideo);
    }
    let mut v: Vec<String> = vec![];
    if o.on("deint") {
        v.push("bwdif=deint=interlaced".into());
    }
    if p.tonemap {
        v.push("zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p".into());
    }
    if !o.get("crop").is_empty() {
        let [cw, ch, x, y] = crop(o.get("crop"), w, h).ok_or(Problem::Field("crop"))?;
        v.push(format!("crop={cw}:{ch}:{x}:{y}:exact=1"));
        (w, h) = (cw, ch);
    }
    match o.get("turn") {
        "90" => v.push("transpose=clock".into()),
        "180" => v.push("hflip,vflip".into()),
        "270" => v.push("transpose=cclock".into()),
        _ => {}
    }
    if matches!(o.get("turn"), "90" | "270") {
        (w, h) = (h, w);
    }
    for (key, filter) in [("fliph", "hflip"), ("flipv", "vflip")] {
        if o.on(key) {
            v.push(filter.into());
        }
    }
    let size = resize(p, w, h)?;
    (w, h) = (size.0, size.1);
    v.extend(size.2);
    let level = |key: &str, of: [&str; 3]| match o.get(key) {
        "light" => Some(of[0].to_string()),
        "medium" => Some(of[1].to_string()),
        "strong" => Some(of[2].to_string()),
        _ => None,
    };
    v.extend(level("denoise", ["hqdn3d=2:1.5:3:3", "hqdn3d=4:3:6:4.5", "hqdn3d=8:6:12:9"]));
    v.extend(level("sharpen", ["unsharp=5:5:0.4", "unsharp=5:5:0.8", "unsharp=5:5:1.5"]));
    let percent = |key| Ok::<_, Problem>(o.within(key, -100.0, 100.0)?.unwrap_or(0.0) / 100.0);
    let (bright, contrast, satur) = (percent("bright")?, percent("contrast")?, percent("satur")?);
    if (bright, contrast, satur) != (0.0, 0.0, 0.0) {
        v.push(format!("eq=brightness={}:contrast={}:saturation={}", number(bright * 0.5), number(1.0 + contrast), number(1.0 + satur)));
    }
    if o.on("gray") {
        v.push("hue=s=0".into());
    }
    if let Burn::Text(file, nth, charset) = &p.burn {
        // the picture starts at 0 after a cut, the subtitles do not
        let shift = if p.start > 0.0 { [format!("setpts=PTS+{}/TB,", number(p.start)), format!(",setpts=PTS-{}/TB", number(p.start))] } else { Default::default() };
        let charset = if charset.is_empty() { String::new() } else { format!(":charenc={charset}") };
        v.push(format!("{}subtitles=filename={}:si={nth}{charset}{}", shift[0], path(file), shift[1]));
    }

    let mut text = format!("[0:v:{}]", p.src.nth);
    if let Burn::Drawn(nth) = p.burn {
        text += &format!("[0:s:{nth}]overlay=(W-w)/2:H-h:eof_action=pass,");
    }
    if let Some(input) = p.logo {
        let lw = even(f64::from(w) * o.get("logosize").parse::<f64>().unwrap_or(15.0) / 100.0);
        let m = w / 50;
        let at = match o.get("logopos") {
            "bl" => format!("{m}:H-h-{m}"),
            "tr" => format!("W-w-{m}:{m}"),
            "tl" => format!("{m}:{m}"),
            "center" => "(W-w)/2:(H-h)/2".into(),
            _ => format!("W-w-{m}:H-h-{m}"),
        };
        if v.is_empty() {
            v.push("null".into());
        }
        text += &format!("{}[base];[{input}:v]format=rgba,scale={lw}:-1[logo];[base][logo]overlay={at},", v.join(","));
        v.clear();
    }
    let speed = rate(o);
    if speed != 1.0 {
        v.push(format!("setpts=PTS/{}", number(speed)));
    }
    if let Some(fps) = o.within("fps", 0.01, 480.0)? {
        v.push(format!("fps={}", number(fps)));
    }
    for (key, kind) in [("fadein", "in"), ("fadeout", "out")] {
        if let Some((at, len)) = fade(o, key, p.length)? {
            v.push(format!("fade=t={kind}:st={at}:d={len}"));
        }
    }
    let changes = !v.is_empty() || text.contains("overlay") || w != p.src.w || h != p.src.h || text.contains(',');
    if v.is_empty() {
        v.push("null".into());
    }
    text += &v.join(",");
    Ok(Graph { text, w, h, changes })
}

/// Where a fade starts and how long it is, for pictures and sound alike.
pub fn fade(o: &Opts, key: &'static str, length: f64) -> Result<Option<(String, String)>, Problem> {
    let Some(len) = o.within(key, 0.0, 600.0)?.filter(|l| *l > 0.0) else { return Ok(None) };
    match key {
        "fadein" => Ok(Some(("0".into(), number(len)))),
        _ if length <= 0.0 => Err(Problem::Length),
        _ => Ok(Some((number((length - len).max(0.0)), number(len)))),
    }
}

/// A time field; Err when it is typed wrong.
pub fn at(o: &Opts, key: &'static str) -> Result<Option<f64>, Problem> {
    match o.get(key) {
        "" => Ok(None),
        s => time::parse(s).map(Some).ok_or(Problem::Field(key)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pairs: &[(&str, &str)], w: u32, h: u32) -> Result<Graph, Problem> {
        let (src, opts) = (Pictures { w, h, ..Pictures::default() }, Opts::default().with(pairs));
        graph(&Picture { src: &src, opts: &opts, burn: Burn::None, logo: None, start: 0.0, length: 10.0, at_most: None, tonemap: false })
    }

    #[test]
    fn sizes() {
        let size = |o: &[(&str, &str)], w, h| run(o, w, h).map(|g| (g.w, g.h));
        assert_eq!(size(&[("height", "720")], 1920, 1080), Ok((1280, 720)));
        assert_eq!(size(&[("height", "720")], 1080, 1920), Ok((720, 1280)), "upright");
        assert_eq!(size(&[("height", "1080")], 640, 360), Ok((640, 360)), "never larger");
        assert_eq!(size(&[("turn", "90"), ("height", "480")], 1920, 1080), Ok((480, 854)));
        assert_eq!(size(&[("height", "custom"), ("w", "1000"), ("h", "1000"), ("fit", "pad")], 1920, 1080), Ok((1000, 1000)));
        assert_eq!(size(&[("height", "custom"), ("w", "1000"), ("h", "1000")], 1920, 1080), Ok((1000, 562)));
        assert_eq!(size(&[("height", "custom"), ("h", "101")], 100, 100), Ok((102, 102)));
        assert_eq!(size(&[("height", "custom")], 100, 100), Err(Problem::Field("w")));
        assert_eq!(size(&[("crop", "100:50:0:0")], 200, 100), Ok((100, 50)));
        for c in ["100:50", "300:50:0:0", "100:50:150:0", "0:1:0:0", "a", "4294967295:1:1:0"] {
            assert_eq!(size(&[("crop", c)], 200, 100), Err(Problem::Field("crop")), "{c}");
        }
        assert_eq!(size(&[], 0, 0), Err(Problem::NoVideo));
    }

    #[test]
    fn knows_when_nothing_changes() {
        assert!(!run(&[], 100, 100).unwrap().changes);
        for o in [("gray", "1"), ("fliph", "1"), ("rate", "2"), ("fps", "30"), ("fadeout", "1"), ("height", "50"), ("bright", "5")] {
            let pair = if o.0 == "height" { ("height", "240") } else { o };
            assert!(run(&[pair], 1000, 1000).unwrap().changes, "{o:?}");
        }
    }

    #[test]
    fn escapes_paths() {
        assert_eq!(path(Path::new("C:/a b/it's, [x]; 1.srt")), r"C\\:/a b/it\\\'s\, \[x\]\; 1.srt");
    }
}

//! Pictures: one, a series out of a film, GIF and other moving ones.
use crate::caps::Caps;
use crate::opts::{Opts, Problem};
use crate::time::number;

pub const STILL: [&str; 6] = ["jpg", "png", "webp", "avif", "bmp", "tiff"];

/// A palette of its own makes a GIF look like the film.
pub fn gif(o: &Opts) -> String {
    let bayer = if o.get("dither") == "bayer" { ":bayer_scale=3" } else { "" };
    format!(
        "split[a][b];[a]palettegen=max_colors={}:stats_mode=diff[p];[b][p]paletteuse=dither={}{bayer}:diff_mode=rectangle", o.get("gifcolors"), o.get("dither")
    )
}

/// `moving`: a film that becomes a moving WebP.
pub fn args(o: &Opts, caps: &Caps, moving: bool) -> Result<Vec<String>, Problem> {
    let q = o.within("quality", 1.0, 100.0)?;
    let forever = o.get("loop") == "always";
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let has = |of: &[&'static str]| caps.first(of).ok_or(Problem::Encoder);
    Ok(match o.get("out") {
        "gif" => list(&["-c:v", "gif", "-loop", if forever { "0" } else { "-1" }]),
        "jpg" => {
            let q = q.unwrap_or(88.0);
            list(&["-c:v", "mjpeg", "-q:v", &number((2.0 + (100.0 - q) * 29.0 / 99.0).round()), "-pix_fmt", if q >= 95.0 { "yuvj444p" } else { "yuvj420p" }])
        }
        "png" => list(&["-c:v", "png", "-pred", "mixed"]),
        "webp" => {
            let mut v = list(&["-c:v", has(if moving { &["libwebp_anim", "libwebp"] } else { &["libwebp"] })?]);
            v.extend(if q == Some(100.0) { list(&["-lossless", "1"]) } else { list(&["-quality", &number(q.unwrap_or(80.0))]) });
            if moving {
                v.extend(list(&["-loop", if forever { "0" } else { "1" }]));
            }
            v
        }
        "avif" => {
            let crf = number(((100.0 - q.unwrap_or(65.0)) * 0.63).round());
            let mut v = list(&["-c:v", has(&["libaom-av1", "libsvtav1"])?, "-crf", &crf]);
            if v[1] == "libaom-av1" {
                v.extend(list(&["-b:v", "0", "-still-picture", "1", "-cpu-used", "6"]));
            }
            v.extend(list(&["-pix_fmt", "yuv420p"]));
            v
        }
        "bmp" => list(&["-c:v", "bmp", "-pix_fmt", "bgr24"]),
        _ => list(&["-c:v", "tiff", "-compression_algo", "lzw"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_goes_the_right_way() {
        let a = |out: &str, q: &str| args(&Opts::default().with(&[("out", out), ("quality", q)]), &Caps::default(), false).map(|v| v.join(" "));
        assert_eq!(a("jpg", "100"), Ok("-c:v mjpeg -q:v 2 -pix_fmt yuvj444p".into()));
        assert_eq!(a("jpg", "1"), Ok("-c:v mjpeg -q:v 31 -pix_fmt yuvj420p".into()));
        assert_eq!(a("webp", "100"), Ok("-c:v libwebp -lossless 1".into()));
        assert_eq!(a("jpg", "0"), Err(Problem::Field("quality")));
    }
}

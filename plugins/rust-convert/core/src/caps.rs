//! What this FFmpeg can write: `ffmpeg -hide_banner -encoders`.
use std::collections::HashSet;

/// The encoders by name. Hardware ones are listed even without the hardware: the program tries them once (`test`).
#[derive(Clone, Default, Debug)]
pub struct Caps(HashSet<String>);

pub const HARDWARE: [(&str, &str); 3] = [("nvidia", "nvenc"), ("intel", "qsv"), ("amd", "amf")];

impl Caps {
    pub fn parse(text: &str) -> Caps {
        // " V....D libx264              libx264 H.264 ..."
        let line = |l: &str| {
            let mut w = l.split_whitespace();
            let (flags, name) = (w.next()?, w.next()?);
            (flags.len() == 6 && matches!(flags.as_bytes()[0], b'V' | b'A' | b'S') && name != "=").then(|| name.to_string())
        };
        Caps(text.lines().filter_map(line).collect())
    }

    /// Nothing is known yet: everything counts as there.
    pub fn has(&self, encoder: &str) -> bool {
        self.0.is_empty() || self.0.contains(encoder)
    }

    pub fn first(&self, of: &[&'static str]) -> Option<&'static str> {
        of.iter().copied().find(|e| self.has(e))
    }

    pub fn remove(&mut self, encoder: &str) {
        self.0.remove(encoder);
    }

    /// The encoders of graphics cards in the list.
    pub fn hardware(&self) -> Vec<String> {
        let mut v: Vec<String> = self.0.iter().filter(|e| HARDWARE.iter().any(|h| e.ends_with(&format!("_{}", h.1)))).cloned().collect();
        v.sort();
        v
    }
}

/// Encodes a few black pictures into nothing: fails at once without the hardware.
pub fn test(encoder: &str) -> Vec<String> {
    let v = ["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=black:s=640x360:r=25", "-frames:v", "5", "-pix_fmt", "nv12", "-c:v", encoder, "-f", "null", "-"];
    v.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let c = Caps::parse("Encoders:\n V..... = Video\n A..... = Audio\n ------\n V....D libx264              libx264 H.264\n V....D h264_nvenc           NVIDIA\n A....D aac                  AAC\n");
        assert!(c.has("libx264") && c.has("aac") && !c.has("libx265") && !c.has("="));
        assert_eq!(c.hardware(), ["h264_nvenc"]);
        assert_eq!(c.first(&["libfdk_aac", "aac"]), Some("aac"));
        assert!(Caps::default().has("anything"));
    }
}

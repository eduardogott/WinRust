//! Motion photos (Google, Samsung, Xiaomi): a short video is kept in the same file, behind the JPEG's end or among the boxes
//! of a HEIC. What the XMP announces is not trusted: only a video that is really there counts, and can be lost.
use super::{heif, jpeg};

/// The MP4 starts here: a small `ftyp` box, followed by boxes of which one is the movie or its data.
fn starts_video(d: &[u8], at: usize) -> bool {
    let size = |i: usize| d.get(i..i.checked_add(4)?).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let Some(first) = size(at).filter(|n| (12..=256).contains(n) && n % 4 == 0) else { return false };
    let mut i = at + first;
    for _ in 0..8 {
        let (Some(len), Some(kind)) = (size(i), d.get(i.saturating_add(4)..i.saturating_add(8))) else { return false };
        // 0: to the end; 1: the length follows, in 8 bytes
        if len == 1 || len == 0 {
            return matches!(kind, b"moov" | b"mdat");
        }
        if len < 8 || len > d.len() - i {
            return false;
        }
        match kind {
            b"moov" | b"mdat" => return true,
            b"free" | b"skip" | b"wide" | b"uuid" => i += len,
            _ => return false,
        }
    }
    false
}

/// Where the first video at or after `from` starts.
pub(crate) fn after(d: &[u8], from: usize) -> Option<usize> {
    let rest = d.get(from..)?;
    rest.windows(4).enumerate().filter(|(_, w)| *w == b"ftyp").filter_map(|(p, _)| (from + p).checked_sub(4)).find(|&at| at >= from && starts_video(d, at))
}

/// Where the video of a motion photo starts. None: this is no motion photo.
pub(crate) fn video(d: &[u8]) -> Option<usize> {
    let from = if d.starts_with(&[0xFF, 0xD8]) {
        jpeg::read(d)?.end
    } else if d.get(4..8) == Some(b"ftyp") {
        heif::boxes(d, 0..d.len()).first()?.1.end // the file's own first box
    } else {
        return None;
    };
    after(d, from)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meta::Meta;

    pub(crate) fn boxed(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        [&(data.len() as u32 + 8).to_be_bytes()[..], kind, data].concat()
    }

    fn mp4() -> Vec<u8> {
        [boxed(b"ftyp", b"mp42\0\0\0\0mp42"), boxed(b"moov", b"")].concat()
    }

    #[test]
    fn a_video_behind_the_picture_is_found() {
        let still = jpeg::tests::sample(&Meta::default());
        assert_eq!(video(&[&still[..], &mp4()].concat()), Some(still.len()));
        // Samsung writes a marker before it, and pictures of the same kind may stand between
        assert!(video(&[&still[..], &still, b"MotionPhoto_Data", &mp4(), b"SEFT"].concat()).is_some());
        let heic = [boxed(b"ftyp", b"heic\0\0\0\0mif1"), boxed(b"mdat", b"pixels"), boxed(b"mpvd", &mp4())].concat();
        assert!(video(&heic).is_some());
    }

    #[test]
    fn ordinary_files_are_no_motion_photos() {
        let still = jpeg::tests::sample(&Meta::default());
        assert_eq!(video(&still), None);
        for tail in [&b"ftyp"[..], b"MotionPhoto_Data", b"\0\0\0\x18ftypmp42 GPS", b"some text about ftyp and moov", &boxed(b"ftyp", b"mp42\0\0\0\0mp42")] {
            assert_eq!(video(&[&still[..], tail].concat()), None, "{tail:?}");
        }
        assert_eq!(video(&[boxed(b"ftyp", b"heic\0\0\0\0mif1"), boxed(b"meta", &[0; 4]), boxed(b"mdat", b"x")].concat()), None);
        assert_eq!(video(&mp4()[..3]), None);
        let whole = [&still[..], &mp4()].concat();
        for n in 0..whole.len() {
            video(&whole[..n]);
        }
    }
}

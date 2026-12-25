//! The pictures of an MP4 file, one after the other, through Media Foundation's source reader.
use super::*;
use windows::Win32::Media::MediaFoundation::*;

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

pub(super) struct Source {
    reader: IMFSourceReader,
    pub(super) size: (usize, usize),
    whole: (usize, usize), // with what the coder added on the right and below to get even blocks
    length: i64, // 100 ns, 0 when the file does not say
}

impl Source {
    pub(super) unsafe fn open(mf: &mp4::Mf, path: &Path) -> windows::core::Result<Self> {
        let reader = mf.open(path)?;
        // the sound stays unread: a stream that is on but never asked would be kept in memory
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(VIDEO, true)?;
        reader.SetCurrentMediaType(VIDEO, None, &mf.kind(&MFMediaType_Video, &MFVideoFormat_RGB32)?)?;
        let kind = reader.GetCurrentMediaType(VIDEO)?;
        let wh = kind.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let whole = ((wh >> 32) as usize, wh as u32 as usize);
        let size = visible(&kind).or_else(|| visible(&reader.GetNativeMediaType(VIDEO, 0).ok()?)).map_or(whole, |v| (v.0.min(whole.0), v.1.min(whole.1)));
        let length = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).ok().and_then(|v| u64::try_from(&v).ok());
        if size.0 == 0 || size.1 == 0 {
            return Err(MF_E_INVALIDMEDIATYPE.into());
        }
        Ok(Self { reader, size, whole, length: length.unwrap_or(0) as i64 })
    }

    /// How far time `at` is in the film, in percent.
    pub(super) fn percent(&self, at: i64) -> i64 {
        if self.length > 0 { (at.max(0).saturating_mul(100) / self.length).min(100) } else { -1 }
    }

    /// The next picture and its time (100 ns), None behind the last one.
    pub(super) unsafe fn next(&self) -> windows::core::Result<Option<(i64, IMFSample)>> {
        loop {
            let (mut flags, mut time, mut sample) = (0u32, 0i64, None);
            self.reader.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))?;
            if let Some(s) = sample {
                return Ok(Some((time, s)));
            }
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(MF_E_INVALID_STREAM_DATA.into()); // not the end: half a film must not pass for a whole one
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
        }
    }

    /// Hands `f` the BGRX rows of a picture and the bytes from one row to the next.
    pub(super) unsafe fn pixels<R>(&self, sample: &IMFSample, f: impl FnOnce(&[u8], usize) -> Result<R, String>) -> Result<R, String> {
        let buffer = sample.ConvertToContiguousBuffer().map_err(say)?;
        let (mut p, mut n) = (null_mut(), 0);
        buffer.Lock(&mut p, None, Some(&mut n)).map_err(say)?;
        let result = match shrink::stride(n as usize, self.whole.0, self.whole.1) {
            Some(stride) => f(std::slice::from_raw_parts(p, n as usize), stride),
            None => Err(format!("{} x {}: {n}", self.whole.0, self.whole.1)),
        };
        let _ = buffer.Unlock();
        result
    }
}

/// The part of a coded picture that is meant to be seen, when the type says so and it starts at the corner.
unsafe fn visible(kind: &IMFMediaType) -> Option<(usize, usize)> {
    let mut area = MFVideoArea::default();
    let bytes = std::slice::from_raw_parts_mut(&mut area as *mut _ as *mut u8, size_of::<MFVideoArea>());
    kind.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, bytes, None).ok()?;
    let at_corner = area.OffsetX.value == 0 && area.OffsetY.value == 0;
    (at_corner && area.Area.cx > 0 && area.Area.cy > 0).then_some((area.Area.cx as usize, area.Area.cy as usize))
}

/// Media Foundation's errors have no text in the system: the number says at least what to look up.
pub(super) fn say(e: windows::core::Error) -> String {
    format!("{} (0x{:08X})", e.message(), e.code().0).trim_start().to_string()
}

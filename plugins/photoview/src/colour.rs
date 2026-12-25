//! The colour profile inside a picture file.
use windows::{Win32::Graphics::Imaging::*, core::*};

/// What a frame says about its colours: profiles, or the number of an EXIF colour space.
pub(crate) fn contexts(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> Vec<IWICColorContext> {
    unsafe {
        // asked for the counts as documented, with null: an empty slice is not a null pointer
        let mut n = 0;
        if (frame.vtable().GetColorContexts)(frame.as_raw(), 0, std::ptr::null_mut(), &mut n).is_err() {
            return Vec::new();
        }
        let mut list: Vec<Option<IWICColorContext>> = (0..n.min(8)).map(|_| f.CreateColorContext().ok()).collect();
        if list.is_empty() || list.contains(&None) || frame.GetColorContexts(&mut list, &mut n).is_err() {
            return Vec::new();
        }
        list.into_iter().flatten().collect()
    }
}

/// The ICC profile; None for the number of a colour space.
pub(crate) fn profile(c: &IWICColorContext) -> Option<Vec<u8>> {
    unsafe {
        if c.GetType().ok()? != WICColorContextProfile {
            return None;
        }
        let mut len = 0;
        let _ = (c.vtable().GetProfileBytes)(c.as_raw(), 0, std::ptr::null_mut(), &mut len);
        let mut b = vec![0; len.min(16 << 20) as usize];
        c.GetProfileBytes(&mut b, &mut len).ok()?;
        Some(b)
    }
}

/// The profile of a picture that is stored in red, green and blue. Pixels of any other kind (CMYK, grey) were converted
/// when they were read: their profile would be wrong for them now.
pub(crate) fn rgb_profile(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> Option<Vec<u8>> {
    contexts(f, frame).iter().filter_map(profile).find(|p| p.get(16..20) == Some(b"RGB "))
}

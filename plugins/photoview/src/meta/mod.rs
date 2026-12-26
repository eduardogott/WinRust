//! What files carry beside the picture: EXIF, XMP and IPTC, found in the bytes of each format and added to a file that was
//! just written. No Windows calls: the codecs differ in what they give, and most have no way to write it.
pub(crate) mod exif;
pub(crate) mod heif;
pub(crate) mod iptc;
pub(crate) mod jpeg;
pub(crate) mod location;
pub(crate) mod motion;
pub(crate) mod png;
pub(crate) mod riff;
pub(crate) mod tiff;
pub(crate) mod xmp;

#[derive(Default, Clone, PartialEq, Debug)]
pub(crate) struct Meta {
    pub(crate) exif: Option<Vec<u8>>, // the TIFF structure
    pub(crate) xmp: Option<Vec<u8>>,
    pub(crate) iptc: Option<Vec<u8>>, // the IIM records
}

impl Meta {
    /// Of page `page` of a TIFF.
    pub(crate) fn read(d: &[u8], page: u32) -> Meta {
        if d.starts_with(&[0xFF, 0xD8]) {
            jpeg::meta(d)
        } else if d.starts_with(png::SIGNATURE) {
            png::meta(d)
        } else if d.starts_with(b"RIFF") {
            riff::meta(d)
        } else if exif::order(d).is_some() {
            tiff::meta(d, page as usize)
        } else if d.get(4..8) == Some(b"ftyp") {
            heif::meta(d)
        } else {
            Meta::default()
        }
    }

    /// For the changed picture of `w` x `h`; what cannot be read is dropped.
    pub(crate) fn tidy(self, w: u32, h: u32) -> Meta {
        Meta { exif: self.exif.and_then(|e| exif::tidy(e, w, h)), xmp: self.xmp.and_then(xmp::tidy), iptc: self.iptc }
    }
}

//! The ICC profile "sRGB IEC61966-2-1 black scaled", Copyright International
//! Color Consortium, 2009 (https://www.color.org), unchanged but compressed
//! with zlib, as PDFjet embeds it in every PDF/A document, used under the
//! ICC's terms for its profiles.

pub fn icc_profile() -> &'static [u8] {
    include_bytes!("icc_profile.bin")
}

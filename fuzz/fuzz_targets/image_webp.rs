#![no_main]

//! The bytes as a WebP image: the size read from its header is that of its
//! pixels, and it has a color, and an alpha or none, for each of them.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if !pdfjet::webp::is_webp(data) {
        return;
    }
    let size = pdfjet::webp::size_of(data);
    // An image of a few bytes can be of 50 million pixels, which take a second
    if size.as_ref().is_ok_and(|(w, h)| w * h > 1 << 20) {
        return;
    }
    match pdfjet::image::read_image(data) {
        Ok(image) => {
            let (w, h) = (image.pixel_width as usize, image.pixel_height as usize);
            assert_eq!(size, Ok((w, h)));
            let length = |deflated: &[u8]| {
                pdfjet::inflate::zlib_inflate(deflated, 1 << 28, &|| "too long".to_string()).ok().unwrap().len()
            };
            assert_eq!(length(&image.stream), 3 * w * h);
            if let Some(alpha) = &image.alpha {
                assert_eq!(length(alpha), w * h);
            }
        }
        Err(refusal) => {
            if let Err(of_size) = size {
                assert_eq!(of_size, refusal);
            }
        }
    }
});

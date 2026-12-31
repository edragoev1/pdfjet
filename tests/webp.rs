//! WebPs read (src/webp.rs), as PDFjet for Go, Java, C# and Swift tests them:
//! the files of tests/testdata/webp, and expected.txt there: the name, the width
//! and the height of each, and the CRC-32 of its colors and of its alpha, or -
//! for an opaque one.

use pdfjet::image::{ImageData, read_image};
use std::io::Read;

const END: &str = "Unexpected end of the WebP stream.";

/// The small files, of which every start and every change of a byte is read
const SMALL: [&str; 8] = [
    "animation-lossless", "animation-lossy", "lossless-four", "lossless-ten", "lossless-two", "lossy-low",
    "lossy-sharp", "metadata",
];

fn webp(name: &str) -> Vec<u8> {
    std::fs::read(format!("tests/testdata/webp/{name}.webp")).unwrap()
}

/// The CRC-32 of the bytes that are compressed
fn crc(deflated: &[u8]) -> String {
    let mut data = Vec::new();
    flate2::read::ZlibDecoder::new(deflated).read_to_end(&mut data).unwrap();
    let mut crc = flate2::Crc::new();
    crc.update(&data);
    format!("{:x}", crc.sum())
}

/// The line of expected.txt for the image, or its error
fn line(name: &str, data: &[u8]) -> String {
    let line = |image: ImageData| {
        let alpha = image.alpha.as_ref().map_or("-".into(), |alpha| crc(alpha));
        format!("{name}.webp {} {} {} {alpha}", image.pixel_width, image.pixel_height, crc(&image.stream))
    };
    read_image(data).map_or_else(|error| error, line)
}

#[test]
fn the_pixels_are_those_expected() {
    let expected = std::fs::read_to_string("tests/testdata/webp/expected.txt").unwrap();
    assert_eq!(expected.lines().count(), 21);
    for expected in expected.lines() {
        let name = expected.split('.').next().unwrap();
        assert_eq!(line(name, &webp(name)), expected);
    }
}

#[test]
fn one_cut_short_is_refused() {
    for name in SMALL {
        let data = webp(name);
        let whole = line(name, &data);
        for length in 12..data.len() {
            // Whole without what comes after the image; one cut between two chunks has no image
            let got = line(name, &data[..length]);
            let no_image = got.ends_with("has no image.") || got.ends_with("has no frame.");
            assert!(got == whole || got == END || no_image, "{length} bytes of {name}: {got}");
        }
        assert_ne!(line(name, &data[..data.len() / 2]), whole);
    }
}

#[test]
fn one_damaged_is_read_or_refused() {
    for name in SMALL {
        let data = webp(name);
        for i in 12..data.len() {
            for change in [0xFF, 0x10, 0x01] {
                let mut damaged = data.clone();
                damaged[i] ^= change;
                // One made large is not decoded, as that of a few bytes can be of 256 MB
                if pdfjet::webp::size_of(&damaged).map_or(true, |(w, h)| w * h < 1 << 20) {
                    line(name, &damaged);
                }
            }
        }
    }
}

#[test]
fn what_is_not_read_is_refused_with_a_message() {
    let canvas = |width: u32, height: u32| {
        let mut data = webp("metadata");
        data[24..27].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
        data[27..30].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
        data
    };
    for (data, message) in [
        (&canvas(16384, 16384)[..], "The WebP image is larger than 268435456 bytes."),
        (&canvas(38, 21), "The WebP image is not of the size of its header."),
        (b"RIFF    WEBPABCD\x04\0\0\0abcd", "The WebP file does not start with its image."),
        (b"GIF89a and the rest of it, which is not read", "The image is not a PNG, a JPEG, a BMP or a WebP."),
    ] {
        assert_eq!(line("", data), message);
    }
}

#![no_main]

//! The bytes as the image of a document of one image; the seeds are JPEG images.

mod common;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| common::write_image(data));

//! One PNG read, whole or a row at a time, for its peak memory under
//! /usr/bin/time: cargo run --release --example png_memory <file> [low]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let low = args.get(2).is_some_and(|a| a == "low");
    let t = std::time::Instant::now();
    let image = pdfjet::image::read_image_with(&data, low).unwrap();
    eprintln!(
        "{} ms, samples {} bytes, alpha {:?} bytes",
        t.elapsed().as_millis(),
        image.stream.len(),
        image.alpha.as_ref().map(|a| a.len())
    );
}

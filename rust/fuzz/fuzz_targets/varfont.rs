#![no_main]

//! The bytes as a variable font, a .ttf of gvar or a .otf of CFF2, read by
//! VariableFont::new, and its instances at the least, the default and the
//! greatest values of its axes made, as the Go port's FuzzInstanceFont and
//! FuzzInstanceCFF2Font do. The work of a CFF2 table is limited by its size,
//! so no input takes long.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(font) = pdfjet::varfont::VariableFont::new(data) else {
        return;
    };
    let axes = font.axes();
    for pick in 0..3 {
        let values: Vec<(&str, f32)> = axes
            .iter()
            .map(|a| (a.tag.as_str(), [a.min, a.default, a.max][pick]))
            .collect();
        if let Ok(instance) = font.instance(&values) {
            let _ = pdfjet::otf::OpenTypeFont::new(&instance);
        }
    }
});

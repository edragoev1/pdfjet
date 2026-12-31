//! The bars of a one-dimensional barcode, as pdfjet draws them,
//! for PDFjet's JSON (flow.rs): EAN-13, UPC-A and Code 128. Each is worked
//! out in modules here, the bars and where the digits under them go, and
//! drawn by the flow at the module length it chooses, and by the drawing
//! API's Barcode (draw_api.rs) at the one set.

use crate::font::{Font, FontId, f, runes_of};
use crate::page::{PageRef, color_to_rgb};

/// The kinds of PDFjet's JSON
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Ean13,
    UpcA,
    Code128,
}

/// Where a piece of the text under the bars goes, in modules from the
/// first bar: centered between two places, or ended a space before a place
/// (left of the bars), or begun a space after one (right of them)
pub enum Place {
    Centered(f64, f64),
    EndsAt(f64),
    StartsAt(f64),
}

pub struct Linear {
    /// Each bar: its first module, its width in modules, and whether it is
    /// long, reaching down among the digits (the guards of EAN-13 and UPC-A)
    pub bars: Vec<(u32, u32, bool)>,
    /// The modules from the first bar to the end of the last
    pub modules: u32,
    /// The quiet zones a scanner needs, in modules, left and right
    pub quiet: (u32, u32),
    /// The text under the bars, as people read it
    pub text: Vec<(String, Place)>,
}

/// How far the long bars reach below the others, in modules (GS1)
pub const LONG_BARS: f64 = 5.0;
/// The height of the bars, in modules: the default bar height factor
pub const BAR_HEIGHT: f64 = 50.0;

/// The size of the digits under the bars at the module length: 10 points
/// at 0.75; for EAN-13 and UPC-A, no larger than each group fits between
/// its guards, a module of room on each side, as GS1 prints them
pub fn digits_size(kind: Kind, code: &Linear, module: f64, font: &Font) -> f64 {
    let mut size = f(module * f(40.0 / 3.0));
    if kind != Kind::Code128 {
        for (piece, place) in &code.text {
            if let Place::Centered(a, b) = place {
                let one = font.string_width(1.0, &runes_of(piece));
                size = size.min(f(f(f(*b - *a - 2.0) * module) / one));
            }
        }
    }
    size
}

/// The height of the barcode: its bars, h tall, the long ones longer, and
/// the digits under them in the font at the size, if any
pub fn linear_height(code: &Linear, module: f64, h: f64, digits: Option<(&Font, f64)>) -> f64 {
    let long = f(h + f(module * LONG_BARS));
    let bars = if code.bars.iter().any(|b| b.2) { long } else { h };
    match digits {
        Some((font, size)) => f(f(h + font.get_body_height(size)) + font.get_descent(size)).max(bars),
        None => bars,
    }
}

/// Draws the barcode, its first bar at x and its top at y, the bars h tall,
/// in the color, with the digits under them in the font at the size, if
/// any: one Figure of the alt, bars and digits. Returns the left and the
/// right of what it drew, the digits beside the bars included
#[allow(clippy::too_many_arguments)]
pub fn draw_linear(
    p: &mut PageRef,
    code: &Linear,
    x: f64,
    y: f64,
    module: f64,
    h: f64,
    digits: Option<(FontId, f64)>,
    color: i64,
    alt: &str,
) -> (f64, f64) {
    let long = f(h + f(module * LONG_BARS));
    let height = linear_height(code, module, h, digits.map(|(font, size)| (&p.fonts[font], size)));
    p.add_bdc("Figure", "", "", alt);
    p.save_graphics_state();
    p.set_brush_color(color);
    for (at, w, is_long) in &code.bars {
        p.fill_rect(f(x + f(*at as f64 * module)), y, f(*w as f64 * module), if *is_long { long } else { h });
    }
    p.restore_graphics_state();
    let (mut left, mut right) = (x, f(x + f(code.modules as f64 * module)));
    if let Some((font, size)) = digits {
        let baseline = f(f(y + h) + p.fonts[font].get_body_height(size));
        let space = p.fonts[font].string_width(size, &[0x20]);
        for (piece, place) in &code.text {
            let runes = runes_of(piece);
            let w = p.fonts[font].string_width(size, &runes);
            let tx = match place {
                Place::Centered(a, b) => f(f(x + f(*a * module)) + f(f(f(f(*b - *a) * module) - w) / 2.0)),
                Place::EndsAt(a) => f(f(f(x + f(*a * module)) - space) - w),
                Place::StartsAt(a) => f(f(x + f(*a * module)) + space),
            };
            left = left.min(tx);
            right = right.max(f(tx + w));
            p.draw_string_using_fallback_font(font, font, size, &runes, tx, baseline, color_to_rgb(color));
        }
    }
    p.set_figure_bounding_box(left, y, f(right - left), height);
    p.add_emc();
    (left, right)
}

/// The bars and the text of the barcode, or why it cannot be one
pub fn linear(kind: Kind, text: &str) -> Result<Linear, String> {
    match kind {
        Kind::Ean13 => ean_upc(text, 13),
        Kind::UpcA => ean_upc(text, 12),
        Kind::Code128 => code128(text),
    }
}

/// The widths of the space, bar, space and bar of each digit, of the L
/// code; the G code is each reversed, and the R code is the L code with
/// bars for spaces
const L_CODE: [&str; 10] = ["3211", "2221", "2122", "1411", "1132", "1231", "1114", "1312", "1213", "3112"];
/// Which of the six digits of the left half of an EAN-13 are of the L code
/// and which of the G code, by its first digit, which no bars draw
const LG_MAP: [&str; 10] =
    ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];

/// The check digit of a GTIN of its digits but the last: from the right,
/// the digits weighed 3, 1, 3, 1...
fn check_digit(digits: &[u8]) -> u8 {
    let mut sum = 0u32;
    for (i, d) in digits.iter().rev().enumerate() {
        sum += (*d as u32) * if i % 2 == 0 { 3 } else { 1 };
    }
    ((10 - sum % 10) % 10) as u8
}

/// EAN-13 (n 13) or UPC-A (n 12): its digits without the check digit, which
/// is added, or with it, which is checked
fn ean_upc(text: &str, n: usize) -> Result<Linear, String> {
    let name = if n == 13 { "EAN-13" } else { "UPC-A" };
    if !text.bytes().all(|b| b.is_ascii_digit()) || (text.len() != n && text.len() != n - 1) {
        return Err(format!("an {name} barcode is {} digits, or {n} with its check digit", n - 1));
    }
    let mut digits: Vec<u8> = text.bytes().map(|b| b - b'0').collect();
    let check = check_digit(&digits[..n - 1]);
    if digits.len() == n {
        if digits[n - 1] != check {
            return Err(format!("the check digit of {text} is {check}, not {}", digits[n - 1]));
        }
    } else {
        digits.push(check);
    }
    // UPC-A is an EAN-13 of a first digit 0 not drawn: its 12 digits are
    // the bars, its first and last digits printed outside them
    let bar_digits: Vec<u8> = if n == 13 { digits[1..].to_vec() } else { digits.clone() };
    let lg = if n == 13 { LG_MAP[digits[0] as usize].as_bytes() } else { b"LLLLLL" };
    let mut bars = Vec::new();
    let mut at = 0u32;
    let guard = |bars: &mut Vec<(u32, u32, bool)>, at: &mut u32, pattern: &[u8]| {
        for (i, b) in pattern.iter().enumerate() {
            if *b == b'1' {
                bars.push((*at + i as u32, 1, true));
            }
        }
        *at += pattern.len() as u32;
    };
    guard(&mut bars, &mut at, b"101");
    for (i, d) in bar_digits.iter().enumerate() {
        if i == 6 {
            guard(&mut bars, &mut at, b"01010");
        }
        let l = L_CODE[*d as usize].as_bytes();
        let widths: Vec<u32> = if i < 6 && lg[i] == b'G' {
            l.iter().rev().map(|w| (w - b'0') as u32).collect()
        } else {
            l.iter().map(|w| (w - b'0') as u32).collect()
        };
        // Left half: space, bar, space, bar; right half: bar, space...
        let bar_first = i >= 6;
        // UPC-A's first and last digits have long bars, as its guards
        let long = n == 12 && (i == 0 || i == 11);
        for (j, w) in widths.iter().enumerate() {
            if (j % 2 == 0) == bar_first {
                bars.push((at, *w, long));
            }
            at += w;
        }
    }
    guard(&mut bars, &mut at, b"101");
    let s = |r: std::ops::Range<usize>| digits[r].iter().map(|d| (b'0' + d) as char).collect::<String>();
    let text = if n == 13 {
        vec![
            (s(0..1), Place::EndsAt(0.0)),
            (s(1..7), Place::Centered(3.0, 45.0)),
            (s(7..13), Place::Centered(50.0, 92.0)),
        ]
    } else {
        vec![
            (s(0..1), Place::EndsAt(0.0)),
            (s(1..6), Place::Centered(10.0, 45.0)),
            (s(6..11), Place::Centered(50.0, 85.0)),
            (s(11..12), Place::StartsAt(95.0)),
        ]
    };
    let quiet = if n == 13 { (11, 7) } else { (9, 9) };
    Ok(Linear { bars, modules: at, quiet, text })
}

/// The bars and spaces of each symbol of Code 128, by its value
const CODE128: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213", "221312",
    "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132", "221231", "213212",
    "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211", "212123", "212321", "232121",
    "111323", "131123", "131321", "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331",
    "132131", "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131", "311123",
    "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111", "111224", "111422", "121124",
    "121421", "141122", "141221", "112214", "112412", "122114", "122411", "142112", "142211", "241211", "221114",
    "413111", "241112", "134111", "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112",
    "421211", "212141", "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311",
    "113141", "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];
const SHIFT: u32 = 98;
const CODE_C: u32 = 99;
const CODE_B: u32 = 100;
const FNC4: u32 = 100;
const START_A: u32 = 103;
const START_B: u32 = 104;
const START_C: u32 = 105;
const STOP: u32 = 106;

/// The start and the codewords of the text, encoded in Code 128: runs of
/// four digits or more in code set C, two to a codeword, the rest in code
/// set B; a character below 32 after SHIFT, one from 128 after FNC 4
fn code128_encode(items: &[u32]) -> (u32, Vec<u32>) {
    // The length of the run of digits from each place, worked out once from
    // the end (each place scanning its run took time that grew with the
    // square of a long run: 1M digits about 2 minutes)
    let mut run = vec![0usize; items.len() + 1];
    for i in (0..items.len()).rev() {
        if (b'0' as u32..=b'9' as u32).contains(&items[i]) {
            run[i] = run[i + 1] + 1;
        }
    }
    let digits = |i: usize| run[i];
    let mut in_c = digits(0) >= 4 || (digits(0) == 2 && items.len() == 2);
    let start = if in_c { START_C } else { START_B };
    let mut list = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let c = items[i];
        if in_c && digits(i) >= 2 {
            list.push(10 * (c - b'0' as u32) + (items[i + 1] - b'0' as u32));
            i += 2;
        } else if in_c {
            list.push(CODE_B);
            in_c = false;
        } else if digits(i) >= 4 && digits(i) % 2 == 0 {
            list.push(CODE_C);
            in_c = true;
        } else if c < 32 {
            list.extend([SHIFT, c + 64]);
            i += 1;
        } else if c < 128 {
            list.push(c - 32);
            i += 1;
        } else if c < 160 {
            list.extend([FNC4, SHIFT, c - 128 + 64]);
            i += 1;
        } else {
            list.extend([FNC4, c - 160]);
            i += 1;
        }
    }
    (start, list)
}

fn code128(text: &str) -> Result<Linear, String> {
    if text.is_empty() {
        return Err("a Code 128 barcode needs its text".into());
    }
    let items: Vec<u32> = text.chars().map(|c| c as u32).collect();
    if let Some(c) = text.chars().find(|c| *c as u32 > 255) {
        return Err(format!("a Code 128 barcode holds the characters up to U+00FF, not \"{c}\""));
    }
    let (start, list) = code128_encode(&items);
    if list.len() > 48 {
        return Err("a Code 128 barcode holds at most 48 codewords (a character below 32 or from 160 takes two, from 128 to 159 three)".into());
    }
    let mut check = start;
    for (i, c) in list.iter().enumerate() {
        check += c * (i as u32 + 1);
    }
    let symbols: Vec<u32> = std::iter::once(start).chain(list.iter().copied()).chain([check % START_A, STOP]).collect();
    let mut bars = Vec::new();
    let mut at = 0u32;
    for s in symbols {
        for (i, w) in CODE128[s as usize].bytes().enumerate() {
            let w = (w - b'0') as u32;
            if i % 2 == 0 {
                bars.push((at, w, false));
            }
            at += w;
        }
    }
    let modules = at;
    Ok(Linear { bars, modules, quiet: (10, 10), text: vec![(text.to_string(), Place::Centered(0.0, modules as f64))] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(l: &Linear) -> String {
        let mut s = vec![b'0'; l.modules as usize];
        for (at, w, _) in &l.bars {
            for i in *at..at + w {
                s[i as usize] = b'1';
            }
        }
        String::from_utf8(s).unwrap()
    }

    #[test]
    fn ean13_check_digit_and_bars() {
        // 400638133393 1: the check digit worked out, and given
        let a = linear(Kind::Ean13, "400638133393").unwrap();
        let b = linear(Kind::Ean13, "4006381333931").unwrap();
        assert_eq!(pattern(&a), pattern(&b));
        assert_eq!(a.modules, 95);
        assert!(linear(Kind::Ean13, "4006381333932").is_err());
        // The start guard, then 0 in the L code (first digit 4: LGLLGG)
        assert!(pattern(&a).starts_with("101"));
        assert_eq!(&pattern(&a)[3..10], "0001101");
    }

    #[test]
    fn upca_bars() {
        // 036000291452: the check digit 2
        let a = linear(Kind::UpcA, "03600029145").unwrap();
        assert_eq!(a.modules, 95);
        assert!(linear(Kind::UpcA, "036000291452").is_ok());
        assert!(linear(Kind::UpcA, "036000291453").is_err());
    }

    #[test]
    fn code128_sets() {
        // Digits in code set C, two to a codeword
        assert_eq!(code128_encode(&"1234".chars().map(|c| c as u32).collect::<Vec<_>>()), (START_C, vec![12, 34]));
        assert_eq!(code128_encode(&"AB".chars().map(|c| c as u32).collect::<Vec<_>>()), (START_B, vec![33, 34]));
        let l = linear(Kind::Code128, "PDFjet").unwrap();
        // Start B, 6 characters, the check, the stop: 11 modules each, 13 the stop
        assert_eq!(l.modules, 11 * 8 + 13);
        assert!(linear(Kind::Code128, "").is_err());
        assert!(linear(Kind::Code128, "日本").is_err());
    }
}

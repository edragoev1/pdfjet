//! Right to left text, laid out: the Unicode
//! Bidirectional Algorithm for a right to left line with left to right text
//! nested in it one level deep (W1 to W7, N0 to N2, I2), the Arabic letters
//! shaped to their contextual forms and the lam-alef ligatures, and the
//! brackets of right to left text mirrored, each after a right-to-left mark
//! that Page leaves undrawn and turns into the bracket's actual text. The
//! text is its characters, code points, each keeping the index it came
//! from, counted in characters, not bytes.

use crate::font::FORMS;
use unicode_general_category::{GeneralCategory, get_general_category};

const L: u8 = 0; // Left to right
const R: u8 = 1; // Right to left
const AL: u8 = 2; // Arabic letter
const EN: u8 = 3; // European number
const AN: u8 = 4; // Arabic number
const ES: u8 = 5; // European number separator
const ET: u8 = 6; // European number terminator
const CS: u8 = 7; // Common number separator
const NSM: u8 = 8; // Nonspacing mark
const ON: u8 = 9; // Other neutral

fn category(ch: u32) -> Option<GeneralCategory> {
    char::from_u32(ch).map(get_general_category)
}

/// isRightToLeftBlock: the blocks of the scripts written from right to left
/// whose letters are of the type R
pub fn is_right_to_left_block(ch: u32) -> bool {
    (0x0590..=0x05FF).contains(&ch)
        || (0x07C0..=0x085F).contains(&ch)
        || (0xFB1D..=0xFB4F).contains(&ch)
        || (0x10800..=0x10FFF).contains(&ch)
        || (0x1E800..=0x1EFFF).contains(&ch)
}

/// isArabicBlock: those of the type AL
pub fn is_arabic_block(ch: u32) -> bool {
    (0x0600..=0x07BF).contains(&ch)
        || (0x0860..=0x08FF).contains(&ch)
        || (0xFB50..=0xFD3D).contains(&ch)
        || (0xFD50..=0xFDCE).contains(&ch)
        || (0xFDF0..=0xFDFC).contains(&ch)
        || (0xFE70..=0xFEFC).contains(&ch)
        || (0x10D00..=0x10D3F).contains(&ch)
        || (0x10EC0..=0x10EFF).contains(&ch)
        || (0x10F30..=0x10F6F).contains(&ch)
        || (0x1EC70..=0x1ECBF).contains(&ch)
        || (0x1ED00..=0x1ED4F).contains(&ch)
        || (0x1EE00..=0x1EEFF).contains(&ch)
}

const DUAL_JOINING: [u32; 36] = [
    0x0628, 0x062A, 0x062B, 0x062C, 0x062D, 0x062E, 0x0633, 0x0634, 0x0635, 0x0636, 0x0637, 0x0638, 0x0639, 0x063A,
    0x063B, 0x063C, 0x063D, 0x063E, 0x063F, 0x0641, 0x0642, 0x0643, 0x0644, 0x0645, 0x0646, 0x0647, 0x064A, 0x0626,
    0x067E, 0x0686, 0x06A9, 0x06AF, 0x06CC, 0x0679, 0x06BE, 0x06C1,
];
const RIGHT_JOINING: [u32; 23] = [
    0x0622, 0x0623, 0x0624, 0x0625, 0x0627, 0x0629, 0x062F, 0x0630, 0x0631, 0x0632, 0x0648, 0x0649, 0x0698, 0x06C0,
    0x0688, 0x0691, 0x06BA, 0x06D2, 0x06D3, 0xFEF5, 0xFEF7, 0xFEF9, 0xFEFB,
];

/// JoinsForward: the Arabic character joins the one after it
fn joins_forward(ch: u32) -> bool {
    ch == 0x0640 || ch == 0x200D || DUAL_JOINING.contains(&ch)
}

/// JoinsBackward: the Arabic character joins the one before it
fn joins_backward(ch: u32) -> bool {
    ch == 0x0640 || joins_forward(ch) || RIGHT_JOINING.contains(&ch)
}

/// One of the letters, or lam-alef ligatures, of the forms table
fn is_arabic_letter(ch: u32) -> bool {
    FORMS.chunks(5).any(|row| row[0] == ch)
}

/// isTransparent: a mark, or a format character, skipped when the joining
/// is found and kept with its letter when the text is reordered; not the
/// zero width non-joiner and joiner
fn is_transparent(ch: u32) -> bool {
    if ch == 0x200C || ch == 0x200D {
        return false;
    }
    matches!(
        category(ch),
        Some(GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark | GeneralCategory::Format)
    )
}

fn is_alpha_numeric(ch: u32) -> bool {
    matches!(
        category(ch),
        Some(
            GeneralCategory::DecimalNumber
                | GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
        )
    )
}

/// A letter: of the Unicode categories Lu, Ll, Lt, Lm and Lo
pub fn is_letter(ch: u32) -> bool {
    matches!(
        category(ch),
        Some(
            GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
        )
    )
}

const MIRRORED: [(u32, u32); 26] = [
    (0x28, 0x29),
    (0x5B, 0x5D),
    (0x7B, 0x7D),
    (0x3C, 0x3E),
    (0xAB, 0xBB),
    (0x2039, 0x203A),
    (0x207D, 0x207E),
    (0x208D, 0x208E),
    (0x2308, 0x2309),
    (0x230A, 0x230B),
    (0x2329, 0x232A),
    (0xFF08, 0xFF09),
    (0xFF1C, 0xFF1E),
    (0xFF3B, 0xFF3D),
    (0xFF5B, 0xFF5D),
    (0xFE59, 0xFE5A),
    (0xFE5B, 0xFE5C),
    (0xFE5D, 0xFE5E),
    (0xFE64, 0xFE65),
    (0x3008, 0x3009),
    (0x300A, 0x300B),
    (0x3010, 0x3011),
    (0x3014, 0x3015),
    (0x3016, 0x3017),
    (0x3018, 0x3019),
    (0x301A, 0x301B),
];

/// mirrored: the mirror image of a mirrored character (BidiMirroring.txt)
fn mirrored(ch: u32) -> Option<u32> {
    MIRRORED.iter().find_map(|&(a, b)| {
        if ch == a {
            Some(b)
        } else if ch == b {
            Some(a)
        } else {
            None
        }
    })
}

/// An opening bracket that pairs with the closing one it mirrors; the
/// angle brackets and quotation marks are not paired
fn is_opening_bracket(ch: u32) -> bool {
    matches!(
        ch,
        0x28 | 0x5B
            | 0x7B
            | 0x207D
            | 0x208D
            | 0x2308
            | 0x230A
            | 0x2329
            | 0x3008
            | 0x300A
            | 0x3010
            | 0x3014
            | 0x3016
            | 0x3018
            | 0x301A
            | 0xFE59
            | 0xFE5B
            | 0xFE5D
            | 0xFF08
            | 0xFF3B
            | 0xFF5B
    )
}

/// bidiType: the bidirectional type of the letters, digits and punctuation
/// of Arabic, Hebrew and Latin text
fn bidi_type(ch: u32) -> u8 {
    let digit = (0x30..=0x39).contains(&ch)
        || matches!(ch, 0xB2 | 0xB3 | 0xB9 | 0x2070)
        || (0x2074..=0x2079).contains(&ch)
        || (0x2080..=0x2089).contains(&ch)
        || (0x06F0..=0x06F9).contains(&ch)
        || (0xFF10..=0xFF19).contains(&ch);
    if ch == 0x200E {
        L
    } else if ch == 0x200F {
        R
    } else if ch == 0x061C {
        AL
    } else if matches!(category(ch), Some(GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark)) {
        NSM
    } else if digit {
        EN
    } else if (0x0660..=0x0669).contains(&ch) || ch == 0x066B || ch == 0x066C {
        AN
    } else if matches!(ch, 0x2B | 0x2D | 0x2212 | 0xFB29) {
        ES
    } else if matches!(ch, 0x2C | 0x2E | 0x2F | 0x3A | 0xA0 | 0x060C) {
        CS
    } else if matches!(ch, 0x23 | 0x25 | 0xB0 | 0xB1 | 0x0609 | 0x060A | 0x066A) || (0x2030..=0x2034).contains(&ch) {
        ET
    } else if is_arabic_block(ch) {
        AL
    } else if is_right_to_left_block(ch) {
        R
    } else if matches!(category(ch), Some(GeneralCategory::CurrencySymbol)) {
        ET
    } else if is_alpha_numeric(ch) {
        L
    } else {
        ON
    }
}

fn fill(types: &mut [u8], start: usize, end: usize, t: u8) {
    types[start..end].iter_mut().for_each(|x| *x = t);
}

/// bidiStrongDirection: L or R for a strong type, numbers counting as R,
/// else ON
fn strong(t: u8) -> u8 {
    match t {
        L => L,
        R | EN | AN => R,
        _ => ON,
    }
}

/// resolveBidiTypes: L for each character of a left to right run, R for
/// the others, of a right to left line without explicit embeddings
fn resolve_types(input: &[u32], around_l: &mut [bool]) -> Vec<u8> {
    let n = input.len();
    let classes: Vec<u8> = input.iter().map(|&c| bidi_type(c)).collect();
    let mut types = classes.clone();
    // W1: a nonspacing mark takes the type of the character before it
    for i in 0..n {
        if types[i] == NSM {
            types[i] = if i == 0 { R } else { types[i - 1] };
        }
    }
    // W2, W3
    let mut last_strong = R;
    for t in types.iter_mut() {
        if *t == AL {
            last_strong = AL;
            *t = R;
        } else if *t == L || *t == R {
            last_strong = *t;
        } else if *t == EN && last_strong == AL {
            *t = AN;
        }
    }
    // W4
    for i in 1..n.saturating_sub(1) {
        let (before, after) = (types[i - 1], types[i + 1]);
        if types[i] == ES && before == EN && after == EN {
            types[i] = EN;
        } else if types[i] == CS && before == after && (before == EN || before == AN) {
            types[i] = before;
        }
    }
    // W5
    let mut start = 0;
    while start < n {
        if types[start] != ET {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < n && types[end] == ET {
            end += 1;
        }
        if (start > 0 && types[start - 1] == EN) || (end < n && types[end] == EN) {
            fill(&mut types, start, end, EN);
        }
        start = end;
    }
    // W6
    for t in types.iter_mut() {
        if *t == ES || *t == ET || *t == CS {
            *t = ON;
        }
    }
    // W7
    last_strong = R;
    for t in types.iter_mut() {
        if *t == L || *t == R {
            last_strong = *t;
        } else if *t == EN && last_strong == L {
            *t = L;
        }
    }
    // N0
    resolve_brackets(input, &classes, &mut types, around_l);
    // N1, N2
    start = 0;
    while start < n {
        if types[start] != ON {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < n && types[end] == ON {
            end += 1;
        }
        let t = if start > 0 && types[start - 1] == L && end < n && types[end] == L { L } else { R };
        fill(&mut types, start, end, t);
        start = end;
    }
    // I2
    for t in types.iter_mut() {
        if *t != R {
            *t = L;
        }
    }
    types
}

/// resolveBidiBrackets: rule N0, the pairs found by BD16
fn resolve_brackets(input: &[u32], classes: &[u8], types: &mut [u8], around_l: &mut [bool]) {
    let n = input.len();
    let mut closing = vec![-1i64; n];
    let mut stack: Vec<usize> = Vec::new();
    for i in 0..n {
        if types[i] != ON {
            continue;
        }
        let ch = input[i];
        if is_opening_bracket(ch) {
            if stack.len() == 63 {
                break;
            }
            stack.push(i);
            continue;
        }
        let Some(m) = mirrored(ch) else { continue };
        if !is_opening_bracket(m) {
            continue;
        }
        for k in (0..stack.len()).rev() {
            if input[stack[k]] == m {
                closing[stack[k]] = i as i64;
                stack.truncate(k);
                break;
            }
        }
    }
    for open in 0..n {
        let close = closing[open];
        if close < 0 {
            continue;
        }
        let close = close as usize;
        let mut direction = ON;
        for &t in &types[open + 1..close] {
            let s = strong(t);
            if s == R {
                direction = R;
                break;
            }
            if s == L {
                direction = L;
            }
        }
        let only_l = direction == L;
        if direction == L {
            direction = R;
            for i in (0..open).rev() {
                let s = strong(types[i]);
                if s != ON {
                    direction = s;
                    break;
                }
            }
        }
        if direction != ON {
            set_bracket_type(classes, types, open, direction);
            set_bracket_type(classes, types, close, direction);
            if only_l && direction == R {
                around_l[open] = true;
                around_l[close] = true;
            }
        }
    }
}

fn set_bracket_type(classes: &[u8], types: &mut [u8], i: usize, t: u8) {
    types[i] = t;
    let mut k = i + 1;
    while k < types.len() && classes[k] == NSM {
        types[k] = t;
        k += 1;
    }
}

/// isExplicitFormatting: LRE, RLE, PDF, LRO, RLO, LRI, RLI, FSI and PDI
fn is_explicit_formatting(ch: u32) -> bool {
    (0x202A..=0x202E).contains(&ch) || (0x2066..=0x2069).contains(&ch)
}

fn lam_alef_ligature(ch: u32) -> u32 {
    match ch {
        0x0622 => 0xFEF5,
        0x0623 => 0xFEF7,
        0x0625 => 0xFEF9,
        0x0627 => 0xFEFB,
        _ => 0,
    }
}

/// ligateLamAlef: each lam followed by an alef, the lam-alef ligature, its
/// origin the lam's
fn ligate_lam_alef(chars: &[u32], origins: &[usize]) -> (Vec<u32>, Vec<usize>) {
    let mut ligated = Vec::with_capacity(chars.len());
    let mut from = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        ligated.push(chars[i]);
        from.push(origins[i]);
        if chars[i] != 0x0644 {
            i += 1;
            continue;
        }
        let mut alef = i + 1;
        while alef < chars.len() && (is_transparent(chars[alef]) || chars[alef] == 0x200D) {
            alef += 1;
        }
        if alef == chars.len() || lam_alef_ligature(chars[alef]) == 0 {
            i += 1;
            continue;
        }
        *ligated.last_mut().unwrap() = lam_alef_ligature(chars[alef]);
        for k in i + 1..alef {
            if chars[k] != 0x200D {
                ligated.push(chars[k]);
                from.push(origins[k]);
            }
        }
        i = alef + 1;
    }
    (ligated, from)
}

/// reorderVisuallyOrigins: the text in visual order, shaped, and the index
/// of the character of the text each came from
pub fn reorder_visually_origins(text: &[u32]) -> (Vec<u32>, Vec<usize>) {
    let mut input = Vec::with_capacity(text.len());
    let mut indexes = Vec::with_capacity(text.len());
    for (i, &ch) in text.iter().enumerate() {
        if !is_explicit_formatting(ch) {
            input.push(ch);
            indexes.push(i);
        }
    }
    let mut around_l = vec![false; input.len()];
    let types = resolve_types(&input, &mut around_l);

    // buf1: the right to left text in logical order and each left to right
    // run reversed, so that reversing buf1 puts both in visual order
    let (mut buf1, mut buf2): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
    let (mut from1, mut from2): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    for j in 0..=input.len() {
        let ch = if j < input.len() { input[j] } else { 0 };
        if j < input.len() && types[j] == L {
            if ch != 0x200E {
                buf2.push(ch);
                from2.push(indexes[j]);
            }
            continue;
        }
        // An RLM or ALM is left out, but still ends the left to right run
        while let Some(c) = buf2.pop() {
            buf1.push(c);
            from1.push(from2.pop().unwrap());
        }
        if j == input.len() || ch == 0x200F || ch == 0x061C {
            continue;
        }
        if let Some(m) = mirrored(ch) {
            if around_l[j] {
                if is_opening_bracket(ch) {
                    buf1.extend([0x200E, m]);
                } else {
                    buf1.extend([m, 0x200E]);
                }
                from1.extend([indexes[j], indexes[j]]);
                continue;
            }
            buf1.extend([m, 0x200F]);
            from1.extend([indexes[j], indexes[j]]);
            continue;
        }
        buf1.push(ch);
        from1.push(indexes[j]);
    }

    // Arabic requires the lam-alef ligature
    let (chars, origins) = ligate_lam_alef(&buf1, &from1);
    let n = chars.len();
    let mut buf3 = Vec::with_capacity(n);
    let mut from3 = Vec::with_capacity(n);
    let mut i = n as i64 - 1;
    while i >= 0 {
        let iu = i as usize;
        let ch = chars[iu];
        if is_transparent(ch) {
            buf3.push(ch);
            from3.push(origins[iu]);
            i -= 1;
            continue;
        }
        let mut diacritics = 0;
        let mut d = i - 1;
        while d >= 0 && is_transparent(chars[d as usize]) {
            diacritics += 1;
            d -= 1;
        }
        if is_arabic_letter(ch) {
            let mut prev = d;
            while prev >= 0 && is_transparent(chars[prev as usize]) {
                prev -= 1;
            }
            let prev_ch = if prev >= 0 { chars[prev as usize] } else { 0 };
            let mut next = iu + 1;
            while next < n && is_transparent(chars[next]) {
                next += 1;
            }
            let next_ch = if next < n { chars[next] } else { 0 };
            if let Some(row) = FORMS.chunks(5).find(|row| row[0] == ch) {
                let on_left = joins_backward(ch) && joins_forward(prev_ch);
                let on_right = joins_forward(ch) && joins_backward(next_ch);
                buf3.push(match (on_left, on_right) {
                    (false, false) => row[1],
                    (true, false) => row[2],
                    (true, true) => row[3],
                    (false, true) => row[4],
                });
                from3.push(origins[iu]);
            }
        } else {
            buf3.push(ch);
            from3.push(origins[iu]);
        }
        for k in 0..diacritics {
            buf3.push(chars[iu - 1 - k]);
            from3.push(origins[iu - 1 - k]);
        }
        i = d;
    }
    (buf3, from3)
}

/// ReorderVisuallyPart: the part of the reordered text that comes from the
/// characters from `from` to `to`, shaped in the context of the whole
pub fn reorder_visually_part(text: &[u32], from: usize, to: usize) -> Vec<u32> {
    let (chars, origins) = reorder_visually_origins(text);
    chars.into_iter().zip(origins).filter(|&(_, o)| o >= from && o < to).map(|(c, _)| c).collect()
}

/// A paragraph is right to left when
/// its first letter is Arabic or Hebrew
pub fn is_right_to_left_paragraph(text: &[u32]) -> bool {
    is_right_to_left_runes(text.iter().copied())
}

/// is_right_to_left_paragraph of characters as they come: only those up to
/// its first letter are read
pub fn is_right_to_left_runes(text: impl IntoIterator<Item = u32>) -> bool {
    for r in text {
        if is_right_to_left_block(r) || is_arabic_block(r) {
            return true;
        }
        if is_letter(r) {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paragraph_is_right_to_left_as_its_text_is() {
        // Read a line at a time, up to its first letter, as its whole text
        use crate::paragraph::Paragraph;
        use crate::text_line::TextLine;
        for lines in [
            vec!["Hello", "שלום"],
            vec!["  12 ", "שלום world"],
            vec!["", "مرحبا"],
            vec!["(1)", "- 2"],
            vec![],
            vec!["\u{200f}", "abc"],
        ] {
            let mut p = Paragraph::new();
            for (i, text) in lines.iter().enumerate() {
                if i % 2 == 1 {
                    p.add_joined(TextLine::new(0, 10.0, text));
                } else {
                    p.add(TextLine::new(0, 10.0, text));
                }
            }
            let whole: Vec<u32> = p.text().chars().map(|c| c as u32).collect();
            assert_eq!(p.is_right_to_left(), is_right_to_left_paragraph(&whole), "{lines:?}");
        }
    }

    fn s(text: &str) -> Vec<u32> {
        text.chars().map(|c| c as u32).collect()
    }
    fn reorder(text: &str) -> String {
        reorder_visually_origins(&s(text)).0.into_iter().filter_map(char::from_u32).collect()
    }

    #[test]
    fn hebrew_reversed_numbers_kept() {
        // Hebrew in visual order, the number and the Latin word as they are
        assert_eq!(reorder("שלום 123 PDF"), "PDF 123 םולש");
    }

    #[test]
    fn brackets_mirrored_with_a_mark() {
        // (א) in right to left text: the brackets mirrored, an RLM after each
        // in buf1, so before each in visual order
        let r: Vec<u32> = reorder_visually_origins(&s("(א)")).0;
        assert_eq!(r, vec![0x200F, 0x28, 0x05D0, 0x200F, 0x29]);
    }

    #[test]
    fn arabic_shaped_and_lam_alef() {
        // لا: lam alef becomes the ligature
        assert_eq!(reorder_visually_origins(&s("لا")).0, vec![0xFEFB]);
        // بب: the first initial, the second final, in visual order
        assert_eq!(reorder_visually_origins(&s("بب")).0, vec![0xFE90, 0xFE91]);
    }
}

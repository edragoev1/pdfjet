//! Strings trimmed and split at Unicode white space, and quoted with
//! their unprintable characters escaped, so that the same input always
//! gives the same text.

/// White space: tab, line feed, vertical tab, form feed, carriage return,
/// space, U+0085, U+00A0, and the Unicode category Zs, U+2028 and U+2029
pub fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}'
            | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

/// A language tag as the JSON Schema has it (BCP 47, its common form): two
/// or three letters, then subtags of two to eight letters and digits, such
/// as "en", "en-US" or "zh-Hant-TW"
pub fn is_language_tag(tag: &str) -> bool {
    let mut subtags = tag.split('-');
    let first = subtags.next().unwrap_or("");
    (2..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && subtags.all(|s| (2..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

pub fn trim_space(text: &str) -> &str {
    // The spaces of ASCII first, a block at a time: an SVG may have a value of a
    // million of them, which each use of its element reads again
    let is_space = |b: &u8| matches!(b, b'\t'..=b'\r' | b' ');
    let all_spaces = |block: &&[u8; 64]| block.iter().fold(true, |all, b| all & is_space(b));
    let bytes = text.as_bytes();
    let start = bytes.as_chunks().0.iter().take_while(all_spaces).count() * 64;
    let end = bytes.len() - bytes[start..].as_rchunks().1.iter().rev().take_while(all_spaces).count() * 64;
    text[start..end].trim_matches(is_unicode_space)
}

pub fn fields(text: &str) -> Vec<&str> {
    text.split(is_unicode_space).filter(|f| !f.is_empty()).collect()
}

/// The fields of the text joined by one space each: its white space made
/// single spaces, none at its ends
pub fn single_spaced(text: &str) -> String {
    // ASCII with single spaces, none at its ends and no other white space,
    // most text, is as it is (23 December 2026: each field of a large table
    // was split and joined again)
    let b = text.as_bytes();
    let plain = text.is_ascii()
        && b.first() != Some(&b' ')
        && b.last() != Some(&b' ')
        && !b.iter().any(|&c| (b'\t'..=b'\r').contains(&c))
        && !b.windows(2).any(|w| w == b"  ");
    if plain {
        return text.to_string();
    }
    fields(text).join(" ")
}

/// strconv.IsPrint: letters, marks, numbers, punctuation, symbols and U+0020
fn is_print(c: char) -> bool {
    use unicode_general_category::{GeneralCategory::*, get_general_category};
    c == ' '
        || matches!(
            get_general_category(c),
            UppercaseLetter
                | LowercaseLetter
                | TitlecaseLetter
                | ModifierLetter
                | OtherLetter
                | NonspacingMark
                | SpacingMark
                | EnclosingMark
                | DecimalNumber
                | LetterNumber
                | OtherNumber
                | ConnectorPunctuation
                | DashPunctuation
                | OpenPunctuation
                | ClosePunctuation
                | InitialPunctuation
                | FinalPunctuation
                | OtherPunctuation
                | MathSymbol
                | CurrencySymbol
                | ModifierSymbol
                | OtherSymbol
        )
}

/// The text in double quotes, its quote marks, backslashes and unprintable
/// characters escaped
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\u{7}' => out += "\\a",
            '\u{8}' => out += "\\b",
            '\u{c}' => out += "\\f",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            '\u{b}' => out += "\\v",
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if is_print(c) => out.push(c),
            c if (c as u32) < 0x80 => out += &format!("\\x{:02x}", c as u32),
            c if (c as u32) < 0x10000 => out += &format!("\\u{:04x}", c as u32),
            c => out += &format!("\\U{:08x}", c as u32),
        }
    }
    out.push('"');
    out
}

/// Bytes, which need not be UTF-8, in double quotes: each valid character
/// as quote writes it, any other byte as \x..
pub fn quote_bytes(bytes: &[u8]) -> String {
    let mut out = String::from("\"");
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                let q = quote(s);
                out += &q[1..q.len() - 1];
                break;
            }
            Err(e) => {
                let (good, bad) = rest.split_at(e.valid_up_to());
                let q = quote(std::str::from_utf8(good).unwrap());
                out += &q[1..q.len() - 1];
                out += &format!("\\x{:02x}", bad[0]);
                rest = &bad[1..];
            }
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_spaced_is_the_fields_joined() {
        // The text as it is, when it is so, and its fields joined otherwise:
        // the same as split and joined, ASCII or not
        for text in [
            "Transaction 12: payment", "", " ", "  two  spaces ", " lead", "trail ", "tab\there", "line\nfeed",
            "cr\r\nlf", "non\u{a0}breaking", "ümlaut and  space", "ideographic\u{3000}space", "a",
        ] {
            assert_eq!(single_spaced(text), fields(text).join(" "), "{text:?}");
        }
    }

    #[test]
    fn a_rune_text_and_its_string_go_back_and_forth() {
        for text in ["", "ASCII text, 12.50", "Ελληνικά", "mixed ü and ASCII", "emoji \u{1F600}", "\u{7f}\u{80}"]
        {
            let runes = crate::font::runes_of(text);
            assert_eq!(runes, text.chars().map(|c| c as u32).collect::<Vec<_>>(), "{text:?}");
            assert_eq!(crate::markup::str_of(&runes), text, "{text:?}");
        }
    }
}

/**
 * Utilities.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */

extension String {
    /// Returns this string without leading and trailing characters with a code
    /// point of U+0020 or below, like String.trim in Java. Unlike
    /// CharacterSet.whitespacesAndNewlines it leaves a no-break space and the
    /// other Unicode spaces in place.
    public func trim() -> String {
        let scalars = self.unicodeScalars
        var start = scalars.startIndex
        var end = scalars.endIndex
        while start < end && scalars[start].value <= 0x20 {
            start = scalars.index(after: start)
        }
        while end > start && scalars[scalars.index(before: end)].value <= 0x20 {
            end = scalars.index(before: end)
        }
        return String(scalars[start..<end])
    }

    /// Splits this string on the ASCII whitespace that Java's \s matches: space,
    /// tab, line feed, vertical tab, form feed and carriage return; and, in text
    /// that is not Chinese or Japanese, on U+3000 IDEOGRAPHIC SPACE too, which
    /// some Korean input methods type between words. Chinese and Japanese keep it
    /// in their words, as wide as a character, as in a name: in such text, and
    /// between two Chinese or Japanese characters in other text, as in a Japanese
    /// name in an English sentence. Empty tokens are dropped, and a no-break
    /// space does not split.
    func splitOnWhitespace() -> [String] {
        var tokens = [String]()
        var token = String.UnicodeScalarView()
        let ideographic = self.unicodeScalars.contains("\u{3000}") && !self.isCJK()
        // Only text that splits at U+3000 is read by its index too
        let scalars = ideographic ? Array(self.unicodeScalars) : []
        var keptUntil = 0 // The end of a run of U+3000 kept in a word
        for (i, scalar) in self.unicodeScalars.enumerated() {
            if i < keptUntil {
                token.append(scalar)
                continue
            }
            if ideographic && scalar.value == 0x3000 && !token.isEmpty {
                // The whole run of them, decided once: a run kept in a word is
                // between two Chinese or Japanese characters.
                var end = i + 1
                while end < scalars.count && scalars[end].value == 0x3000 {
                    end += 1
                }
                if end < scalars.count && String.isChineseOrJapanese(scalars[i - 1].value)
                        && String.isChineseOrJapanese(scalars[end].value) {
                    keptUntil = end
                    token.append(scalar)
                    continue
                }
            }
            if String.isASCIIWhitespace(scalar) || (ideographic && scalar.value == 0x3000) {
                if !token.isEmpty {
                    tokens.append(String(token))
                    token = String.UnicodeScalarView()
                }
            } else {
                token.append(scalar)
            }
        }
        if !token.isEmpty {
            tokens.append(String(token))
        }
        return tokens
    }

    /// Returns true when the scalar at the start or the end of a text line that
    /// is not Chinese or Japanese ends its words there: ASCII whitespace, or
    /// U+3000 IDEOGRAPHIC SPACE, at which splitOnWhitespace splits such text
    /// unless it is between two Chinese or Japanese characters, and at an end of
    /// the text line it has no character on one side.
    static func isWordBreak(_ scalar: Unicode.Scalar) -> Bool {
        return isASCIIWhitespace(scalar) || scalar.value == 0x3000
    }

    /// Returns true for the six ASCII whitespace scalars. It walks scalars rather
    /// than Characters because Swift folds "\r\n" into a single Character.
    static func isASCIIWhitespace(_ scalar: Unicode.Scalar) -> Bool {
        let value = scalar.value
        return value == 0x20 || (value >= 0x09 && value <= 0x0D)
    }

    /// Returns true if the scalar is whitespace as Character.isWhitespace in
    /// Java defines it: U+0009 to U+000D, U+001C to U+001F, and the space,
    /// line and paragraph separators, except the no-break spaces U+00A0,
    /// U+2007 and U+202F.
    static func isJavaWhitespace(_ scalar: Unicode.Scalar) -> Bool {
        let value = scalar.value
        if (value >= 0x09 && value <= 0x0D) || (value >= 0x1C && value <= 0x1F) {
            return true
        }
        if value == 0x00A0 || value == 0x2007 || value == 0x202F {
            return false
        }
        switch scalar.properties.generalCategory {
        case .spaceSeparator, .lineSeparator, .paragraphSeparator:
            return true
        default:
            return false
        }
    }

    /// Returns true if more than half of the unicode scalars of this string are
    /// Chinese or Japanese: CJK Unified Ideographs (3400-4DBF, 4E00-9FFF,
    /// F900-FAFF, 20000-3FFFF), Hiragana (3040-309F) or Katakana (30A0-30FF).
    /// Such a line breaks between its characters. Korean is not counted, on
    /// purpose: it has spaces between its words, and breaks at them, keeping
    /// its words whole (keep-all), as Korean documents mostly do; its
    /// decomposed letters (Hangul Jamo, 1100-11FF) too, which a break between
    /// would split a syllable.
    func isCJK() -> Bool {
        var numOfCJK = 0
        var count = 0
        for scalar in self.unicodeScalars {
            count += 1
            if String.isChineseOrJapanese(scalar.value) {
                numOfCJK += 1
            }
        }
        return numOfCJK > (count / 2)
    }

    /// Returns true for a character that isCJK counts: a Han ideograph, or
    /// Hiragana or Katakana.
    static func isChineseOrJapanese(_ ch: UInt32) -> Bool {
        return (ch >= 0x4E00 && ch <= 0x9FFF) ||
                (ch >= 0x3400 && ch <= 0x4DBF) ||
                (ch >= 0xF900 && ch <= 0xFAFF) ||
                (ch >= 0x20000 && ch <= 0x3FFFF) ||
                (ch >= 0x3040 && ch <= 0x309F) ||
                (ch >= 0x30A0 && ch <= 0x30FF)
    }
}

// The characters that do not start a line of Chinese or Japanese text: closing
// brackets and quotes, punctuation, iteration marks, the prolonged sound mark
// and small kana. And those that do not end one: opening brackets and quotes.
private let notAtLineStart = Set(
        ")]},.:;!?、。，．・：；？！゛゜ヽヾゝゞ々〻ー‐゠–〜～）］｝」』】〕〉》〙〗〟’”｠»ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ".unicodeScalars)
private let notAtLineEnd = Set("([{（［｛「『【〔〈《〘〖〝‘“｟«".unicodeScalars)

/// Returns true for a character that does not start a line of Chinese or
/// Japanese text: those of notAtLineStart, and a combining mark, as the dakuten
/// U+3099, which stays with the letter before it.
private func cannotStartLine(_ ch: Unicode.Scalar) -> Bool {
    return notAtLineStart.contains(ch) || TextBlock.staysWithPrevious(ch)
}

/// Returns where a full line of Chinese or Japanese text ends when the next
/// character does not fit on it, by the line breaking rules of these languages
/// (kinsoku shori): when the next character does not start a line, the one
/// before it moves to the next line with it, and so do opening brackets at the
/// end of the line. A line that has no other place to break ends where it is full.
func cjkLineEnd(_ line: [Unicode.Scalar], _ next: Unicode.Scalar) -> Int {
    var end = line.count
    if cannotStartLine(next) {
        while end > 0 {
            end -= 1
            if !cannotStartLine(line[end]) {
                break
            }
        }
    }
    while end > 0 && notAtLineEnd.contains(line[end - 1]) {
        end -= 1
    }
    // A word in Latin letters or digits moves whole to the next line, unless it
    // fills the line.
    if end > 0 && isLatinWordCharacter(line[end - 1]) && isLatinWordCharacter(end < line.count ? line[end] : next) {
        var start = end
        while start > 0 && isLatinWordCharacter(line[start - 1]) {
            start -= 1
        }
        if start > 0 {
            end = start
        }
    }
    return (end > 0) ? end : line.count
}

// Returns true for a letter or a digit of a word in Latin letters, up to the end
// of Latin Extended-B.
private func isLatinWordCharacter(_ scalar: Unicode.Scalar) -> Bool {
    let ch = scalar.value
    return (ch >= 0x30 && ch <= 0x39) || (ch >= 0x41 && ch <= 0x5A) || (ch >= 0x61 && ch <= 0x7A)
        || (ch >= 0x00C0 && ch <= 0x024F && ch != 0x00D7 && ch != 0x00F7)
}

/*
 * Util.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Text;
using System.Globalization;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>Utility methods.</summary>
internal class Util {
    /// <summary>
    /// Returns a copy of the color, or null if the color is null, so that the caller
    /// cannot change the color of an object by writing into the array it passed or got back.
    /// </summary>
    internal static float[] CopyOf(float[] color) {
        return (color == null) ? null : (float[]) color.Clone();
    }

    /// <summary>
    /// Returns the color as a 0xRRGGBB value, each component rounded to the nearest
    /// of 256 steps and kept between 0.0 and 1.0, or -1 if the color is null.
    /// </summary>
    internal static int ToPackedRGB(float[] color) {
        if (color == null) {
            return -1;
        }
        if (color.Length < 3) {
            throw new ArgumentException(Page.RGB_COUNT);
        }
        return (ToByte(color[0]) << 16) | (ToByte(color[1]) << 8) | ToByte(color[2]);
    }

    private static int ToByte(float component) {
        float value = Math.Max(0f, Math.Min(1f, component));
        return (int) Math.Floor(value * 255f + 0.5f);   // Rounds half up, as Java's Math.round
    }

    /// <summary>Returns the red, green and blue components, from 0.0 to 1.0, of a 0xRRGGBB color.</summary>
    internal static float[] ToRGB(int color) {
        return new float[] {((color >> 16) & 0xff)/255f, ((color >> 8) & 0xff)/255f, (color & 0xff)/255f};
    }

    internal static string ToHexString(byte[] data) {
        const string digits = "0123456789abcdef";
        char[] chars = new char[data.Length * 2];
        for (int i = 0; i < data.Length; i++) {
            chars[2 * i] = digits[data[i] >> 4];
            chars[2 * i + 1] = digits[data[i] & 0xF];
        }
        return new string(chars);
    }

    /// <summary>
    /// Splits one line of a delimited data file into its fields, as RFC 4180
    /// reads them: a field that starts with a quote runs to the closing quote,
    /// a doubled quote inside it stands for one quote, and a delimiter inside
    /// it is part of the text. A field that does not start with a quote keeps
    /// any quotes it holds. The quotes around a field are not part of it.
    /// A file that cannot be read this way is refused rather than guessed at.
    /// </summary>
    internal static String[] Split(String line, String delimiter) {
        return Split(line, delimiter, false);
    }

    // The most lines a record may take, so that a quote that is never closed
    // fails instead of reading the rest of the file into one field.
    internal const int MAX_LINES_IN_RECORD = 10000;

    /// <summary>
    /// Returns the fields of the record of a delimited data file that starts with the line.
    /// When a quoted field holds line breaks, the record goes on over the next lines of the
    /// reader, and each line break in the field is a space, as a table cell is drawn on one line.
    /// Only a record of several lines is looked at for them, so a line costs nothing more to read.
    /// </summary>
    internal static String[] ReadRecord(String line, TextReader reader, String delimiter) {
        String[] fields = Split(line, delimiter, true);
        if (fields != null) {
            return fields;              // Nearly every line ends here
        }
        // Each line is read once, to see whether the record ends on it, and
        // the record is split when it does: a record whose every line closes a
        // quoted field and opens another was split again at each of its lines,
        // which took time that grew with the square of its lines.
        StringBuilder record = new StringBuilder(line);
        int lines = 1;
        while (true) {
            String next = reader.ReadLine();
            if (next == null) {
                throw new ArgumentException(
                        "A quoted field is not closed by the end of the data file: " + Excerpt(record.ToString()));
            }
            if (++lines > MAX_LINES_IN_RECORD) {
                throw new ArgumentException("A quoted field is not closed within "
                        + MAX_LINES_IN_RECORD + " lines of the data file: " + Excerpt(record.ToString()));
            }
            record.Append('\n').Append(next);
            // The record ends on the line that leaves no quoted field open.
            if (!EndsInQuotedField(next, delimiter)) {
                fields = Split(record.ToString(), delimiter, true);
                if (fields != null) {
                    for (int i = 0; i < fields.Length; i++) {
                        fields[i] = LineBreaksToSpaces(fields[i]);
                    }
                    return fields;
                }
            }
        }
    }

    // Returns true when the line, which starts inside a quoted field, ends
    // inside one: that field, or one that opens after it. A quote closes the
    // field unless it is one of a doubled pair, and a quote opens a field when
    // it starts one, after a delimiter.
    private static bool EndsInQuotedField(String line, String delimiter) {
        if (delimiter.Length == 0) {
            return false;
        }
        bool quoted = true;
        bool fieldStart = false;
        int i = 0;
        while (i < line.Length) {
            if (quoted) {
                int quote = line.IndexOf('"', i);
                if (quote == -1) {
                    return true;
                }
                i = quote + 1;
                if (i < line.Length && line[i] == '"') {
                    i++;                        // Two quotes stand for one
                } else {
                    quoted = false;
                    fieldStart = false;
                }
            } else if (fieldStart && line[i] == '"') {
                quoted = true;
                i++;
            } else {
                int end = line.IndexOf(delimiter, i, StringComparison.Ordinal);
                if (end == -1) {
                    return false;
                }
                i = end + delimiter.Length;
                fieldStart = true;
            }
        }
        return quoted;
    }

    /// <summary>
    /// Returns the text with each line break, "\r\n", "\r" or "\n", replaced by a space, for a
    /// table cell that is drawn on one line.
    /// </summary>
    internal static String LineBreaksToSpaces(String text) {
        if (text.IndexOfAny(LINE_BREAKS) == -1) {
            return text;
        }
        return text.Replace("\r\n", " ").Replace('\r', ' ').Replace('\n', ' ');
    }

    private static readonly char[] LINE_BREAKS = {'\r', '\n'};

    // With open, a line that ends inside a quoted field returns null, for
    // ReadRecord to read on; without it the line is refused.
    private static String[] Split(String line, String delimiter, bool open) {
        if (delimiter.Length == 0) {
            return new String[] {line};
        }
        // A line without a quote is what String.Split reads: the same fields,
        // the empty ones included, by its vectorized single-separator path.
        // BigTable reads every line of its file through here.
        if (line.IndexOf('"') == -1) {
            return line.Split(delimiter, StringSplitOptions.None);
        }
        // Otherwise every field is a substring of the line, as String.Split
        // makes them; the one further copy is of a quoted field that holds a
        // doubled quote.
        List<String> fields = new List<String>();
        int i = 0;
        while (true) {
            if (i < line.Length && line[i] == '"') {
                i++;                            // The quote that opens the field
                int start = i;
                while (true) {
                    int quote = line.IndexOf('"', i);
                    if (quote == -1) {
                        if (open) {
                            return null;
                        }
                        throw new ArgumentException(
                                "A quoted field is not closed on this line of the data file: " + Excerpt(line));
                    }
                    i = quote + 1;
                    if (i < line.Length && line[i] == '"') {
                        i++;                    // Two quotes stand for one; the closing quote is the first single one
                    } else {
                        break;                  // The quote that closes the field
                    }
                }
                // The text between the quotes, where every quote is doubled.
                fields.Add(line.Substring(start, i - 1 - start).Replace("\"\"", "\""));
                if (i < line.Length && String.CompareOrdinal(line, i, delimiter, 0, delimiter.Length) != 0) {
                    throw new ArgumentException(
                            "A quoted field is followed by text on this line of the data file: " + Excerpt(line));
                }
            } else {
                int end = line.IndexOf(delimiter, i, StringComparison.Ordinal);
                if (end == -1) {
                    end = line.Length;
                }
                fields.Add(line.Substring(i, end - i));
                i = end;
            }
            if (i == line.Length) {
                break;
            }
            i += delimiter.Length;              // Step over the delimiter
            if (i == line.Length) {             // The line ends on a delimiter
                fields.Add("");
                break;
            }
        }
        return fields.ToArray();
    }

    // The start of the line, for the message of a file that cannot be read.
    private static String Excerpt(String line) {
        return (line.Length <= 60) ? line : (line.Substring(0, 60) + "...");
    }

    // The ASCII whitespace that Java's \s matches; a no-break space does not break a line.
    private static readonly char[] WHITESPACE = {' ', '\t', '\n', '\x0B', '\f', '\r'};

    internal const char IDEOGRAPHIC_SPACE = '\u3000';

    /// <summary>
    /// Splits the text on runs of ASCII whitespace, like Java's split("\\s+"),
    /// except that no empty tokens are returned; and, in text that is not Chinese
    /// or Japanese, on U+3000 IDEOGRAPHIC SPACE too, which some Korean input methods
    /// type between words. Chinese and Japanese keep it in their words, as in a name:
    /// in such text, and between two Chinese or Japanese characters in other text, as
    /// in a Japanese name in an English sentence.
    /// </summary>
    internal static String[] SplitOnWhitespace(String text) {
        if (text.IndexOf(IDEOGRAPHIC_SPACE) < 0 || IsCJK(text)) {
            return text.Split(WHITESPACE, StringSplitOptions.RemoveEmptyEntries);
        }
        List<String> tokens = new List<String>();
        int start = -1; // Where the word being read starts, or -1 between words
        int i = 0;
        while (i < text.Length) {
            char ch = text[i];
            int end = i + 1;
            if (ch == IDEOGRAPHIC_SPACE) {
                // The whole run of them, decided once: a run kept in a word is
                // between two Chinese or Japanese characters.
                while (end < text.Length && text[end] == IDEOGRAPHIC_SPACE) {
                    end++;
                }
                if (start >= 0 && IsChineseOrJapanese(CodePointBefore(text, i))
                        && end < text.Length && IsChineseOrJapanese(CodePointAt(text, end))) {
                    i = end;
                    continue;
                }
            }
            if (IsASCIIWhitespace(ch) || ch == IDEOGRAPHIC_SPACE) {
                if (start >= 0) {
                    tokens.Add(text.Substring(start, i - start));
                    start = -1;
                }
            } else if (start < 0) {
                start = i;
            }
            i = end;
        }
        if (start >= 0) {
            tokens.Add(text.Substring(start));
        }
        return tokens.ToArray();
    }

    // The code point that ends before the index, like Java's
    // String.codePointBefore: a surrogate pair's, or the char itself.
    private static int CodePointBefore(String str, int i) {
        if (i >= 2 && Char.IsLowSurrogate(str[i - 1]) && Char.IsHighSurrogate(str[i - 2])) {
            return Char.ConvertToUtf32(str[i - 2], str[i - 1]);
        }
        return str[i - 1];
    }

    // Returns true when the character at the start or the end of a text line
    // that is not Chinese or Japanese ends its words there: ASCII whitespace,
    // or U+3000 IDEOGRAPHIC SPACE, at which SplitOnWhitespace splits such text
    // unless it is between two Chinese or Japanese characters, and at an end
    // of the text line it has no character on one side.
    internal static bool IsWordBreak(char ch) {
        return IsASCIIWhitespace(ch) || ch == IDEOGRAPHIC_SPACE;
    }

    // The six characters that Java's \s matches: space, tab, line feed,
    // vertical tab, form feed and carriage return.
    internal static bool IsASCIIWhitespace(char ch) {
        return ch == ' ' || (ch >= '\t' && ch <= '\r');
    }

    /// <summary>
    /// Returns the whole part of the value as Java casts a float to an int: NaN is 0, and a
    /// value past the range of an int is the end of the range, where a cast in C# gives a
    /// number that depends on the machine. An infinite count of lines, from a division by a
    /// leading of 0, is then as many lines as there can be.
    /// </summary>
    internal static int SaturatingInt(float value) {
        if (float.IsNaN(value)) {
            return 0;
        }
        if (value >= int.MaxValue) {
            return int.MaxValue;
        }
        if (value <= int.MinValue) {
            return int.MinValue;
        }
        return (int) value;
    }
    // Returns the text in lower case as Java's toLowerCase of Locale.ROOT has
    // it, which ToLowerInvariant, character by character, does not: İ is i
    // and a combining dot, and a sigma that ends a word is ς. The keywords of
    // a text block are highlighted as in Java (review of 17 October 2026).
    internal static String LowerAsJava(String text) {
        if (text.IndexOf('\u0130') == -1 && text.IndexOf('\u03A3') == -1) {
            return text.ToLowerInvariant();
        }
        StringBuilder buf = new StringBuilder(text.Length + 1);
        for (int i = 0; i < text.Length; i++) {
            char c = text[i];
            if (c == '\u0130') {
                buf.Append("i\u0307");
            } else if (c == '\u03A3' && FinalSigma(text, i)) {
                buf.Append('\u03C2');
            } else if (char.IsHighSurrogate(c) && i + 1 < text.Length && char.IsLowSurrogate(text[i + 1])) {
                buf.Append(text.Substring(i, 2).ToLowerInvariant());
                i++;
            } else {
                buf.Append(char.ToLowerInvariant(c));
            }
        }
        return buf.ToString();
    }

    // True when the sigma at i ends a word, as Unicode's Final_Sigma has it: a
    // cased letter before it, and none after it, past the characters that
    // case ignores.
    private static bool FinalSigma(String text, int i) {
        bool before = false;
        for (int j = i - 1; j >= 0; j--) {
            if (!CaseIgnorable(text[j])) {
                before = Cased(text[j]);
                break;
            }
        }
        if (!before) {
            return false;
        }
        for (int j = i + 1; j < text.Length; j++) {
            if (!CaseIgnorable(text[j])) {
                return !Cased(text[j]);
            }
        }
        return true;
    }

    private static bool Cased(char c) {
        UnicodeCategory category = CharUnicodeInfo.GetUnicodeCategory(c);
        return category == UnicodeCategory.UppercaseLetter || category == UnicodeCategory.LowercaseLetter
                || category == UnicodeCategory.TitlecaseLetter;
    }

    private static bool CaseIgnorable(char c) {
        switch (c) {
        case '\'': case '.': case ':': case '^': case '`':
        case '\u00AD': case '\u00B7': case '\u2018': case '\u2019': case '\u2024': case '\u2027':
            return true;
        }
        UnicodeCategory category = CharUnicodeInfo.GetUnicodeCategory(c);
        return category == UnicodeCategory.NonSpacingMark || category == UnicodeCategory.EnclosingMark
                || category == UnicodeCategory.Format || category == UnicodeCategory.ModifierLetter
                || category == UnicodeCategory.ModifierSymbol;
    }


    // Returns true when the text is a number written in decimal, with an
    // exponent or not, and not one in hexadecimal or named, as Infinity, as
    // the four ports read one of an image object (review of 17 October 2026).
    // The characters are read one by one, as in the other ports, not with a
    // regular expression.
    internal static bool IsDecimalNumber(String text) {
        int n = text.Length;
        int i = 0;
        if (i < n && (text[i] == '+' || text[i] == '-')) {
            i++;
        }
        int digits = 0;
        while (i < n && text[i] >= '0' && text[i] <= '9') {
            i++;
            digits++;
        }
        if (i < n && text[i] == '.') {
            i++;
            while (i < n && text[i] >= '0' && text[i] <= '9') {
                i++;
                digits++;
            }
        }
        if (digits == 0) {
            return false;
        }
        if (i < n && (text[i] == 'e' || text[i] == 'E')) {
            i++;
            if (i < n && (text[i] == '+' || text[i] == '-')) {
                i++;
            }
            int exponent = 0;
            while (i < n && text[i] >= '0' && text[i] <= '9') {
                i++;
                exponent++;
            }
            if (exponent == 0) {
                return false;
            }
        }
        return i == n;
    }

    /// <summary>
    /// Removes the leading and trailing characters with a code of 0x20 or less,
    /// like Java's String.trim. .NET's Trim also removes U+00A0 and the other
    /// Unicode spaces, which Java's does not.
    /// </summary>
    internal static String Trim(String str) {
        int start = 0;
        int end = str.Length;
        while (start < end && str[start] <= ' ') {
            start++;
        }
        while (end > start && str[end - 1] <= ' ') {
            end--;
        }
        return (start > 0 || end < str.Length) ? str.Substring(start, end - start) : str;
    }

    /// <summary>
    /// Returns true if the code point is whitespace as Java's Character.isWhitespace
    /// defines it: U+0009 to U+000D, U+001C to U+001F, and the space, line and
    /// paragraph separators except the no-break spaces U+00A0, U+2007 and U+202F.
    /// </summary>
    internal static bool IsJavaWhitespace(int codePoint) {
        if ((codePoint >= 0x09 && codePoint <= 0x0D) || (codePoint >= 0x1C && codePoint <= 0x1F)) {
            return true;
        }
        if (codePoint == 0x00A0 || codePoint == 0x2007 || codePoint == 0x202F) {
            return false;
        }
        UnicodeCategory cat = CharUnicodeInfo.GetUnicodeCategory(codePoint);
        return cat == UnicodeCategory.SpaceSeparator ||
                cat == UnicodeCategory.LineSeparator ||
                cat == UnicodeCategory.ParagraphSeparator;
    }

    /// <summary>
    /// Returns true if more than half of the code points of the string are
    /// Chinese or Japanese: CJK Unified Ideographs (3400-4DBF, 4E00-9FFF,
    /// F900-FAFF, 20000-3FFFF), Hiragana (3040-309F) or Katakana (30A0-30FF).
    /// Such a line breaks between its characters. Korean is not counted, on
    /// purpose: it has spaces between its words, and breaks at them, keeping
    /// its words whole (keep-all), as Korean documents mostly do; its
    /// decomposed letters (Hangul Jamo, 1100-11FF) too, which a break between
    /// would split a syllable.
    /// </summary>
    internal static bool IsCJK(String str) {
        int numOfCodePoints = 0;
        int numOfCJK = 0;
        for (int i = 0; i < str.Length; i += CharCount(str, i)) {
            int ch = CodePointAt(str, i);
            numOfCodePoints++;
            if (IsChineseOrJapanese(ch)) {
                numOfCJK++;
            }
        }
        return numOfCJK > (numOfCodePoints / 2);
    }

    // Returns true for a character that IsCJK counts: a Han ideograph, or
    // Hiragana or Katakana.
    internal static bool IsChineseOrJapanese(int ch) {
        return (ch >= 0x4E00 && ch <= 0x9FFF) ||
                (ch >= 0x3400 && ch <= 0x4DBF) ||
                (ch >= 0xF900 && ch <= 0xFAFF) ||
                (ch >= 0x20000 && ch <= 0x3FFFF) ||
                (ch >= 0x3040 && ch <= 0x309F) ||
                (ch >= 0x30A0 && ch <= 0x30FF);
    }

    /// <summary>
    /// Returns the code point at the index, like Java's String.codePointAt: the
    /// supplementary code point of a surrogate pair, or the char itself.
    /// </summary>
    // Returns the number of characters of the text, a surrogate pair one.
    internal static int CodePointCount(String str) {
        int count = 0;
        for (int i = 0; i < str.Length; i++) {
            if (!(Char.IsLowSurrogate(str[i]) && i > 0 && Char.IsHighSurrogate(str[i - 1]))) {
                count++;
            }
        }
        return count;
    }

    // Returns the text without the spaces at its end.
    internal static String TrimTrailingSpaces(String text) {
        int end = text.Length;
        while (end > 0 && text[end - 1] == ' ') {
            end--;
        }
        return text.Substring(0, end);
    }

    internal static int CodePointAt(String str, int i) {
        return Char.IsSurrogatePair(str, i) ? Char.ConvertToUtf32(str, i) : str[i];
    }

    // Returns true for a combining mark at the index, Mn, Mc or Me, as Go's
    // unicode.IsMark.
    internal static bool IsMark(String str, int i) {
        UnicodeCategory category = CharUnicodeInfo.GetUnicodeCategory(str, i);
        return category == UnicodeCategory.NonSpacingMark
                || category == UnicodeCategory.SpacingCombiningMark
                || category == UnicodeCategory.EnclosingMark;
    }

    /// <summary>Returns the number of chars, 1 or 2, of the code point at the index.</summary>
    internal static int CharCount(String str, int i) {
        return Char.IsSurrogatePair(str, i) ? 2 : 1;
    }

    // The characters that do not start a line of Chinese or Japanese text: closing
    // brackets and quotes, punctuation, iteration marks, the prolonged sound mark
    // and small kana. And those that do not end one: opening brackets and quotes.
    private const String NOT_AT_LINE_START =
            ")]},.:;!?、。，．・：；？！゛゜ヽヾゝゞ々〻ー‐゠–〜～）］｝」』】〕〉》〙〗〟’”｠»ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ";
    private const String NOT_AT_LINE_END =
            "([{（［｛「『【〔〈《〘〖〝‘“｟«";

    /// <summary>
    /// Returns where a full line of Chinese or Japanese text ends when the next
    /// character does not fit on it, by the line breaking rules of these languages
    /// (kinsoku shori): when the next character does not start a line, the one
    /// before it moves to the next line with it, and so do opening brackets at the
    /// end of the line. A line that has no other place to break ends where it is full.
    /// </summary>
    internal static int CjkLineEnd(String line, String next) {
        int end = line.Length;
        if (CannotStartLine(next)) {
            while (end > 0) {
                String ch = LastCharacter(line, end);
                end -= ch.Length;
                if (!CannotStartLine(ch)) {
                    break;
                }
            }
        }
        while (end > 0 && NOT_AT_LINE_END.Contains(LastCharacter(line, end))) {
            end -= LastCharacter(line, end).Length;
        }
        // A word in Latin letters or digits moves whole to the next line, unless
        // it fills the line.
        if (end > 0 && IsLatinWordCharacter(CodePointAt(LastCharacter(line, end), 0))
                && IsLatinWordCharacter(end < line.Length ? CodePointAt(line, end) : CodePointAt(next, 0))) {
            int start = end;
            while (start > 0 && IsLatinWordCharacter(CodePointAt(LastCharacter(line, start), 0))) {
                start -= LastCharacter(line, start).Length;
            }
            if (start > 0) {
                end = start;
            }
        }
        return (end > 0) ? end : line.Length;
    }

    // Returns true for a letter or a digit of a word in Latin letters, up to the
    // end of Latin Extended-B.
    private static bool IsLatinWordCharacter(int ch) {
        return (ch >= '0' && ch <= '9') || (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z')
                || (ch >= 0x00C0 && ch <= 0x024F && ch != 0x00D7 && ch != 0x00F7);
    }

    // Returns true for a character that does not start a line of Chinese or
    // Japanese text: those of NOT_AT_LINE_START, and a combining mark, as the
    // dakuten U+3099, which stays with the letter before it.
    private static bool CannotStartLine(String ch) {
        return NOT_AT_LINE_START.Contains(ch) || TextBlock.StaysWithPrevious(CodePointAt(ch, 0));
    }

    // The character that ends at index end of the string.
    private static String LastCharacter(String str, int end) {
        int count = (end >= 2 && Char.IsSurrogatePair(str, end - 2)) ? 2 : 1;
        return str.Substring(end - count, count);
    }
}
}   // End of namespace PDFjet.NET

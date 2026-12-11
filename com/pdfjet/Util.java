/*
 * Util.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/**
 * Utility methods.
 */
class Util {
    // Returns true when the text is a number written in decimal, with an
    // exponent or not, and not one with a suffix, as 595f, or in hexadecimal,
    // which Float.parseFloat reads and the other ports do not (review of
    // 17 October 2026). The characters are read one by one, as in Go and
    // Swift, not with a regular expression.
    static boolean isDecimalNumber(String text) {
        int n = text.length();
        int i = 0;
        if (i < n && (text.charAt(i) == '+' || text.charAt(i) == '-')) {
            i++;
        }
        int digits = 0;
        while (i < n && text.charAt(i) >= '0' && text.charAt(i) <= '9') {
            i++;
            digits++;
        }
        if (i < n && text.charAt(i) == '.') {
            i++;
            while (i < n && text.charAt(i) >= '0' && text.charAt(i) <= '9') {
                i++;
                digits++;
            }
        }
        if (digits == 0) {
            return false;
        }
        if (i < n && (text.charAt(i) == 'e' || text.charAt(i) == 'E')) {
            i++;
            if (i < n && (text.charAt(i) == '+' || text.charAt(i) == '-')) {
                i++;
            }
            int exponent = 0;
            while (i < n && text.charAt(i) >= '0' && text.charAt(i) <= '9') {
                i++;
                exponent++;
            }
            if (exponent == 0) {
                return false;
            }
        }
        return i == n;
    }

    // Returns the UTF-8 of the text, with each lone surrogate the replacement
    // character, EF BF BD, as C# writes it and as Go and Swift write text they
    // cannot read: Java's getBytes made it '?' (review of 17 October 2026).
    static byte[] utf8(String text) {
        return withoutLoneSurrogates(text).getBytes(java.nio.charset.StandardCharsets.UTF_8);
    }

    // Returns the text with each lone surrogate the replacement character,
    // U+FFFD, whose UTF-8 is EF BF BD, as C# and Swift encode one: Java's
    // UTF-8 made it '?' (review of 12 October 2026, S5).
    static String withoutLoneSurrogates(String text) {
        StringBuilder sb = null;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            boolean pair = Character.isHighSurrogate(c) && i + 1 < text.length()
                    && Character.isLowSurrogate(text.charAt(i + 1));
            if (pair) {
                if (sb != null) {
                    sb.append(c).append(text.charAt(i + 1));
                }
                i++;
            } else if (Character.isSurrogate(c)) {
                if (sb == null) {
                    sb = new StringBuilder(text.substring(0, i));
                }
                sb.append('\uFFFD');
            } else if (sb != null) {
                sb.append(c);
            }
        }
        return (sb != null) ? sb.toString() : text;
    }

    /** The default constructor */
    Util() {
    }

    /**
     * Returns a copy of the color, so that the caller cannot change the color
     * of an object by writing into the array it passed or got back.
     *
     * @param color the red, green and blue components, or null.
     * @return the copy, or null if the color is null.
     */
    static float[] copyOf(float[] color) {
        return (color == null) ? null : color.clone();
    }

    /**
     * Returns the color as a 0xRRGGBB value, each component rounded to the nearest
     * of 256 steps and kept between 0.0 and 1.0, or -1 if the color is null.
     */
    static int toPackedRGB(float[] color) {
        if (color == null) {
            return -1;
        }
        if (color.length < 3) {
            throw new IllegalArgumentException(Page.RGB_COUNT);
        }
        return (toByte(color[0]) << 16) | (toByte(color[1]) << 8) | toByte(color[2]);
    }

    private static int toByte(float component) {
        float value = Math.max(0f, Math.min(1f, component));
        return Math.round(value * 255f);
    }

    // A metre is 72/0.0254 points.
    private static final double POINTS_PER_METER = 72.0/0.0254;

    // Returns the size in points of a BMP or PNG image of w by h pixels at
    // the pixels per metre of each axis, both above 0, or null for a size
    // too large for a PDF number.
    static float[] physicalSize(int w, int h, int pixelsPerMeterX, int pixelsPerMeterY) {
        float width = (float) (w*POINTS_PER_METER/pixelsPerMeterX);
        float height = (float) (h*POINTS_PER_METER/pixelsPerMeterY);
        if (FastFloat.isWritable(width) && FastFloat.isWritable(height)) {
            return new float[] {width, height};
        }
        return null;
    }

    /** Returns the red, green and blue components, from 0.0 to 1.0, of a 0xRRGGBB color. */
    static float[] toRGB(int color) {
        return new float[] {((color >> 16) & 0xff)/255f, ((color >> 8) & 0xff)/255f, (color & 0xff)/255f};
    }

    /**
     * Returns the bytes as a lowercase hexadecimal string.
     *
     * @param data the bytes.
     * @return the hexadecimal string.
     */
    static String toHexString(byte[] data) {
        final String digits = "0123456789abcdef";
        char[] chars = new char[data.length * 2];
        for (int i = 0; i < data.length; i++) {
            // & 0xFF makes the byte unsigned
            int b = data[i] & 0xFF;
            chars[2 * i] = digits.charAt(b >> 4);
            chars[2 * i + 1] = digits.charAt(b & 0xF);
        }
        return new String(chars);
    }

    /**
     * Splits one line of a delimited data file into its fields, as RFC 4180
     * reads them: a field that starts with a quote runs to the closing quote,
     * a doubled quote inside it stands for one quote, and a delimiter inside
     * it is part of the text. A field that does not start with a quote keeps
     * any quotes it holds. The quotes around a field are not part of it.
     * <p>
     * A file that cannot be read this way is refused rather than guessed at:
     * a quoted field that is never closed, or one with text after its closing
     * quote, throws instead of being cut in the wrong place.
     *
     * @param line the line, without its line break.
     * @param delimiter the delimiter, which is text, not a regular expression.
     * @return the fields, including the empty ones at the end of the line.
     */
    static String[] split(String line, String delimiter) {
        return split(line, delimiter, false);
    }

    // The most lines a record may take, so that a quote that is never closed
    // fails instead of reading the rest of the file into one field.
    static final int MAX_LINES_IN_RECORD = 10000;

    /**
     * Returns the fields of the record of a delimited data file that starts
     * with the line. When a quoted field holds line breaks, the record goes on
     * over the next lines of the reader, and each line break in the field is a
     * space, as a table cell is drawn on one line. Only a record of several
     * lines is looked at for them, so a line costs nothing more to read.
     * Each line is read once, to see whether the record ends on it, and the
     * record is split when it does: a record whose every line closes a quoted
     * field and opens another was split again at each of its lines, which
     * took time that grew with the square of its lines.
     *
     * @param line the first line of the record.
     * @param reader the reader of the lines after it.
     * @param delimiter the delimiter.
     * @return the fields of the record.
     * @throws IOException if the reader fails.
     */
    static String[] readRecord(String line, UTF8.LineReader reader, String delimiter) throws IOException {
        String[] fields = split(line, delimiter, true);
        if (fields != null) {
            return fields;
        }
        StringBuilder record = new StringBuilder(line);
        int lines = 1;
        while (true) {
            String next = reader.readLine();
            if (next == null) {
                throw new IllegalArgumentException(
                        "A quoted field is not closed by the end of the data file: " + excerpt(record.toString()));
            }
            if (++lines > MAX_LINES_IN_RECORD) {
                throw new IllegalArgumentException("A quoted field is not closed within "
                        + MAX_LINES_IN_RECORD + " lines of the data file: " + excerpt(record.toString()));
            }
            record.append('\n').append(next);
            // The record ends on the line that leaves no quoted field open.
            if (!endsInQuotedField(next, delimiter)) {
                fields = split(record.toString(), delimiter, true);
                if (fields != null) {
                    for (int i = 0; i < fields.length; i++) {
                        fields[i] = lineBreaksToSpaces(fields[i]);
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
    private static boolean endsInQuotedField(String line, String delimiter) {
        if (delimiter.isEmpty()) {
            return false;
        }
        boolean quoted = true;
        boolean fieldStart = false;
        int i = 0;
        while (i < line.length()) {
            if (quoted) {
                int quote = line.indexOf('"', i);
                if (quote == -1) {
                    return true;
                }
                i = quote + 1;
                if (i < line.length() && line.charAt(i) == '"') {
                    i++;        // Two quotes stand for one
                } else {
                    quoted = false;
                    fieldStart = false;
                }
            } else if (fieldStart && line.charAt(i) == '"') {
                quoted = true;
                i++;
            } else {
                int end = line.indexOf(delimiter, i);
                if (end == -1) {
                    return false;
                }
                i = end + delimiter.length();
                fieldStart = true;
            }
        }
        return quoted;
    }

    /**
     * Returns the text with each line break, "\r\n", "\r" or "\n", replaced by
     * a space, for a table cell that is drawn on one line.
     *
     * @param text the text.
     * @return the text on one line.
     */
    static String lineBreaksToSpaces(String text) {
        if (text.indexOf('\n') == -1 && text.indexOf('\r') == -1) {
            return text;
        }
        return text.replace("\r\n", " ").replace('\r', ' ').replace('\n', ' ');
    }

    // With open, a line that ends inside a quoted field returns null, for
    // readRecord to read on; without it the line is refused.
    private static String[] split(String line, String delimiter, boolean open) {
        if (delimiter.isEmpty()) {
            return new String[] {line};
        }
        // Every field is a substring of the line, as String.split makes them;
        // the one further copy is of a quoted field that holds a doubled quote.
        // BigTable reads every line of its file through here.
        List<String> fields = new ArrayList<String>();
        int i = 0;
        while (true) {
            if (i < line.length() && line.charAt(i) == '"') {
                i++;                            // The quote that opens the field
                int start = i;
                while (true) {
                    int quote = line.indexOf('"', i);
                    if (quote == -1) {
                        if (open) {
                            return null;
                        }
                        throw new IllegalArgumentException(
                                "A quoted field is not closed on this line of the data file: " + excerpt(line));
                    }
                    i = quote + 1;
                    if (i < line.length() && line.charAt(i) == '"') {
                        i++;                    // Two quotes stand for one; the closing quote is the first single one
                    } else {
                        break;                  // The quote that closes the field
                    }
                }
                // The text between the quotes, where every quote is doubled.
                // JDK 8's String.replace compiles a Pattern, so it runs only
                // for a field that holds one.
                String field = line.substring(start, i - 1);
                fields.add(field.indexOf("\"\"") == -1 ? field : field.replace("\"\"", "\""));
                if (i < line.length() && !line.startsWith(delimiter, i)) {
                    throw new IllegalArgumentException(
                            "A quoted field is followed by text on this line of the data file: " + excerpt(line));
                }
            } else {
                int end = line.indexOf(delimiter, i);
                if (end == -1) {
                    end = line.length();
                }
                fields.add(line.substring(i, end));
                i = end;
            }
            if (i == line.length()) {
                break;
            }
            i += delimiter.length();            // Step over the delimiter
            if (i == line.length()) {           // The line ends on a delimiter
                fields.add("");
                break;
            }
        }
        return fields.toArray(new String[] {});
    }

    // The start of the line, for the message of a file that cannot be read.
    private static String excerpt(String line) {
        return (line.length() <= 60) ? line : (line.substring(0, 60) + "...");
    }

    /**
     * Splits the text on runs of ASCII whitespace: space, tab, line feed,
     * vertical tab, form feed and carriage return; and, in text that is not
     * Chinese or Japanese, on U+3000 IDEOGRAPHIC SPACE too, which some Korean
     * input methods type between words. Chinese and Japanese keep it in their
     * words, as wide as a character, as in a name: in such text, and between
     * two Chinese or Japanese characters in other text, as in a Japanese name
     * in an English sentence. Empty tokens are dropped, so leading and
     * trailing whitespace yield no tokens.
     *
     * @param text the text.
     * @return the non-empty tokens.
     */
    static String[] splitOnWhitespace(String text) {
        // The scan is what split("\\s+") does, without compiling a Pattern for
        // every call; the other three ports have never used a regex here.
        List<String> tokens = new ArrayList<String>();
        boolean ideographic = text.indexOf(IDEOGRAPHIC_SPACE) >= 0 && !isCJK(text);
        int start = -1; // Where the word being read starts, or -1 between words
        int i = 0;
        while (i < text.length()) {
            char ch = text.charAt(i);
            int end = i + 1;
            if (ideographic && ch == IDEOGRAPHIC_SPACE) {
                // The whole run of them, decided once: a run kept in a word is
                // between two Chinese or Japanese characters.
                while (end < text.length() && text.charAt(end) == IDEOGRAPHIC_SPACE) {
                    end++;
                }
                if (start >= 0 && isChineseOrJapanese(text.codePointBefore(i))
                        && end < text.length() && isChineseOrJapanese(text.codePointAt(end))) {
                    i = end;
                    continue;
                }
            }
            if (isASCIIWhitespace(ch) || (ideographic && ch == IDEOGRAPHIC_SPACE)) {
                if (start >= 0) {
                    tokens.add(text.substring(start, i));
                    start = -1;
                }
            } else if (start < 0) {
                start = i;
            }
            i = end;
        }
        if (start >= 0) {
            tokens.add(text.substring(start));
        }
        return tokens.toArray(new String[] {});
    }

    static final char IDEOGRAPHIC_SPACE = '\u3000';

    // Returns true when the character at the start or the end of a text line
    // that is not Chinese or Japanese ends its words there: ASCII whitespace,
    // or U+3000 IDEOGRAPHIC SPACE, at which splitOnWhitespace splits such text
    // unless it is between two Chinese or Japanese characters, and at an end
    // of the text line it has no character on one side.
    static boolean isWordBreak(char ch) {
        return isASCIIWhitespace(ch) || ch == IDEOGRAPHIC_SPACE;
    }

    // The six characters that Java's \s matches: space, tab, line feed,
    // vertical tab, form feed and carriage return.
    static boolean isASCIIWhitespace(char ch) {
        return ch == ' ' || (ch >= '\t' && ch <= '\r');
    }

    // Returns true for a string that is null or empty, which is no value.
    static boolean isEmpty(String str) {
        return str == null || str.isEmpty();
    }

    // Returns true for a combining mark, Mn, Mc or Me, as Go's unicode.IsMark.
    static boolean isMark(int cp) {
        int type = UnicodeCategories.of(cp);
        return type == Character.NON_SPACING_MARK
                || type == Character.COMBINING_SPACING_MARK
                || type == Character.ENCLOSING_MARK;
    }

    // Returns true for the white space of Unicode, as Go's unicode.IsSpace:
    // tab, line feed, vertical tab, form feed, carriage return, space, U+0085,
    // U+00A0, and the space, line and paragraph separators above them, like
    // the ideographic space.
    static boolean isSpace(int cp) {
        if (cp <= 0xFF) {
            return cp == ' ' || (cp >= '\t' && cp <= '\r') || cp == 0x85 || cp == 0xA0;
        }
        int type = UnicodeCategories.of(cp);
        return type == Character.SPACE_SEPARATOR
                || type == Character.LINE_SEPARATOR
                || type == Character.PARAGRAPH_SEPARATOR;
    }

    // Returns true for the whitespace of Character.isWhitespace on any runtime:
    // on Java 8, of Unicode 6.2, it has U+180E, a format character since.
    static boolean isWhitespace(int cp) {
        return cp != 0x180E && Character.isWhitespace(cp);
    }

    // Returns the string without the white space that leads it and trails it,
    // as Go's strings.TrimSpace.
    static String trimSpace(String str) {
        int start = 0;
        int end = str.length();
        while (start < end && isSpace(str.codePointAt(start))) {
            start += Character.charCount(str.codePointAt(start));
        }
        while (end > start && isSpace(str.codePointBefore(end))) {
            end -= Character.charCount(str.codePointBefore(end));
        }
        return str.substring(start, end);
    }

    // Returns the words of the string, split on white space, joined by single
    // spaces, as strings.Join(strings.Fields(str), " ") in Go.
    static String joinFields(String str) {
        StringBuilder sb = new StringBuilder();
        int i = 0;
        while (i < str.length()) {
            int cp = str.codePointAt(i);
            if (isSpace(cp)) {
                i += Character.charCount(cp);
                continue;
            }
            if (sb.length() > 0) {
                sb.append(' ');
            }
            while (i < str.length() && !isSpace(str.codePointAt(i))) {
                sb.appendCodePoint(str.codePointAt(i));
                i += Character.charCount(str.codePointAt(i));
            }
        }
        return sb.toString();
    }

    /**
     * Returns true if more than half of the code points of the string are
     * Chinese or Japanese: CJK Unified Ideographs (3400-4DBF, 4E00-9FFF,
     * F900-FAFF, 20000-3FFFF), Hiragana (3040-309F) or Katakana (30A0-30FF).
     * Such a line breaks between its characters. Korean is not counted, on
     * purpose: it has spaces between its words, and breaks at them, keeping
     * its words whole (keep-all), as Korean documents mostly do; its
     * decomposed letters (Hangul Jamo, 1100-11FF) too, which a break between
     * would split a syllable.
     *
     * @param str the string.
     * @return true if the string is mostly Chinese or Japanese.
     */
    static boolean isCJK(String str) {
        int numOfCJK = 0;
        int i = 0;
        while (i < str.length()) {
            int ch = str.codePointAt(i);
            if (isChineseOrJapanese(ch)) {
                numOfCJK++;
            }
            i += Character.charCount(ch);
        }
        return numOfCJK > (str.codePointCount(0, str.length()) / 2);
    }

    // Returns true for a character that isCJK counts: a Han ideograph, or
    // Hiragana or Katakana.
    static boolean isChineseOrJapanese(int ch) {
        return (ch >= 0x4E00 && ch <= 0x9FFF) ||
                (ch >= 0x3400 && ch <= 0x4DBF) ||
                (ch >= 0xF900 && ch <= 0xFAFF) ||
                (ch >= 0x20000 && ch <= 0x3FFFF) ||
                (ch >= 0x3040 && ch <= 0x309F) ||
                (ch >= 0x30A0 && ch <= 0x30FF);
    }

    // The characters that do not start a line of Chinese or Japanese text: closing
    // brackets and quotes, punctuation, iteration marks, the prolonged sound mark
    // and small kana. And those that do not end one: opening brackets and quotes.
    private static final String NOT_AT_LINE_START =
            ")]},.:;!?、。，．・：；？！゛゜ヽヾゝゞ々〻ー‐゠–〜～）］｝」』】〕〉》〙〗〟’”｠»ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ";
    private static final String NOT_AT_LINE_END =
            "([{（［｛「『【〔〈《〘〖〝‘“｟«";

    /**
     * Returns where a full line of Chinese or Japanese text ends when the next
     * character does not fit on it, by the line breaking rules of these languages
     * (kinsoku shori): when the next character does not start a line, the one
     * before it moves to the next line with it, and so do opening brackets at the
     * end of the line. A line that has no other place to break ends where it is full.
     *
     * @param line the characters that fit on the line.
     * @param next the code point of the character that does not fit.
     * @return the length of the part of the line that stays on it.
     */
    static int cjkLineEnd(String line, int next) {
        int end = line.length();
        if (cannotStartLine(next)) {
            while (end > 0) {
                int ch = line.codePointBefore(end);
                end -= Character.charCount(ch);
                if (!cannotStartLine(ch)) {
                    break;
                }
            }
        }
        while (end > 0 && NOT_AT_LINE_END.indexOf(line.codePointBefore(end)) >= 0) {
            end -= Character.charCount(line.codePointBefore(end));
        }
        // A word in Latin letters or digits moves whole to the next line, unless
        // it fills the line.
        if (end > 0 && isLatinWordCharacter(line.codePointBefore(end))
                && isLatinWordCharacter(end < line.length() ? line.codePointAt(end) : next)) {
            int start = end;
            while (start > 0 && isLatinWordCharacter(line.codePointBefore(start))) {
                start -= Character.charCount(line.codePointBefore(start));
            }
            if (start > 0) {
                end = start;
            }
        }
        return (end > 0) ? end : line.length();
    }

    // Returns true for a letter or a digit of a word in Latin letters, up to the
    // end of Latin Extended-B.
    private static boolean isLatinWordCharacter(int ch) {
        return (ch >= '0' && ch <= '9') || (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z')
                || (ch >= 0x00C0 && ch <= 0x024F && ch != 0x00D7 && ch != 0x00F7);
    }

    // Returns true for a character that does not start a line of Chinese or
    // Japanese text: those of NOT_AT_LINE_START, and a combining mark, as the
    // dakuten U+3099, which stays with the letter before it.
    private static boolean cannotStartLine(int ch) {
        return NOT_AT_LINE_START.indexOf(ch) >= 0 || TextBlock.staysWithPrevious(ch);
    }
}

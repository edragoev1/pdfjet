/*
 * UtilTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.BufferedReader;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.StringReader;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Random;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Content and Util: reading text and binary files and streams. */
class UtilTest {
    @TempDir
    File tempDir;

    private File write(String name, byte[] bytes) throws IOException {
        File file = new File(tempDir, name);
        OutputStream out = new FileOutputStream(file);
        try {
            out.write(bytes);
        } finally {
            out.close();
        }
        return file;
    }

    @Test
    void ofTextFileReadsUtf8AndDropsAByteOrderMark() throws Exception {
        File file = write("bom.txt", "﻿hello\nwörld".getBytes(StandardCharsets.UTF_8));
        assertEquals("hello\nwörld", Content.ofTextFile(file.getPath()));
    }

    @Test
    void readLinesDropsAByteOrderMarkAndKeepsEmptyLines() throws Exception {
        File file = write("lines.txt", "﻿a\n\nb".getBytes(StandardCharsets.UTF_8));
        assertEquals(Arrays.asList("a", "", "b"), Content.linesOfTextFile(file.getPath()));
    }

    @Test
    void readingAMissingFileThrows() {
        String missing = new File(tempDir, "missing.txt").getPath();
        assertThrows(IOException.class, () -> Content.ofTextFile(missing));
        assertThrows(Exception.class, () -> Content.ofBinaryFile(missing));
    }

    @Test
    void getFromStreamReadsAStreamThatReturnsFewBytesAtATime() throws Exception {
        final byte[] data = new byte[10000];
        new Random(7).nextBytes(data);
        InputStream slow = new ByteArrayInputStream(data) {
            @Override
            public synchronized int read(byte[] b, int off, int len) {
                return super.read(b, off, Math.min(len, 3));
            }
        };
        assertArrayEquals(data, Content.getFromStream(slow));
        assertArrayEquals(data, Content.getFromStream(new ByteArrayInputStream(data), 17));
    }

    @Test
    void ofBinaryFileReadsTheBytes() throws Exception {
        byte[] data = {0, 1, 2, (byte) 0xFF};
        assertArrayEquals(data, Content.ofBinaryFile(write("data.bin", data).getPath()));
    }

    @Test
    void toHexStringWritesLowerCaseDigits() {
        assertEquals("00abff", Util.toHexString(new byte[] {0x00, (byte) 0xAB, (byte) 0xFF}));
    }

    @Test
    void splitCutsTheLineAtTheDelimiterAndKeepsTheEmptyFields() {
        assertArrayEquals(new String[] {"a", "b", "c"}, Util.split("a,b,c", ","));
        assertArrayEquals(new String[] {"", "a", ""}, Util.split(",a,", ","));
        assertArrayEquals(new String[] {""}, Util.split("", ","));
        assertArrayEquals(new String[] {"a", "b"}, Util.split("a||b", "||"));
        assertArrayEquals(new String[] {"a,b"}, Util.split("a,b", ""));
    }

    @Test
    void splitReadsAQuotedFieldAsRfc4180Does() {
        assertArrayEquals(new String[] {"Smith, John", "42"}, Util.split("\"Smith, John\",42", ","));
        assertArrayEquals(new String[] {"a\"b"}, Util.split("\"a\"\"b\"", ","));
        assertArrayEquals(new String[] {"", "x", ""}, Util.split("\"\",x,\"\"", ","));
        assertArrayEquals(new String[] {"one\ttwo", "three"}, Util.split("\"one\ttwo\"\tthree", "\t"));
    }

    @Test
    void splitLeavesTheQuotesOfAFieldThatDoesNotStartWithOne() {
        assertArrayEquals(new String[] {"5\" pipe", "b"}, Util.split("5\" pipe,b", ","));
        assertArrayEquals(new String[] {"a\"b\"c"}, Util.split("a\"b\"c", ","));
    }

    // Reads the first record of the text, as the data file readers do.
    private static String[] firstRecord(String text) throws IOException {
        UTF8.LineReader reader = new UTF8.LineReader(
                new ByteArrayInputStream(text.getBytes(StandardCharsets.UTF_8)));
        return Util.readRecord(reader.readLine(), reader, ",");
    }

    @Test
    void aQuotedFieldGoesOnOverItsLineBreaksAsSpaces() throws Exception {
        assertArrayEquals(new String[] {"a", "12 Main St Apt 4", "b"}, firstRecord(
                "a,\"12 Main St\nApt 4\",b\nnext,line"));
        assertArrayEquals(new String[] {"x\" y"}, firstRecord("\"x\"\"\ny\""));
        assertArrayEquals(new String[] {"a b", "c d"}, firstRecord("\"a\nb\",\"c\nd\""));
        assertArrayEquals(new String[] {"", " ", ""}, firstRecord(",\"\n\",\nnext"));
        assertArrayEquals(new String[] {"a", "b"}, firstRecord("a,b\n\"c\nd\""));
    }

    @Test
    void aQuotedFieldThatIsNeverClosedIsRefused() throws Exception {
        IllegalArgumentException end = assertThrows(IllegalArgumentException.class, () -> firstRecord("a,\"b\nc\nd"));
        assertEquals("A quoted field is not closed by the end of the data file: a,\"b\nc\nd", end.getMessage());
        StringBuilder text = new StringBuilder("\"a");
        for (int i = 0; i < Util.MAX_LINES_IN_RECORD; i++) {
            text.append("\nb");
        }
        IllegalArgumentException limit = assertThrows(IllegalArgumentException.class, () -> firstRecord(
                text.toString()));
        assertEquals("A quoted field is not closed within 10000 lines of the data file: "
                + text.substring(0, 60) + "...", limit.getMessage());
    }

    @Test
    void lineBreaksAreDrawnAsSpaces() {
        assertEquals("a b c d", Util.lineBreaksToSpaces("a\r\nb\rc\nd"));
        String plain = "no breaks";
        assertEquals(plain, Util.lineBreaksToSpaces(plain));
    }

    @Test
    void splitRefusesALineItCannotRead() {
        assertThrows(IllegalArgumentException.class, () -> Util.split("a,\"b,c", ","));
        assertThrows(IllegalArgumentException.class, () -> Util.split("\"a\"b,c", ","));
    }

    @Test
    void aLatinWordInALineOfChineseIsNotCut() {
        assertEquals(4, Util.cjkLineEnd("電郵或 W", "h".codePointAt(0)));
        assertEquals(4, Util.cjkLineEnd("電郵或 What", "s".codePointAt(0)));
        assertEquals(8, Util.cjkLineEnd("電郵或 What", "交".codePointAt(0)));
        assertEquals(8, Util.cjkLineEnd("WhatsApp", "x".codePointAt(0)));
        assertEquals(9, Util.cjkLineEnd("電郵或 What ", "s".codePointAt(0)));
        assertEquals(4, Util.cjkLineEnd("電郵或 12", "3".codePointAt(0)));
        for (String text : new String[] {"\u9FFF\u9FFE", "\u3400\u3401", "\uD860\uDEE2\uD860\uDEE3", "\uF900\uF901"}) {
            org.junit.jupiter.api.Assertions.assertTrue(Util.isCJK(text), text);
        }
    }

    @Test
    void noLineOfChineseOrJapaneseTextStartsWithAClosingMarkOrEndsWithAnOpeningOne() {
        assertEquals(3, Util.cjkLineEnd("あいう", "え".codePointAt(0)));
        assertEquals(2, Util.cjkLineEnd("あいう", "。".codePointAt(0)));    // う moves down with 。
        assertEquals(1, Util.cjkLineEnd("あい」", "。".codePointAt(0)));    // and so does 」
        assertEquals(2, Util.cjkLineEnd("あい「", "う".codePointAt(0)));    // 「 moves down
        assertEquals(1, Util.cjkLineEnd("中文", ','));
        assertEquals(1, Util.cjkLineEnd("」", "。".codePointAt(0)));        // no other place to break
        assertEquals(2, Util.cjkLineEnd("あいか", 0x3099));                 // か moves down with its dakuten
        assertEquals(3, Util.cjkLineEnd("あか\u3099", "う".codePointAt(0)));
        assertEquals(1, Util.cjkLineEnd("あか\u3099", "。".codePointAt(0))); // か and its dakuten move down with 。
    }

    @Test
    void ofTextFileReplacesWhatIsNotUtf8() throws Exception {
        // The bytes and the text they read as: the four ports replace the maximal
        // subparts of an ill formed UTF-8 sequence with U+FFFD, the substitution
        // the Unicode Standard recommends in section 3.9. The same table is in
        // the tests of the other three ports.
        String[][] cases = {
            {"68656C6C6F", "hello"},                                  // Hello
            {"77C3B6726C64", "w\u00F6rld"},                           // Wörld
            {"E697A5E69CAC", "\u65E5\u672C"},                         // 日本, Japanese
            {"F09F9880", "\uD83D\uDE00"},                             // A code point outside the plane
            {"EFBFBD", "\uFFFD"},                                     // The replacement character itself
            {"EFBFBE", "\uFFFE"},                                     // A noncharacter is well formed
            {"E28282", "\u2082"},                                     // Well formed, subscript two
            {"EDA080", "\uFFFD\uFFFD\uFFFD"},                         // An encoded surrogate, U+D800
            {"EDBFBF", "\uFFFD\uFFFD\uFFFD"},                         // U+DFFF
            {"EDA080EDB080", "\uFFFD\uFFFD\uFFFD\uFFFD\uFFFD\uFFFD"}, // An encoded surrogate pair
            {"EDA0", "\uFFFD\uFFFD"},                                 // Two bytes of an encoded surrogate
            {"ED", "\uFFFD"},
            {"C080", "\uFFFD\uFFFD"},                                 // The overlong encodings
            {"E08080", "\uFFFD\uFFFD\uFFFD"},
            {"F0828282", "\uFFFD\uFFFD\uFFFD\uFFFD"},
            {"F4908080", "\uFFFD\uFFFD\uFFFD\uFFFD"},                 // Past U+10FFFF
            {"F5808080", "\uFFFD\uFFFD\uFFFD\uFFFD"},
            {"FE", "\uFFFD"},
            {"FF", "\uFFFD"},
            {"80", "\uFFFD"},                                         // A byte of a sequence, alone
            {"BF", "\uFFFD"},
            {"C2", "\uFFFD"},                                         // A sequence cut short is one replacement,
            {"C2C2", "\uFFFD\uFFFD"},                                 // However many of its bytes are there
            {"E282", "\uFFFD"},
            {"E0A0", "\uFFFD"},
            {"F09080", "\uFFFD"},
            {"41C2", "A\uFFFD"},
            {"61EDA08062", "a\uFFFD\uFFFD\uFFFDb"},                   // Between well formed text
        };
        for (String[] item : cases) {
            File file = write("utf8.txt", hexBytes(item[0]));
            assertEquals(item[1], Content.ofTextFile(file.getPath()), item[0]);
        }
    }

    private static byte[] hexBytes(String hex) {
        byte[] bytes = new byte[hex.length() / 2];
        for (int i = 0; i < bytes.length; i++) {
            bytes[i] = (byte) Integer.parseInt(hex.substring(2 * i, 2 * i + 2), 16);
        }
        return bytes;
    }

    @Test
    void aLineReaderEndsTheLinesAsBufferedReaderDoesInBlocksOfAnySize() throws Exception {
        // A byte order mark, the three ends of line, empty lines, a line
        // longer than the block the reader reads, bytes that are not UTF-8,
        // and a last line with no end of line.
        StringBuilder longLine = new StringBuilder();
        for (int i = 0; i < 20000; i++) {
            longLine.append("0123456789");
        }
        java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
        bytes.write(new byte[] {(byte) 0xEF, (byte) 0xBB, (byte) 0xBF});
        bytes.write("one\ntwo\rthree\r\n\n\r\nd\u00e9j\u00e0 \u65e5\u672c\n".getBytes(StandardCharsets.UTF_8));
        bytes.write(longLine.toString().getBytes(StandardCharsets.UTF_8));
        bytes.write('\r');
        bytes.write(new byte[] {'a', (byte) 0xED, (byte) 0xA0, (byte) 0x80, 'b', (byte) 0xE6, (byte) 0x97, '\n'});
        bytes.write("last".getBytes(StandardCharsets.UTF_8));
        final byte[] data = bytes.toByteArray();
        String[] want = {"one", "two", "three", "", "", "d\u00e9j\u00e0 \u65e5\u672c", longLine.toString(),
                "a\ufffd\ufffd\ufffdb\ufffd", "last"};
        // A byte at a time puts each end of line and each sequence across the
        // end of a block.
        InputStream slow = new ByteArrayInputStream(data) {
            @Override
            public synchronized int read(byte[] b, int off, int len) {
                return super.read(b, off, Math.min(len, 1));
            }
        };
        for (InputStream stream : new InputStream[] {new ByteArrayInputStream(data), slow}) {
            UTF8.LineReader reader = new UTF8.LineReader(stream);
            reader.skipByteOrderMark();
            java.util.List<String> lines = new java.util.ArrayList<String>();
            String line;
            while ((line = reader.readLine()) != null) {
                lines.add(line);
            }
            assertEquals(Arrays.asList(want), lines);
        }
        // Without a byte order mark nothing is skipped.
        UTF8.LineReader reader = new UTF8.LineReader(new ByteArrayInputStream("ab".getBytes(StandardCharsets.UTF_8)));
        reader.skipByteOrderMark();
        assertEquals("ab", reader.readLine());
        assertEquals(null, reader.readLine());
    }

    // Korean written with U+3000 between its words splits there as at its
    // spaces; Japanese keeps U+3000 in its words, as in a name.
    @Test
    void koreanSplitsAtIdeographicSpaces() {
        String korean = "모든 국민은 인간으로서의 존엄과 가치를 가지며, 행복을 추구할 권리를 가진다.";
        assertArrayEquals(Util.splitOnWhitespace(korean), Util.splitOnWhitespace(korean.replace(' ', '\u3000')));
        assertArrayEquals(new String[] {"山田\u3000太郎"}, Util.splitOnWhitespace("山田\u3000太郎"));
    }

    // A Chinese or Japanese name in text that is mostly Latin keeps the U+3000
    // between its two parts, which is drawn as wide as a character; Korean in
    // such text still splits at it, as at a space.
    @Test
    void aJapaneseNameInLatinTextKeepsItsIdeographicSpace() {
        assertArrayEquals(new String[] {"Mr.", "山田\u3000太郎", "and", "김", "민준", "met", "at", "noon."},
                Util.splitOnWhitespace("Mr. 山田\u3000太郎 and 김\u3000민준 met at\u3000noon."));
        // Two of them between the parts of the name stay too; one at the end
        // of the name, with no character after it, is a space.
        assertArrayEquals(new String[] {"Mr.", "山田\u3000\u3000太郎", "called."},
                Util.splitOnWhitespace("Mr. 山田\u3000\u3000太郎\u3000 called."));
    }
}

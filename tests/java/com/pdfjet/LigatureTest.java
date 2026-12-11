/*
 * LigatureTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.Inflater;

import org.junit.jupiter.api.Test;

class LigatureTest {
    private static final String SERIF = "tests/fonts/SourceSerif4-Regular.ttf";
    private static final String PLEX = "tests/fonts/IBMPlexSans-Regular.otf";

    private static Font font(PDF pdf, String path) throws Exception {
        try (InputStream in = TestSupport.open(path)) {
            return new Font(pdf, in);
        }
    }

    // Returns the glyphs the text is drawn with, its ligatures drawn, or the
    // glyphs of its characters when it has none.
    private static int[] ligatedGIDs(Font font, String text) {
        List<Integer> gids = new ArrayList<Integer>();
        List<Ligatures.Glyph> glyphs = font.ligatedText(text);
        if (glyphs != null) {
            for (Ligatures.Glyph g : glyphs) {
                gids.add(g.gid);
            }
        } else {
            for (int i = 0; i < text.length(); ) {
                int c = text.codePointAt(i);
                i += Character.charCount(c);
                int gid = font.drawnGlyph(c);
                if (gid >= 0) {
                    gids.add(gid);
                }
            }
        }
        int[] result = new int[gids.size()];
        for (int i = 0; i < result.length; i++) {
            result[i] = gids.get(i);
        }
        return result;
    }

    // The glyphs of hb-shape --features=-kern,-calt,-clig,-ccmp,-locl,-mark,
    // -mkmk,-rlig,-dlig,-rclt: HarfBuzz with the liga feature alone
    @Test
    void ligaturesAsHarfBuzzDrawsThem() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font serif = font(pdf, SERIF).setLigatures(true);
        Font plex = font(pdf, PLEX).setLigatures(true);
        assertArrayEquals(new int[] {42, 422, 30, 32, 1, 28, 424, 48, 32, 41, 47, 1, 418, 42, 45, 31},
                ligatedGIDs(serif, "office affluent fjord"));
        assertArrayEquals(new int[] {417, 420, 52, 502, 417, 420, 35, 1, 419, 36, 34, 35, 47},
                ligatedGIDs(serif, "fifty-fifth flight"));
        assertArrayEquals(new int[] {2, 420, 32, 45, 50, 28, 45, 31},
                ligatedGIDs(serif, "Afterward"));
        assertArrayEquals(new int[] {424, 1, 422, 1, 421, 1, 417, 1, 419, 1, 420, 1, 418},
                ligatedGIDs(serif, "ffl ffi ff fi fl ft fj"));
        assertArrayEquals(new int[] {18, 7, 194, 4, 6, 993, 194, 7, 23, 28},
                ligatedGIDs(plex, "office fifty"));
    }

    // Off unless turned on, and off again: the text drawn with the glyphs of
    // its characters
    @Test
    void ligaturesOffByDefault() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = font(pdf, SERIF);
        assertNull(font.ligatedText("office"), "ligatures drawn without setLigatures(true)");
        font.setLigatures(true);
        assertNotNull(font.ligatedText("office"), "no ligature with setLigatures(true)");
        font.setLigatures(false);
        assertNull(font.ligatedText("office"), "ligatures drawn after setLigatures(false)");
    }

    // A character not drawn, as a soft hyphen, ends the run of a ligature,
    // and so do the letters of other scripts; marks are drawn as shaping
    // places them
    @Test
    void ligaturesWhereTheyAreNot() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = font(pdf, SERIF).setLigatures(true);
        for (String text : new String[] {"of­fice", "f‌i", "fí", "abc", ""}) {
            List<Ligatures.Glyph> glyphs = font.ligatedText(text);
            if (glyphs == null) {
                continue;
            }
            for (Ligatures.Glyph g : glyphs) {
                String part = text.substring(g.start, g.end);
                if (g.end - g.start > 1) {
                    assertFalse(part.contains("­") || part.contains("‌") || part.contains("́"),
                            text + ": a ligature over " + part);
                }
            }
        }
        // The soft hyphen: f, then fi
        assertArrayEquals(new int[] {42, 33, 417, 30, 32}, ligatedGIDs(font, "of­fice"));
    }

    // stringWidth and getFitChars measure the text as it is drawn: the
    // ligature's advance, not its letters'
    @Test
    void ligaturesMeasured() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = font(pdf, SERIF);
        font.setSize(10f);
        float without = font.stringWidth(10f, "office");
        font.setLigatures(true);
        float with = font.stringWidth(10f, "office");
        int units = 0;
        for (Ligatures.Glyph g : font.ligatedText("office")) {
            units += font.glyphAdvance(g.gid);
        }
        assertEquals((float) units * 10f / font.unitsPerEm, with, 0f);
        assertNotEquals(without, with, 0f, "the same width with ligatures as without");
        // "office" fits whole in its width; in the room of "o" and part of
        // the ffi, only "o"
        assertEquals(6, font.getFitChars("office", with));
        float o = font.stringWidth(10f, "o");
        assertEquals(1, font.getFitChars("office", o + 0.5f), "the ffi fits whole or not");
        float ffi = font.stringWidth(10f, "offi");
        assertEquals(4, font.getFitChars("office", ffi));
    }

    // Kerned with the letters around it as the font kerns its glyph
    @Test
    void ligaturesKerned() throws Exception {
        PDF pdf = TestSupport.newPDF();
        Font font = font(pdf, SERIF).setLigatures(true).setKernPairs(true);
        font.setSize(10f);
        List<Ligatures.Glyph> glyphs = font.ligatedText("Toffi");
        float want = (float) font.ligatedAdvance(glyphs) * 10f / font.unitsPerEm;
        assertEquals(want, font.stringWidth(10f, "Toffi"), 0f);
        Kerning k = font.kernTables.read(font);
        assertEquals(k.pair(glyphs.get(0).gid, glyphs.get(1).gid),
                font.glyphKerning(glyphs.get(0).gid, glyphs.get(1).gid),
                "the ligature's glyph not kerned as the font kerns it");
    }

    // Returns the streams of the PDF, inflated, one after the other.
    private static String inflated(byte[] doc) throws Exception {
        StringBuilder sb = new StringBuilder();
        Matcher m = Pattern.compile("stream\r?\n").matcher(TestSupport.latin1(doc));
        String text = TestSupport.latin1(doc);
        while (m.find()) {
            int start = m.end();
            int end = text.indexOf("endstream", start);
            if (end < 0) {
                break;
            }
            Inflater inflater = new Inflater();
            inflater.setInput(Arrays.copyOfRange(doc, start, end));
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[1 << 16];
            try {
                while (!inflater.finished()) {
                    int n = inflater.inflate(buf);
                    if (n == 0 && (inflater.needsInput() || inflater.needsDictionary())) {
                        break;
                    }
                    out.write(buf, 0, n);
                }
            } catch (java.util.zip.DataFormatException e) {
                continue;
            } finally {
                inflater.end();
            }
            sb.append(TestSupport.latin1(out.toByteArray()));
        }
        return sb.toString();
    }

    // The glyph of a ligature is copied as its letters, through the
    // ToUnicode map, and one drawn for other text than its first is in a
    // span of its own text
    @Test
    void ligaturesCopiedAsTheirLetters() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = font(pdf, SERIF).setLigatures(true);
        font.setSize(12f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextLine line = new TextLine(font, "office affluent ﬁ fifty");
        line.setLocation(50f, 50f);
        line.drawOn(page);
        pdf.complete();
        String streams = inflated(bos.toByteArray()).toLowerCase(Locale.ROOT);
        for (String want : new String[] {"<01a6> <006600660069>", "<01a8> <00660066006c>", "<01a1> <fb01>"}) {
            assertTrue(streams.contains(want), "no " + want + " in the ToUnicode map");
        }
        // U+FB01 was drawn first with the glyph of fi, which is copied as it:
        // the fi of fifty is in a span of its own text
        assertTrue(streams.contains("/actualtext <feff00660069>"), "no span of fi");
    }

    // The glyph of a ligature past the glyphs of the character map, where
    // fonts often put them, is copied as its letters too
    @Test
    void ligaturesPastTheCharacterMap() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Font font = font(pdf, SERIF).setLigatures(true);
        font.setSize(12f);
        font.unicodeOf = java.util.Arrays.copyOf(font.unicodeOf, 400); // The ligatures are glyphs 417 to 425
        TextLine line = new TextLine(font, "office");
        line.setLocation(50f, 50f);
        line.drawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.complete();
        String streams = inflated(bos.toByteArray()).toLowerCase(Locale.ROOT);
        assertTrue(streams.contains("<01a6> <006600660069>"), "the ffi past the character map not in the map");
    }
}   // End of LigatureTest.java

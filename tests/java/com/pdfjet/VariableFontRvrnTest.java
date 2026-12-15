/*
 * VariableFontRvrnTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

// The rvrn feature applied to an instance (FontInstancerRvrn): the glyphs
// Fraunces swaps at each value of its axes, as src/varrvrn_test.go has them,
// and the same bytes as Go's instances.
class VariableFontRvrnTest {
    // Fraunces, Google Fonts' variable .ttf, opsz 9 to 144, wght 100 to 900,
    // SOFT 0 to 100, WONK 0 to 1: its wonky h, m, n, s and & (glyphs 37, 43,
    // 45, 51, 60) become upright ones (38, 44, 46, 52, 61) when WONK is under
    // 0.5, and at its smallest optical sizes whatever WONK is
    private static final String FRAUNCES = "tests/fonts/Fraunces-Variable.ttf";
    private static final String FRAUNCES_ITALIC = "tests/fonts/Fraunces-Italic-Variable.ttf";

    private static byte[] instance(String path, Object... tagsAndValues) throws Exception {
        Map<String, Float> axes = new HashMap<>();
        for (int i = 0; i < tagsAndValues.length; i += 2) {
            axes.put((String) tagsAndValues[i], ((Number) tagsAndValues[i + 1]).floatValue());
        }
        return VariableFont.instanceFont(TestSupport.fontBytes(path), axes);
    }

    private static int glyph(byte[] font, char c) throws Exception {
        return new Font(TestSupport.newPDF(), font).unicodeToGID.get(c);
    }

    private static long fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h = (h ^ (b & 0xFF)) * 0x100000001b3L;
        }
        return h;
    }

    @Test
    void theGlyphsOfTheAxes() throws Exception {
        int[] wonky = {37, 43, 45, 51, 60, 29};
        int[] upright = {38, 44, 46, 52, 61, 29};
        Object[][] cases = {
            {new Object[] {"opsz", 72, "wght", 400, "WONK", 0}, upright},
            {new Object[] {"opsz", 72, "wght", 400, "WONK", 0.4}, upright},
            {new Object[] {"opsz", 72, "wght", 400, "WONK", 0.6}, wonky},
            {new Object[] {"opsz", 72, "wght", 400, "WONK", 1}, wonky},
            {new Object[] {"opsz", 72, "wght", 400}, wonky},
            {new Object[] {"opsz", 9, "wght", 400}, upright},
            {new Object[] {"opsz", 9, "wght", 900}, upright},
            {new Object[] {"opsz", 144, "wght", 100}, wonky},
            {new Object[] {"opsz", 144, "WONK", 0}, upright},
        };
        for (Object[] c : cases) {
            byte[] font = instance(FRAUNCES, (Object[]) c[0]);
            int[] want = (int[]) c[1];
            String chars = "hmns&a";
            for (int i = 0; i < chars.length(); i++) {
                assertEquals(want[i], glyph(font, chars.charAt(i)),
                        Arrays.toString((Object[]) c[0]) + " " + chars.charAt(i));
            }
        }
        assertEquals(583, glyph(instance(FRAUNCES, "WONK", 0), 'ñ')); // ñ, 577 when wonky
    }

    @Test
    void theBytesOfGo() throws Exception {
        // FNV-1a of Go's instances, of the same fonts and values
        Object[][] cases = {
            {FRAUNCES, new Object[] {"opsz", 72, "wght", 400, "WONK", 0}, 0x1ed1a6718b7a53c6L, 89668},
            {FRAUNCES, new Object[] {"opsz", 72, "wght", 400, "WONK", 1}, 0x4d971d4beba6dec0L, 80556},
            {FRAUNCES_ITALIC, new Object[] {"opsz", 9, "wght", 300}, 0xee402c7bf3b3e49dL, 113844},
        };
        for (Object[] c : cases) {
            byte[] font = instance((String) c[0], (Object[]) c[1]);
            assertEquals(c[3], font.length, Arrays.toString((Object[]) c[1]));
            assertEquals(c[2], fnv(font), Arrays.toString((Object[]) c[1]));
        }
    }

    @Test
    void theCmapStaysWhereRvrnSwapsNothing() throws Exception {
        byte[] font = TestSupport.fontBytes(FRAUNCES);
        byte[] instance = instance(FRAUNCES, "opsz", 72, "wght", 400, "WONK", 1);
        assertArrayEquals(table(font, "cmap"), table(instance, "cmap"));
    }

    // A cmap of format 12 whose 20,000 groups each map U+0020 to U+10FFFF, a
    // font made to be read for hours, is read once: each group maps only the
    // characters past those of the groups before it, as src/varrvrn_test.go
    @Test
    void aCmapOfRepeatedGroupsIsReadOnce() throws Exception {
        int groups = 20000;
        ByteBuffer cmap = ByteBuffer.allocate(28 + 12*groups);
        cmap.putShort((short) 0).putShort((short) 1).putShort((short) 3).putShort((short) 10).putInt(12);
        cmap.putShort((short) 12).putShort((short) 0).putInt(16 + 12*groups).putInt(0).putInt(groups);
        for (int i = 0; i < groups; i++) {
            cmap.putInt(0x20).putInt(0x10FFFF).putInt(0);
        }
        byte[] font = withCmap(TestSupport.fontBytes(FRAUNCES), cmap.array());
        Map<String, Float> axes = new HashMap<>();
        axes.put("WONK", 0f);
        long start = System.nanoTime();
        VariableFont.instanceFont(font, axes);
        long took = (System.nanoTime() - start) / 1000000;
        assertTrue(took < 10000, "the instance took " + took + " ms");
    }

    // A GSUB whose rvrn feature names 32,000 lookups, each of a subtable that
    // covers every glyph, which would pass over 65,535 glyphs 32,000 times, has
    // its rvrn left out: more work than its size allows
    @Test
    void anRvrnOfTooManyLookupsIsLeftOut() throws Exception {
        int lookups = 32000; // as many as the 16-bit offsets of the lookup list reach
        int featureList = 12;
        int feature = featureList + 8;
        int lookupList = feature + 4 + 2*lookups;
        int lookup = lookupList + 2 + 2*lookups;
        int subtable = lookup + 8;
        int coverage = subtable + 6;
        ByteBuffer gsub = ByteBuffer.allocate(coverage + 10);
        gsub.putShort((short) 1).putShort((short) 0).putShort((short) 10).putShort((short) featureList)
                .putShort((short) lookupList).putShort((short) 0);
        gsub.putShort((short) 1).put("rvrn".getBytes("ISO-8859-1")).putShort((short) (feature - featureList));
        gsub.putShort((short) 0).putShort((short) lookups);
        for (int i = 0; i < lookups; i++) {
            gsub.putShort((short) i);
        }
        gsub.putShort((short) lookups);
        for (int i = 0; i < lookups; i++) {
            gsub.putShort((short) (lookup - lookupList)); // every lookup the same
        }
        gsub.putShort((short) 1).putShort((short) 0).putShort((short) 1).putShort((short) (subtable - lookup));
        gsub.putShort((short) 1).putShort((short) (coverage - subtable)).putShort((short) 1);
        gsub.putShort((short) 2).putShort((short) 1).putShort((short) 0).putShort((short) 0xFFFF).putShort((short) 0);
        long start = System.nanoTime();
        assertThrows(IOException.class, () -> FontInstancerRvrn.substitutions(
                new FontInstancer.Sfnt(gsub.array()), new double[0], 0xFFFF));
        long took = (System.nanoTime() - start) / 1000000;
        assertTrue(took < 10000, "rvrn of " + lookups + " lookups took " + took + " ms");
    }

    // The font with its cmap table pointed at the table given, appended at its end
    private static byte[] withCmap(byte[] font, byte[] cmap) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(font);
        while (out.size() % 4 != 0) {
            out.write(0);
        }
        int at = out.size();
        out.write(cmap);
        ByteBuffer b = ByteBuffer.wrap(out.toByteArray());
        int n = b.getShort(4) & 0xFFFF;
        for (int i = 0; i < n; i++) {
            int r = 12 + 16*i;
            if (new String(font, r, 4, "ISO-8859-1").equals("cmap")) {
                b.putInt(r + 8, at).putInt(r + 12, cmap.length);
            }
        }
        return b.array();
    }

    // The table of the tag in a font
    private static byte[] table(byte[] font, String tag) throws Exception {
        FontInstancer.Sfnt f = new FontInstancer.Sfnt(font);
        long n = f.u16(4);
        for (int i = 0; i < n; i++) {
            long r = 12 + 16*i;
            String t = new String(font, (int) r, 4, "ISO-8859-1");
            if (t.equals(tag)) {
                return Arrays.copyOfRange(font, (int) f.u32(r + 8), (int) (f.u32(r + 8) + f.u32(r + 12)));
            }
        }
        return null;
    }
}

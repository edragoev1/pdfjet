/*
 * VariableFontRvrnTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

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

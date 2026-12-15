/*
 * VariableFontTest.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotSame;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import org.junit.jupiter.api.Test;

// The instances of variable fonts (FontInstancer, VariableFont): the same
// bytes as Go's InstanceFont, whose instances match fontTools'; the metrics,
// names and tables of an instance; a PDF drawn with two; what is refused;
// and the instances a VariableFont keeps.
class VariableFontTest {
    // IBM Plex Sans, Google Fonts' variable .ttf, wght 100 to 700, wdth 75 to
    // 100, with avar, MVAR and GPOS variations
    private static final String VARIABLE = "tests/fonts/IBMPlexSans-Variable.ttf";

    private static byte[] variableFont() throws IOException {
        return TestSupport.fontBytes(VARIABLE);
    }

    private static Map<String, Float> axes(Object... tagsAndValues) {
        Map<String, Float> axes = new HashMap<>();
        for (int i = 0; i < tagsAndValues.length; i += 2) {
            axes.put((String) tagsAndValues[i], ((Number) tagsAndValues[i + 1]).floatValue());
        }
        return axes;
    }

    private static byte[] instance(Object... tagsAndValues) throws IOException {
        return VariableFont.instanceFont(variableFont(), axes(tagsAndValues));
    }

    private static long fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h = (h ^ (b & 0xFF)) * 0x100000001b3L;
        }
        return h;
    }

    // The table of the tag in a font
    private static FontInstancer.Sfnt table(byte[] font, String tag) throws IOException {
        FontInstancer.Sfnt f = new FontInstancer.Sfnt(font);
        for (long i = 0; i < f.u16(4); i++) {
            long record = 12 + 16*i;
            if (new String(font, (int) record, 4, java.nio.charset.StandardCharsets.ISO_8859_1).equals(tag)) {
                long offset = f.u32(record + 8);
                return f.slice(offset, offset + f.u32(record + 12));
            }
        }
        return null;
    }

    private static String error(Callable<?> work) {
        try {
            work.call();
        } catch (Exception e) {
            return e.getMessage();
        }
        return "no error";
    }

    @Test
    void theBytesOfGo() throws Exception {
        // FNV-1a of Go's instances, of the same font and values; at wght 100 the
        // font's rvrn swaps the fraction slash and the naira and won signs
        Object[][] cases = {
            {new Object[] {"wght", 350}, 0x2c0b8f855c019283L, 320492},
            {new Object[] {"wght", 550, "wdth", 87.5}, 0x2d1d3dec195f5b08L, 320396},
            {new Object[] {"wght", 100}, 0x109469223de26d02L, 331780},
            {new Object[] {}, 0x6a6f289795f7ae43L, 320484},
        };
        for (Object[] c : cases) {
            byte[] font = instance((Object[]) c[0]);
            assertEquals(c[2], font.length, Arrays.toString((Object[]) c[0]));
            assertEquals(c[1], fnv(font), Arrays.toString((Object[]) c[0]));
        }
    }

    @Test
    void aValueOutsideTheAxisIsItsNearestEnd() throws Exception {
        assertArrayEquals(instance("wght", 100), instance("wght", 50));
    }

    @Test
    void theKerningIsThatOfTheInstance() throws Exception {
        // T and o, glyphs 49 and 18, kern -65 at the default and -61 at wght
        // 550 and wdth 87.5, as fontTools reads the instance's GPOS table
        assertEquals(-65, new Font(TestSupport.newPDF(), instance()).glyphKerning(49, 18));
        assertEquals(-61, new Font(TestSupport.newPDF(), instance("wght", 550, "wdth", 87.5)).glyphKerning(49, 18));
    }

    @Test
    void theMetricsOfMVARAndTheClasses() throws Exception {
        FontInstancer.Sfnt os2 = table(instance("wght", 350), "OS/2");
        assertEquals(350, os2.u16(4), "usWeightClass");
        assertEquals(514, os2.i16(86), "sxHeight, 516 at the default");
        assertEquals(4, table(instance("wdth", 87.5), "OS/2").u16(6), "usWidthClass");
    }

    @Test
    void theVariationsAndTheHintingLeftOut() throws Exception {
        byte[] font = instance("wght", 350);
        for (String tag : FontInstancer.DROP_FROM_INSTANCE) {
            assertEquals(null, table(font, tag), tag);
        }
    }

    @Test
    void thePostScriptName() throws Exception {
        Object[][] cases = {
            {new Object[] {"wght", 350}, "IBMPlexSansRoman_350wght"},
            {new Object[] {"wght", 550, "wdth", 87.5}, "IBMPlexSansRoman_550wght_87.5wdth"},
            {new Object[] {"wght", 700}, "IBMPlexSans-Bold"}, // A named instance
            {new Object[] {}, "IBMPlexSans-Regular"},
        };
        for (Object[] c : cases) {
            assertEquals(c[1], new Font(TestSupport.newPDF(), instance((Object[]) c[0])).getName());
        }
    }

    @Test
    void aFontOfTheKeptInstanceLeavesItAsItWas() throws Exception {
        // newFont gives Font the kept bytes themselves: a PDF drawn with it
        // must not change them for the next
        VariableFont vf = new VariableFont(variableFont());
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font light = vf.newFont(pdf, axes("wght", 350));
        new TextLine(light, "Weight 350, Hamburg").setLocation(50f, 50f).drawOn(page);
        pdf.complete();
        assertArrayEquals(instance("wght", 350), vf.instance(axes("wght", 350)));
    }

    @Test
    void twoInstancesDrawTextInAPDF() throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font light = new Font(pdf, instance("wght", 350));
        Font regular = new Font(pdf, instance());
        new TextLine(light, "Weight 350, a little lighter").setLocation(50f, 50f).drawOn(page);
        new TextLine(regular, "Weight 400, the default").setLocation(50f, 80f).drawOn(page);
        pdf.complete();
        String out = TestSupport.latin1(bos.toByteArray());
        for (String name : new String[] {"+IBMPlexSansRoman_350wght", "+IBMPlexSans-Regular"}) {
            assertTrue(out.contains(name), "no font " + name + " in the PDF");
        }
        assertTrue(light.stringWidth(12f, "Hamburg") < regular.stringWidth(12f, "Hamburg"));
    }

    @Test
    void refusals() throws Exception {
        byte[] font = variableFont();
        String e = error(() -> VariableFont.instanceFont(font, axes("wdht", 90)));
        assertTrue(e.contains("no axis wdht: its axes are wght, wdth"), e);
        assertThrows(IllegalArgumentException.class,
                () -> VariableFont.instanceFont(font, axes("wght", Float.NaN)));
        byte[] staticFont = TestSupport.fontBytes("tests/fonts/IBMPlexSans-Regular.ttf");
        e = error(() -> VariableFont.instanceFont(staticFont, axes("wght", 350)));
        assertTrue(e.contains("not a variable font: it has no fvar table"), e);
        assertThrows(IOException.class, () -> VariableFont.instanceFont("not a font".getBytes("UTF-8"), null));
        IOException cut = assertThrows(IOException.class,
                () -> VariableFont.instanceFont(Arrays.copyOf(font, 30000), null));
        assertTrue(cut.getMessage().contains("Invalid variable font"), cut.getMessage());
    }

    @Test
    void aCompositeGlyphInItselfRefused() throws Exception {
        byte[] font = variableFont(); // A copy of its own, to change
        FontInstancer.Sfnt loca = table(font, "loca");
        FontInstancer.Sfnt glyf = table(font, "glyf");
        int gid = 0;
        for (; ; gid++) {
            long start = 2*loca.u16(2L*gid);
            if (2*loca.u16(2L*gid + 2) > start && glyf.i16(start) < 0) {
                FontInstancer.putU16(font, glyf.start + (int) start + 12, gid); // Its first component: itself
                break;
            }
        }
        IOException e = assertThrows(IOException.class, () -> VariableFont.instanceFont(font, null));
        assertTrue(e.getMessage().contains("nested too deep, or in a loop"), "glyph " + gid + ": " + e.getMessage());
    }

    @Test
    void anyBytesRefusedOrMadeNeverAnotherException() throws Exception {
        // Bytes of the font changed here and there, as a fuzzer would: each an
        // instance or an exception that says what is wrong
        byte[] font = variableFont();
        long seed = 0x9e3779b97f4a7c15L;
        for (int run = 0; run < 200; run++) {
            byte[] bad = font.clone();
            for (int k = 0; k < 8; k++) {
                seed ^= seed << 13;
                seed ^= seed >>> 7;
                seed ^= seed << 17;
                bad[(int) Long.remainderUnsigned(seed, bad.length)] = (byte) (seed >>> 32);
            }
            try {
                VariableFont.instanceFont(bad, axes("wght", 350));
            } catch (IOException | IllegalArgumentException e) {
                // Refused, in words: an IllegalArgumentException where a
                // byte changed changes the tag of an axis, wght no more
            }
        }
    }

    @Test
    void aVariableFontMakesTheSameInstances() throws Exception {
        VariableFont vf = new VariableFont(variableFont());
        Object[][] cases = {{"wght", 350}, {"wght", 550, "wdth", 87.5}, {}};
        for (Object[] c : cases) {
            assertArrayEquals(instance(c), vf.instance(axes(c)), Arrays.toString(c));
        }
    }

    @Test
    void anInstanceKeptForRepeatedUse() throws Exception {
        VariableFont vf = new VariableFont(variableFont());
        byte[] first = vf.kept(axes("wght", 350));
        assertSame(first, vf.kept(axes("wght", 350)));
        // By the value in the axis's range: 50 is 100
        byte[] thin = vf.kept(axes("wght", 100));
        assertSame(thin, vf.kept(axes("wght", 50)));
        assertNotSame(first, thin);
        // instance returns a copy, which the caller may change
        byte[] copy = vf.instance(axes("wght", 350));
        assertNotSame(first, copy);
        copy[0] = 9;
        assertFalse(vf.kept(axes("wght", 350))[0] == 9);
    }

    // setCacheSize: 0 keeps none, a smaller size lets go of the ones used
    // least recently, and a size larger than 4 MB keeps more than 4 MB
    @Test
    void theSizeOfTheCacheSet() throws Exception {
        VariableFont vf = new VariableFont(variableFont());
        vf.kept(axes("wght", 120));
        vf.kept(axes("wght", 140));
        byte[] last = vf.kept(axes("wght", 160));
        assertSame(vf, vf.setCacheSize(last.length));
        assertEquals(1, vf.cachedCount());
        assertEquals(last.length, vf.cachedBytes());
        assertSame(last, vf.kept(axes("wght", 160)), "the one used last let go");
        vf.setCacheSize(0);
        vf.instance(axes("wght", 200));
        assertEquals(0, vf.cachedCount());
        assertEquals(0, vf.cachedBytes());
        vf.setCacheSize(-5);
        vf.instance(axes("wght", 200));
        assertEquals(0, vf.cachedCount());
        vf.setCacheSize(64 << 20);
        for (int w = 100; w <= 700; w += 25) {
            vf.instance(axes("wght", w));
        }
        assertEquals(25, vf.cachedCount());
        assertTrue(vf.cachedBytes() > VariableFont.CACHE_BYTES, "" + vf.cachedBytes());
    }

    @Test
    void theFileIsCopied() throws Exception {
        byte[] file = variableFont();
        VariableFont vf = new VariableFont(file);
        Arrays.fill(file, (byte) 0);
        assertArrayEquals(instance("wght", 350), vf.instance(axes("wght", 350)));
    }

    @Test
    void fourMegabytesKeptTheOnesUsedLast() throws Exception {
        VariableFont vf = new VariableFont(variableFont());
        byte[] thin = vf.kept(axes("wght", 100));
        for (int i = 0; i < 20; i++) {
            vf.kept(axes("wght", 130 + 30*i));
            vf.kept(axes("wght", 100)); // Used, so kept
        }
        assertTrue(vf.cachedBytes() <= VariableFont.CACHE_BYTES, "" + vf.cachedBytes());
        assertTrue(vf.cachedBytes() >= 10*320000, "" + vf.cachedBytes());
        assertSame(thin, vf.kept(axes("wght", 100)), "the one used last let go");
        byte[] w130 = vf.kept(axes("wght", 130)); // Let go long ago: made again, and kept
        assertTrue(vf.cachedBytes() <= VariableFont.CACHE_BYTES, "" + vf.cachedBytes());
        assertSame(w130, vf.kept(axes("wght", 130)));
        assertArrayEquals(instance("wght", 130), w130);
    }

    @Test
    void manyThreadsOneVariableFont() throws Exception {
        VariableFont vf = new VariableFont(variableFont());
        ExecutorService pool = Executors.newFixedThreadPool(8);
        try {
            List<Future<byte[]>> results = new ArrayList<>();
            for (int i = 0; i < 8; i++) {
                final int weight = 300 + 50*(i % 3);
                results.add(pool.submit(() -> vf.instance(axes("wght", weight))));
            }
            for (int i = 0; i < 8; i++) {
                assertArrayEquals(instance("wght", 300 + 50*(i % 3)), results.get(i).get());
            }
        } finally {
            pool.shutdown();
        }
    }

    @Test
    void theAxes() throws Exception {
        VariableFont vf = new VariableFont(variableFont());
        List<FontAxis> axes = vf.getAxes();
        assertEquals(2, axes.size());
        assertEquals("wght", axes.get(0).getTag());
        assertEquals(100f, axes.get(0).getMin());
        assertEquals(400f, axes.get(0).getDefault());
        assertEquals(700f, axes.get(0).getMax());
        assertEquals("wdth", axes.get(1).getTag());
        assertEquals(75f, axes.get(1).getMin());
        assertEquals(100f, axes.get(1).getDefault());
        assertEquals(100f, axes.get(1).getMax());
        assertThrows(IOException.class, () -> new VariableFont("not a font".getBytes("UTF-8")));
        String e = error(() -> vf.instance(axes("opsz", 12)));
        assertTrue(e.contains("no axis opsz"), e);
        PDF pdf = TestSupport.newPDF();
        assertEquals("IBMPlexSansRoman_350wght", vf.newFont(pdf, axes("wght", 350)).getName());
    }

    @Test
    void theValuesOfThePostScriptNameAsGoWritesThem() {
        assertEquals("350", FontInstancer.formatValue(350));
        assertEquals("87.5", FontInstancer.formatValue(87.5));
        assertEquals("12.3", FontInstancer.formatValue(FontInstancer.roundHalfAway(12.3f*100000.0) / 100000));
        assertEquals("-0", FontInstancer.formatValue(-0.0));
        assertEquals(3.0, FontInstancer.roundHalfAway(2.5));
        assertEquals(-3.0, FontInstancer.roundHalfAway(-2.5));
        assertEquals(0.0, FontInstancer.roundHalfAway(0.49999999999999994));
    }
}

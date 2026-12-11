/*
 * VariableFontCFF2Test.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

// The instances of variable fonts of CFF2 outlines (FontInstancerCFF2): the
// same bytes as Go's InstanceFont; the tables of an instance; a PDF drawn
// with two; what is refused; and the charstrings run and written again.
class VariableFontCFF2Test {
    // Source Sans 3 Italic, Adobe's variable .otf, of the axis wght 200..900,
    // with avar, HVAR, MVAR and GPOS variations
    private static final String CFF2_FONT = "tests/fonts/SourceSans3VF-Italic.otf";

    private static byte[] cff2Font() throws IOException {
        return TestSupport.fontBytes(CFF2_FONT);
    }

    private static Map<String, Float> wght(float value) {
        Map<String, Float> axes = new HashMap<>();
        axes.put("wght", value);
        return axes;
    }

    private static String sha256(byte[] bytes) throws Exception {
        StringBuilder hex = new StringBuilder();
        for (byte b : MessageDigest.getInstance("SHA-256").digest(bytes)) {
            hex.append(String.format("%02x", b & 0xFF));
        }
        return hex.toString();
    }

    // The table of the tag in a font
    private static FontInstancer.Sfnt table(byte[] font, String tag) throws IOException {
        FontInstancer.Sfnt f = new FontInstancer.Sfnt(font);
        for (long i = 0; i < f.u16(4); i++) {
            long record = 12 + 16*i;
            if (new String(font, (int) record, 4, StandardCharsets.ISO_8859_1).equals(tag)) {
                long offset = f.u32(record + 8);
                return f.slice(offset, offset + f.u32(record + 12));
            }
        }
        return null;
    }

    private static boolean contains(byte[] bytes, int length, String text) {
        return new String(bytes, 0, Math.min(length, bytes.length), StandardCharsets.ISO_8859_1).contains(text);
    }

    // The SHA-256 of the instances, those of Go's InstanceFont, whose every
    // outline has the operators of fontTools 4.69's at the same coordinates
    // and points no more than 0.5 from its, and whose every advance width is
    // its; every side bearing, and the bounds of the head table and of the
    // FontBBox, are those of the outlines
    @Test
    void theBytesOfGo() throws Exception {
        byte[] font = cff2Font();
        Object[][] cases = {
            {200f, "2edbf06af5aeb46ae2ff465b8955be4d4c69175e4e0bea46599b1a16d7f29b40"},
            {250f, "9624e0a2c1fd90a300292ed89cddce1a4b6f5ee5dd0838e8307f68c3440bfdbb"},
            {650f, "a18aaef67f4fb45aaaebf136aaa9f06f1c38dcc7da46f1dacb0f53fcf1e185e7"},
            {900f, "82662e09073b6ebb337eb48d6777cf04bfc2f8af85a1f2501a7f6d6316491d27"},
        };
        for (Object[] c : cases) {
            byte[] instance = VariableFont.instanceFont(font, wght((Float) c[0]));
            assertEquals(c[1], sha256(instance), "wght " + c[0]);
        }
    }

    @Test
    void theTables() throws Exception {
        byte[] instance = VariableFont.instanceFont(cff2Font(), wght(650));
        for (String tag : new String[] {"CFF ", "head", "hhea", "hmtx", "maxp", "cmap", "name", "OS/2", "post",
                "GPOS"}) {
            assertNotNull(table(instance, tag), "no " + tag + " table");
        }
        for (String tag : new String[] {"CFF2", "fvar", "avar", "HVAR", "MVAR", "STAT", "BASE"}) {
            assertNull(table(instance, tag), "a " + tag + " table");
        }
        assertTrue(contains(instance, instance.length, "SourceSans3Italic_650wght"),
                "no PostScript name of the instance");
        // A CID-keyed CFF, the PostScript name in its Name INDEX
        byte[] cff = table(instance, "CFF ").bytes();
        assertArrayEquals(new byte[] {1, 0, 4, 4}, Arrays.copyOf(cff, 4));
        assertTrue(contains(cff, 64, "SourceSans3Italic_650wght"));
        assertEquals("OTTO", new String(instance, 0, 4, StandardCharsets.ISO_8859_1), "the sfnt version");
        assertEquals(0, table(instance, "head").u16(50), "indexToLocFormat");
    }

    @Test
    void twoInstancesDrawTextInAPDF() throws Exception {
        VariableFont vf = new VariableFont(cff2Font());
        List<FontAxis> axes = vf.getAxes();
        assertEquals(1, axes.size());
        assertEquals("wght", axes.get(0).getTag());
        assertEquals(200f, axes.get(0).getMin());
        assertEquals(200f, axes.get(0).getDefault());
        assertEquals(900f, axes.get(0).getMax());
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PDF pdf = new PDF(bos);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font light = vf.newFont(pdf, wght(300));
        Font bold = vf.newFont(pdf, wght(650));
        Font[] fonts = {light, bold};
        for (int i = 0; i < fonts.length; i++) {
            fonts[i].setSize(12f);
            new TextLine(fonts[i], "Hamburgefonstiv").setLocation(50f, 50f + 20*i).drawOn(page);
        }
        pdf.complete();
        String out = TestSupport.latin1(bos.toByteArray());
        // 300 is the named instance Light, of the name the font gives it
        for (String name : new String[] {"+SourceSans3VF-LightItalic", "+SourceSans3Italic_650wght", "/FontFile3"}) {
            assertTrue(out.contains(name), "no " + name + " in the PDF");
        }
        assertTrue(light.stringWidth(12f, "Hamburg") < bold.stringWidth(12f, "Hamburg"));
        assertArrayEquals(VariableFont.instanceFont(cff2Font(), wght(650)), vf.instance(wght(650)));
    }

    @Test
    void refusals() throws Exception {
        byte[] font = cff2Font();
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class,
                () -> VariableFont.instanceFont(font, axis("wdth", 90)));
        assertTrue(e.getMessage().contains("no axis wdth: its axes are wght"), e.getMessage());
        // The table cut short: its tables are where they were, the CFF2
        // table's length in the directory is the bytes it still has
        byte[] cut = Arrays.copyOf(font, font.length - table(font, "CFF2").length / 2);
        IOException c = assertThrows(IOException.class, () -> VariableFont.instanceFont(cut, null));
        assertTrue(c.getMessage().contains("Invalid variable font"), c.getMessage());
    }

    private static Map<String, Float> axis(String tag, float value) {
        Map<String, Float> axes = new HashMap<>();
        axes.put(tag, value);
        return axes;
    }

    // A charstring run as the glyph of a CFF2 table of no subroutines, with
    // no blends, and its outline
    private static FontInstancerCFF2.CFF2Glyph charString(byte[] cs) throws IOException {
        FontInstancerCFF2.CFF2Font font = new FontInstancerCFF2.CFF2Font();
        font.t = new FontInstancer.Sfnt(cs);
        font.charStrings = new long[][] {{0, cs.length}};
        font.fds = new FontInstancerCFF2.FD[] {new FontInstancerCFF2.FD()};
        font.fdOf = new int[] {0};
        return new FontInstancerCFF2.Runner(font, 1 << 20).outline(0);
    }

    // The operands of a charstring, then the bytes of its operator
    private static byte[] cs(int[] operands, int... operator) {
        CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
        for (int v : operands) {
            FontInstancerCFF2.appendCFFInt(b, v);
        }
        for (int op : operator) {
            b.add(op);
        }
        return b.toBytes();
    }

    private static int[] ints(int... values) {
        return values;
    }

    private static byte[] cat(byte[]... parts) {
        CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
        for (byte[] part : parts) {
            b.add(part);
        }
        return b.toBytes();
    }

    private static long[] longs(int... values) {
        long[] a = new long[values.length];
        for (int i = 0; i < values.length; i++) {
            a[i] = values[i];
        }
        return a;
    }

    // Each operator of the path, its points as the Type 2 charstring format
    // (Technical Note #5177) describes them
    @Test
    void theOperatorsOfTheCharStrings() throws Exception {
        byte[] origin = cs(ints(0, 0), 21);
        Object[][] cases = {
            {"rmoveto rlineto", cat(cs(ints(10, 20), 21), cs(ints(5, 0, 0, 5), 5)),
                "MLL", ints(10, 20, 15, 20, 15, 25)},
            {"hmoveto hlineto", cat(cs(ints(10), 22), cs(ints(5, 6, 7), 6)),
                "MLLL", ints(10, 0, 15, 0, 15, 6, 22, 6)},
            {"vmoveto vlineto", cat(cs(ints(10), 4), cs(ints(5, 6), 7)),
                "MLL", ints(0, 10, 0, 15, 6, 15)},
            {"rrcurveto", cat(origin, cs(ints(1, 2, 3, 4, 5, 6), 8)),
                "MC", ints(0, 0, 1, 2, 4, 6, 9, 12)},
            {"hhcurveto of dy1", cat(origin, cs(ints(7, 1, 2, 3, 4), 27)),
                "MC", ints(0, 0, 1, 7, 3, 10, 7, 10)},
            {"vvcurveto of dx1", cat(origin, cs(ints(7, 1, 2, 3, 4), 26)),
                "MC", ints(0, 0, 7, 1, 9, 4, 9, 8)},
            {"hvcurveto, the last of dyf", cat(origin, cs(ints(1, 2, 3, 4, 5, 6, 7, 8, 9), 31)),
                "MCC", ints(0, 0, 1, 0, 3, 3, 3, 7, 3, 12, 9, 19, 17, 28)},
            {"vhcurveto", cat(origin, cs(ints(1, 2, 3, 4), 30)),
                "MC", ints(0, 0, 0, 1, 2, 4, 6, 4)},
            {"rcurveline", cat(origin, cs(ints(1, 2, 3, 4, 5, 6, 7, 8), 24)),
                "MCL", ints(0, 0, 1, 2, 4, 6, 9, 12, 16, 20)},
            {"rlinecurve", cat(origin, cs(ints(7, 8, 1, 2, 3, 4, 5, 6), 25)),
                "MLC", ints(0, 0, 7, 8, 8, 10, 11, 14, 16, 20)},
            {"flex", cat(origin, cs(ints(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 50), 12, 35)),
                "MCC", ints(0, 0, 1, 2, 4, 6, 9, 12, 16, 20, 25, 30, 36, 42)},
            {"hflex", cat(origin, cs(ints(1, 2, 3, 4, 5, 6, 7), 12, 34)),
                "MCC", ints(0, 0, 1, 0, 3, 3, 7, 3, 12, 3, 18, 0, 25, 0)},
            {"hflex1", cat(origin, cs(ints(1, 2, 3, 4, 5, 6, 7, 8, 9), 12, 36)),
                "MCC", ints(0, 0, 1, 2, 4, 6, 9, 6, 15, 6, 22, 14, 31, 0)},
            {"flex1, dx the larger", cat(origin, cs(ints(10, 1, 10, 1, 10, 1, 10, -1, 10, -1, 10), 12, 37)),
                "MCC", ints(0, 0, 10, 1, 20, 2, 30, 3, 40, 2, 50, 1, 60, 0)},
            {"flex1, dy the larger", cat(origin, cs(ints(1, 10, 1, 10, 1, 10, -1, 10, -1, 10, 10), 12, 37)),
                "MCC", ints(0, 0, 1, 10, 2, 20, 3, 30, 2, 40, 1, 50, 0, 60)},
            {"a line with no moveto starts at 0, 0", cs(ints(5, 5), 5), "ML", ints(0, 0, 5, 5)},
            {"stems and a hintmask of their bytes", cat(cs(ints(1, 2, 3, 4), 1), cs(ints(5, 6), 19, 0xff),
                cs(ints(10, 20), 21)), "M", ints(10, 20)},
            {"a fixed number, 16.16", cat(new byte[] {(byte) 255, 0, 2, (byte) 0x80, 0}, cs(ints(0), 21)),
                "M", ints(3, 0)},
        };
        for (Object[] c : cases) {
            FontInstancerCFF2.CFF2Glyph g = charString((byte[]) c[1]);
            assertEquals(c[2], g.ops(), (String) c[0]);
            assertArrayEquals(longs((int[]) c[3]), g.points(), (String) c[0]);
        }
    }

    // The charstring written again: the width, each moveto, and its lines and
    // curves under one operator, at most 48 operands to it
    @Test
    void theCharStringWritten() {
        FontInstancerCFF2.CFF2Glyph g = new FontInstancerCFF2.CFF2Glyph("MLLCM",
                10, 20, 15, 20, 15, 25, 16, 26, 17, 27, 18, 28, 0, 0);
        byte[] want = cat(cs(ints(500, 10, 20), 21), cs(ints(5, 0, 0, 5), 5), cs(ints(1, 1, 1, 1, 1, 1), 8),
                cs(ints(-18, -28), 21, 14));
        assertArrayEquals(want, charString(g, 500));
        StringBuilder ops = new StringBuilder("M");
        long[] points = new long[62];
        for (int i = 0; i < 30; i++) {
            ops.append('L');
            points[2 + 2*i] = i + 1;
        }
        byte[] cs = charString(new FontInstancerCFF2.CFF2Glyph(ops.toString(), points), 0);
        int rlinetos = 0;
        for (byte b : cs) {
            if (b == 5) {
                rlinetos++;
            }
        }
        assertEquals(2, rlinetos, "30 lines in rlinetos of 24 and 6");
    }

    // The charstring of the outline, appended to nothing
    private static byte[] charString(FontInstancerCFF2.CFF2Glyph g, long advance) {
        CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
        FontInstancerCFF2.appendCharString(b, g, advance);
        return b.toBytes();
    }

    @Test
    void blend() throws Exception {
        FontInstancerCFF2.Runner r = new FontInstancerCFF2.Runner(null, 1 << 20);
        r.scalars = new double[] {0.5, 0.25};
        // Two values, 100 and 200, the deltas of 100 (10, 40) and of 200 (-20, 8)
        double[] stack = {7, 100, 200, 10, 40, -20, 8, 2};
        System.arraycopy(stack, 0, r.stack, 0, stack.length);
        r.sp = stack.length;
        r.blend();
        assertEquals(3, r.sp);
        assertArrayEquals(new double[] {7, 115, 192}, Arrays.copyOf(r.stack, r.sp));
    }

    @Test
    void subroutinesAndTheirLimits() throws Exception {
        // A global subroutine 0, number -107 with the bias of 107, that moves
        byte[] call = cs(ints(-107), 29);
        byte[] data = cat(call, cs(ints(10, 20), 21));
        FontInstancerCFF2.CFF2Font font = new FontInstancerCFF2.CFF2Font();
        font.t = new FontInstancer.Sfnt(data);
        font.charStrings = new long[][] {{0, call.length}};
        font.globalSubrs = new long[][] {{call.length, data.length}};
        font.fds = new FontInstancerCFF2.FD[] {new FontInstancerCFF2.FD()};
        font.fdOf = new int[] {0};
        FontInstancerCFF2.CFF2Glyph g = new FontInstancerCFF2.Runner(font, 1 << 20).outline(0);
        assertEquals("M", g.ops(), "a global subroutine");
        assertArrayEquals(new long[] {10, 20}, g.points());
        // A subroutine that calls itself
        font.t = new FontInstancer.Sfnt(call);
        font.globalSubrs = new long[][] {{0, call.length}};
        FontInstancerCFF2.CFF2Font loop = font;
        IOException e = assertThrows(IOException.class, () -> new FontInstancerCFF2.Runner(loop, 1 << 20).outline(0));
        assertTrue(e.getMessage().contains("too deep"), e.getMessage());
        int[][] biases = {{0, 107}, {1239, 107}, {1240, 1131}, {33899, 1131}, {33900, 32768}};
        for (int[] c : biases) {
            assertEquals(c[1], FontInstancerCFF2.subrBias(c[0]), "the bias of " + c[0] + " subroutines");
        }
    }

    // The work of a whole font is limited, not only that of each glyph: a
    // glyph of a moveto and 30 lines, 31 operators and 31 points, needs 62
    // units
    @Test
    void theWorkOfTheFont() throws Exception {
        CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
        b.add(cs(ints(0, 0), 21));
        for (int i = 0; i < 30; i++) {
            b.add(cs(ints(1, 1), 5));
        }
        byte[] data = b.toBytes();
        FontInstancerCFF2.CFF2Font font = new FontInstancerCFF2.CFF2Font();
        font.t = new FontInstancer.Sfnt(data);
        font.charStrings = new long[][] {{0, data.length}};
        font.fds = new FontInstancerCFF2.FD[] {new FontInstancerCFF2.FD()};
        font.fdOf = new int[] {0};
        FontInstancerCFF2.CFF2Glyph g = new FontInstancerCFF2.Runner(font, 63).outline(0);
        assertEquals(31, g.opCount, "63 units of work");
        IOException e = assertThrows(IOException.class, () -> new FontInstancerCFF2.Runner(font, 50).outline(0));
        assertTrue(e.getMessage().contains("more work than its size"), e.getMessage());
    }

    @Test
    void bounds() {
        // A curve from 0,0 to 100,0 whose control points are at 0,100 and
        // 100,100 reaches 75 at its middle, not 100
        FontInstancerCFF2.CFF2Glyph g = new FontInstancerCFF2.CFF2Glyph("MC", 0, 0, 0, 100, 100, 100, 100, 0);
        assertArrayEquals(new double[] {0, 0, 100, 75}, FontInstancerCFF2.cff2Bounds(g));
    }

    @Test
    void realNumbers() throws Exception {
        for (double v : new double[] {0.001, -0.5, 1, 0, 1e-5, 123456.75, -2.25e10}) {
            CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
            FontInstancerCFF2.appendCFFReal(b, v);
            byte[] d = b.toBytes();
            long[] next = new long[1];
            double got = FontInstancerCFF2.readCFFReal(new FontInstancer.Sfnt(d), 1, next);
            assertEquals(v, got, String.valueOf(v));
            assertEquals(d.length, next[0], String.valueOf(v));
        }
        // As Go's strconv.FormatFloat(v, 'g', 8, 64) and math.Pow(10, n)
        assertEquals("0.001", FontInstancerCFF2.formatG8(0.001));
        assertEquals("1e-05", FontInstancerCFF2.formatG8(1e-5));
        assertEquals("-2.25e+10", FontInstancerCFF2.formatG8(-2.25e10));
        assertEquals("12345678", FontInstancerCFF2.formatG8(12345678.5));
        assertEquals("1.2345679e+08", FontInstancerCFF2.formatG8(123456789));
        assertEquals(1e22, FontInstancerCFF2.pow10(22));
        assertEquals(1 / 1e22, FontInstancerCFF2.pow10(-22));
        assertEquals(0.0, FontInstancerCFF2.pow10(-400));
    }
}

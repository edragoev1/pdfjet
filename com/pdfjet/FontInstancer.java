/*
 * FontInstancer.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The instances of variable fonts, as Go's varfont.go makes them: the same
 * bytes, for the same font and values. See VariableFont; those of fonts of
 * CFF2 outlines are FontInstancerCFF2's.
 *
 * Each offset read is checked, and reckoned in longs, so that none
 * overflows: a font cut short or made up is refused with an IOException of
 * the words "Invalid variable font", never an index out of bounds.
 */
final class FontInstancer {
    private FontInstancer() {
    }

    static IOException bad(String what) {
        return new IOException("Invalid variable font: " + what + ".");
    }

    // A table of a font, or the whole font, read with every offset checked
    static final class Sfnt {
        final byte[] b;
        final int start;
        final int length;

        Sfnt(byte[] b, int start, int length) {
            this.b = b;
            this.start = start;
            this.length = length;
        }

        Sfnt(byte[] b) {
            this(b, 0, b.length);
        }

        long len() {
            return length;
        }

        long u8(long at) throws IOException {
            if (at < 0 || at >= length) {
                throw bad("an offset outside its table");
            }
            return b[start + (int) at] & 0xFF;
        }

        long i8(long at) throws IOException {
            return (byte) u8(at);
        }

        long u16(long at) throws IOException {
            if (at < 0 || at > length - 2) {
                throw bad("an offset outside its table");
            }
            int i = start + (int) at;
            return ((b[i] & 0xFF) << 8) | (b[i + 1] & 0xFF);
        }

        long i16(long at) throws IOException {
            return (short) u16(at);
        }

        // The unsigned 32-bit number at the offset; one over 2^31, more than
        // any font has bytes, is an invalid font, as in Go
        long u32(long at) throws IOException {
            long v = (u16(at) << 16) | u16(at + 2);
            if (v > Integer.MAX_VALUE) {
                throw bad("an offset or a count too large");
            }
            return v;
        }

        long i32(long at) throws IOException {
            return (int) ((u16(at) << 16) | u16(at + 2));
        }

        double f2dot14(long at) throws IOException {
            return i16(at) / 16384.0;
        }

        double fixed(long at) throws IOException {
            return i32(at) / 65536.0;
        }

        Sfnt slice(long from, long to) throws IOException {
            if (from < 0 || to < from || to > length) {
                throw bad("a table or a record outside the font");
            }
            return new Sfnt(b, start + (int) from, (int) (to - from));
        }

        byte[] bytes() {
            return Arrays.copyOfRange(b, start, start + length);
        }
    }

    static long otRound(double v) {
        return (long) Math.floor(v + 0.5);
    }

    static final class Axis {
        String tag;
        double min;
        double defValue;
        double max;
        double value;       // The user's value, in the axis's range
        double normalized;  // In -1..1, after avar

        // The tag without the spaces that pad it to four letters
        String name() {
            int end = tag.length();
            while (end > 0 && tag.charAt(end - 1) == ' ') {
                end--;
            }
            return tag.substring(0, end);
        }
    }

    static final int ARGS_ARE_WORDS = 0x0001;
    static final int ARGS_ARE_XY_VALUES = 0x0002;
    static final int WE_HAVE_A_SCALE = 0x0008;
    static final int MORE_COMPONENTS = 0x0020;
    static final int WE_HAVE_AN_X_AND_Y_SCALE = 0x0040;
    static final int WE_HAVE_A_TWO_BY_TWO = 0x0080;
    static final int WE_HAVE_INSTRUCTIONS = 0x0100;
    static final int OVERLAP_COMPOUND = 0x0400;
    static final int SCALED_COMPONENT_OFFSET = 0x0800;

    // A glyph of the font: its contours, points and components are ranges of
    // the font's arrays of them
    static final class Glyph {
        int contours;   // -1 for a composite glyph, 0 for a glyph of no outline
        int endsStart;
        int endsCount;
        int pointsStart;
        int pointsCount;
        int componentsStart;
        int componentsCount;
        int xMin;
    }

    // What the instances of a font share: its file and tables, its glyphs,
    // their contours and flags, and their components but for their offsets,
    // which no instance changes
    static final class Shape {
        byte[] file;
        Map<String, int[]> tables = new HashMap<>();
        Glyph[] glyphs = new Glyph[0];
        int[] endPts = new int[0];
        boolean[] onCurve = new boolean[0];
        int[] componentFlags = new int[0];
        int[] componentGid = new int[0];
        int[] transformAt = new int[0];   // In the file: the scale or the 2x2 matrix
        int[] transformLength = new int[0];
        double[] a = new double[0];
        double[] b = new double[0];
        double[] c = new double[0];
        double[] d = new double[0];
        FontInstancerCFF2.CFF2Font cff2; // The CFF2 table of a variable .otf, null for a .ttf

        Sfnt table(String tag) {
            int[] r = tables.get(tag);
            return r == null ? null : new Sfnt(file, r[0], r[1] - r[0]);
        }

        Sfnt needed(String tag) throws IOException {
            Sfnt t = table(tag);
            if (t == null) {
                throw bad("no " + tag + " table");
            }
            return t;
        }
    }

    // What each instance moves: a copy of the font's points, the offsets or
    // point numbers of its components, and its metrics
    static final class Points {
        int[] x;
        int[] y;
        int[] arg1;
        int[] arg2;
        long[] advance;
        long[] lsb;

        Points copy() {
            Points p = new Points();
            p.x = x.clone();
            p.y = y.clone();
            p.arg1 = arg1.clone();
            p.arg2 = arg2.clone();
            p.advance = advance.clone();
            p.lsb = lsb.clone();
            return p;
        }
    }

    // A growable array of ints
    private static final class Ints {
        int[] a = new int[1024];
        int n;

        void add(int v) {
            if (n == a.length) {
                a = Arrays.copyOf(a, 2*n);
            }
            a[n++] = v;
        }

        int[] toArray() {
            return Arrays.copyOf(a, n);
        }
    }

    // The font read: its tables, axes checked, and glyphs
    static Shape parse(byte[] file, Points[] points) throws IOException {
        Shape shape = new Shape();
        shape.file = file;
        readTables(shape);
        if (shape.tables.containsKey("CFF2")) {
            if (!shape.tables.containsKey("fvar")) {
                throw new IOException("The font is not a variable font: it has no fvar table.");
            }
            for (String tag : new String[] {"head", "hhea", "hmtx", "maxp"}) {
                shape.needed(tag);
            }
            readAxes(shape, null); // Checks the axes
            points[0] = FontInstancerCFF2.readCFF2Metrics(shape);
            return shape;
        }
        if (!shape.tables.containsKey("fvar") || !shape.tables.containsKey("gvar")) {
            throw new IOException(
                    "The font is not a variable font: it has no fvar table, or neither a gvar nor a CFF2 table.");
        }
        for (String tag : new String[] {"head", "hhea", "hmtx", "maxp", "loca", "glyf"}) {
            shape.needed(tag);
        }
        readAxes(shape, null); // Checks the axes
        points[0] = readGlyphs(shape);
        return shape;
    }

    private static String tag(Sfnt t, long at) throws IOException {
        Sfnt s = t.slice(at, at + 4);
        return new String(s.b, s.start, 4, StandardCharsets.ISO_8859_1);
    }

    private static void readTables(Shape shape) throws IOException {
        Sfnt f = new Sfnt(shape.file);
        long version = f.len() >= 4 ? (f.u16(0) << 16) | f.u16(2) : 0;
        if (version != 0x00010000 && version != 0x74727565 && version != 0x4F54544F) {
            throw new IOException("Not a TrueType or OpenType font.");
        }
        long count = f.u16(4);
        for (long i = 0; i < count; i++) {
            long record = 12 + 16*i;
            String tag = tag(f, record);
            long offset = f.u32(record + 8);
            long length = f.u32(record + 12);
            if (length > f.len() - offset) {
                throw bad("the " + tag + " table outside the font");
            }
            f.slice(offset, offset + length);
            shape.tables.put(tag, new int[] {(int) offset, (int) (offset + length)});
        }
    }

    // The axes of the fvar table, at the values given: each in its range, an
    // axis not given at its default, and normalized (before avar)
    static Axis[] readAxes(Shape shape, Map<String, Float> values) throws IOException {
        Sfnt fvar = shape.needed("fvar");
        long axesOffset = fvar.u16(4);
        long count = fvar.u16(8);
        long size = fvar.u16(10);
        if (size < 20 || count == 0) {
            throw bad("an fvar table with no axes");
        }
        Axis[] axes = new Axis[(int) count];
        int used = 0;
        for (int i = 0; i < count; i++) {
            long record = axesOffset + i*size;
            Axis axis = new Axis();
            axis.tag = tag(fvar, record);
            axis.min = fvar.fixed(record + 4);
            axis.defValue = fvar.fixed(record + 8);
            axis.max = fvar.fixed(record + 12);
            if (axis.min > axis.defValue || axis.defValue > axis.max) {
                throw bad("the axis " + axis.tag + " has its default outside its range");
            }
            axis.value = axis.defValue;
            if (values != null && values.containsKey(axis.name())) {
                used++;
                Float v = values.get(axis.name());
                if (v == null || v.isNaN()) {
                    throw new IllegalArgumentException("The value of the axis " + axis.tag + " is not a number.");
                }
                axis.value = Math.min(Math.max((double) v, axis.min), axis.max);
            }
            if (axis.value < axis.defValue) {
                axis.normalized = (axis.value - axis.defValue) / (axis.defValue - axis.min);
            } else if (axis.value > axis.defValue) {
                axis.normalized = (axis.value - axis.defValue) / (axis.max - axis.defValue);
            }
            axes[i] = axis;
        }
        if (values != null && used < values.size()) {
            List<String> tags = new ArrayList<>();
            for (Axis axis : axes) {
                tags.add(axis.name());
            }
            TreeSet<String> unknown = new TreeSet<>();
            for (String tag : values.keySet()) {
                if (!tags.contains(tag)) {
                    unknown.add(String.valueOf(tag));
                }
            }
            throw new IllegalArgumentException("The font has no axis " + String.join(", ", unknown)
                    + ": its axes are " + String.join(", ", tags) + ".");
        }
        return axes;
    }

    // The normalized values mapped by the avar table, then rounded to 2.14,
    // as the deltas are reckoned with them
    static void applyAvar(Shape shape, Axis[] axes) throws IOException {
        Sfnt avar = shape.table("avar");
        if (avar != null) {
            if (avar.u16(0) != 1) {
                throw new IOException("The font's avar table is of version " + avar.u16(0)
                        + ": PDFjet reads version 1.");
            }
            if (avar.u16(6) != axes.length) {
                throw bad("an avar table not of the axes of the fvar table");
            }
            long at = 8;
            for (Axis axis : axes) {
                long count = avar.u16(at);
                double v = axis.normalized;
                double mapped = v;
                for (long j = 0; j < count; j++) {
                    double from = avar.f2dot14(at + 2 + 4*j);
                    double to = avar.f2dot14(at + 4 + 4*j);
                    if (v == from) {
                        mapped = to;
                        break;
                    }
                    if (v < from) {
                        if (j > 0) {
                            double fromBefore = avar.f2dot14(at + 4*j - 2);
                            double toBefore = avar.f2dot14(at + 4*j);
                            if (from > fromBefore) {
                                mapped = toBefore + (v - fromBefore)*(to - toBefore) / (from - fromBefore);
                            }
                        }
                        break;
                    }
                }
                axis.normalized = mapped;
                at += 2 + 4*count;
            }
        }
        for (Axis axis : axes) {
            axis.normalized = otRound(axis.normalized*16384) / 16384.0;
        }
    }

    private static Points readGlyphs(Shape shape) throws IOException {
        Sfnt head = shape.needed("head");
        Sfnt maxp = shape.needed("maxp");
        Sfnt hhea = shape.needed("hhea");
        Sfnt hmtx = shape.needed("hmtx");
        Sfnt loca = shape.needed("loca");
        Sfnt glyf = shape.needed("glyf");
        int numGlyphs = (int) maxp.u16(4);
        boolean longLoca = head.i16(50) == 1;
        long numMetrics = hhea.u16(34);
        if (numMetrics == 0) {
            throw bad("no horizontal metrics");
        }
        Points p = new Points();
        p.advance = new long[numGlyphs];
        p.lsb = new long[numGlyphs];
        shape.glyphs = new Glyph[numGlyphs];
        GlyphReader r = new GlyphReader(shape);
        for (int gid = 0; gid < numGlyphs; gid++) {
            if (gid < numMetrics) {
                p.advance[gid] = hmtx.u16(4L*gid);
                p.lsb[gid] = hmtx.i16(4L*gid + 2);
            } else {
                p.advance[gid] = p.advance[(int) numMetrics - 1];
                p.lsb[gid] = hmtx.i16(4*numMetrics + 2*(gid - numMetrics));
            }
            long start;
            long end;
            if (longLoca) {
                start = loca.u32(4L*gid);
                end = loca.u32(4L*gid + 4);
            } else {
                start = 2*loca.u16(2L*gid);
                end = 2*loca.u16(2L*gid + 2);
            }
            if (start == end) {
                shape.glyphs[gid] = new Glyph();
                continue;
            }
            shape.glyphs[gid] = r.read(glyf.slice(start, end));
        }
        r.finish(p);
        return p;
    }

    // Reads the glyphs into the font's arrays
    private static final class GlyphReader {
        final Shape shape;
        final Ints endPts = new Ints();
        final Ints x = new Ints();
        final Ints y = new Ints();
        final Ints flagsOf = new Ints();
        final Ints gid = new Ints();
        final Ints arg1 = new Ints();
        final Ints arg2 = new Ints();
        final Ints transformAt = new Ints();
        final Ints transformLength = new Ints();
        final List<double[]> abcd = new ArrayList<>();
        final List<Boolean> onCurve = new ArrayList<>();
        byte[] flags = new byte[256];

        GlyphReader(Shape shape) {
            this.shape = shape;
        }

        Glyph read(Sfnt g) throws IOException {
            Glyph glyph = new Glyph();
            glyph.contours = (int) g.i16(0);
            glyph.xMin = (int) g.i16(2);
            if (glyph.contours < 0) {
                glyph.contours = -1;
                glyph.componentsStart = gid.n;
                long at = 10;
                while (true) {
                    int f = (int) g.u16(at);
                    flagsOf.add(f);
                    gid.add((int) g.u16(at + 2));
                    at += 4;
                    if ((f & ARGS_ARE_WORDS) != 0 && (f & ARGS_ARE_XY_VALUES) != 0) {
                        arg1.add((int) g.i16(at));
                        arg2.add((int) g.i16(at + 2));
                        at += 4;
                    } else if ((f & ARGS_ARE_WORDS) != 0) {
                        arg1.add((int) g.u16(at));
                        arg2.add((int) g.u16(at + 2));
                        at += 4;
                    } else if ((f & ARGS_ARE_XY_VALUES) != 0) {
                        arg1.add((int) g.i8(at));
                        arg2.add((int) g.i8(at + 1));
                        at += 2;
                    } else {
                        arg1.add((int) g.u8(at));
                        arg2.add((int) g.u8(at + 1));
                        at += 2;
                    }
                    double[] m = {1, 0, 0, 1};
                    int size = 0;
                    if ((f & WE_HAVE_A_SCALE) != 0) {
                        size = 2;
                        m[0] = g.f2dot14(at);
                        m[3] = m[0];
                    } else if ((f & WE_HAVE_AN_X_AND_Y_SCALE) != 0) {
                        size = 4;
                        m[0] = g.f2dot14(at);
                        m[3] = g.f2dot14(at + 2);
                    } else if ((f & WE_HAVE_A_TWO_BY_TWO) != 0) {
                        size = 8;
                        m[0] = g.f2dot14(at);
                        m[1] = g.f2dot14(at + 2);
                        m[2] = g.f2dot14(at + 4);
                        m[3] = g.f2dot14(at + 6);
                    }
                    Sfnt transform = g.slice(at, at + size);
                    transformAt.add(transform.start);
                    transformLength.add(size);
                    abcd.add(m);
                    at += size;
                    if ((f & MORE_COMPONENTS) == 0) {
                        break;
                    }
                }
                glyph.componentsCount = gid.n - glyph.componentsStart;
                return glyph;
            }
            long n = 0;
            glyph.endsStart = endPts.n;
            for (long i = 0; i < glyph.contours; i++) {
                long end = g.u16(10 + 2*i);
                if (i > 0 && end < n) {
                    throw bad("a glyph whose contours end out of order");
                }
                endPts.add((int) end);
                n = end + 1;
            }
            glyph.endsCount = glyph.contours;
            long at = 12 + 2L*glyph.contours;
            at += g.u16(at - 2); // The instructions, left out
            if (flags.length < n) {
                flags = new byte[(int) n];
            }
            int count = 0;
            while (count < n) {
                byte f = (byte) g.u8(at);
                at++;
                flags[count++] = f;
                if ((f & 0x08) != 0) {
                    long repeat = g.u8(at);
                    at++;
                    for (long r = 0; r < repeat && count < n; r++) {
                        flags[count++] = f;
                    }
                }
            }
            glyph.pointsStart = x.n;
            glyph.pointsCount = (int) n;
            for (int i = 0; i < n; i++) {
                onCurve.add((flags[i] & 0x01) != 0);
            }
            long v = 0;
            for (int i = 0; i < n; i++) {
                int f = flags[i];
                if ((f & 0x02) != 0 && (f & 0x10) != 0) {
                    v += g.u8(at);
                    at++;
                } else if ((f & 0x02) != 0) {
                    v -= g.u8(at);
                    at++;
                } else if ((f & 0x10) == 0) {
                    v += g.i16(at);
                    at += 2;
                }
                x.add((int) v);
            }
            v = 0;
            for (int i = 0; i < n; i++) {
                int f = flags[i];
                if ((f & 0x04) != 0 && (f & 0x20) != 0) {
                    v += g.u8(at);
                    at++;
                } else if ((f & 0x04) != 0) {
                    v -= g.u8(at);
                    at++;
                } else if ((f & 0x20) == 0) {
                    v += g.i16(at);
                    at += 2;
                }
                y.add((int) v);
            }
            return glyph;
        }

        void finish(Points p) {
            shape.endPts = endPts.toArray();
            shape.onCurve = new boolean[onCurve.size()];
            for (int i = 0; i < shape.onCurve.length; i++) {
                shape.onCurve[i] = onCurve.get(i);
            }
            shape.componentFlags = flagsOf.toArray();
            shape.componentGid = gid.toArray();
            shape.transformAt = transformAt.toArray();
            shape.transformLength = transformLength.toArray();
            int n = abcd.size();
            shape.a = new double[n];
            shape.b = new double[n];
            shape.c = new double[n];
            shape.d = new double[n];
            for (int i = 0; i < n; i++) {
                double[] m = abcd.get(i);
                shape.a[i] = m[0];
                shape.b[i] = m[1];
                shape.c[i] = m[2];
                shape.d[i] = m[3];
            }
            p.x = x.toArray();
            p.y = y.toArray();
            p.arg1 = arg1.toArray();
            p.arg2 = arg2.toArray();
        }
    }

    // Nested components deeper than this are refused: a glyph in a loop of
    // components, or a font made up to exhaust the stack
    static final int MAX_COMPONENT_DEPTH = 16;

    // The points of all composite glyphs, gathered from their components, at
    // most: 105,386 in Alegreya, the most of the fonts it was checked with
    static final long MAX_COMPOSITE_POINTS = 1 << 21;

    // The deltas a gvar table may apply, per byte of it: 0.43 points a byte
    // in the fonts it was checked with
    static final long GVAR_WORK_PER_BYTE = 16;

    // The tables an instance leaves out: those of the variations, and those of
    // hinting, which an instance has not
    static final HashSet<String> DROP_FROM_INSTANCE = new HashSet<>(Arrays.asList(
            "fvar", "gvar", "avar", "HVAR", "VVAR", "MVAR", "STAT", "cvar", "fpgm", "prep", "cvt ", "gasp",
            "hdmx", "LTSH", "VDMX", "vhea", "vmtx", "VORG", "DSIG"));

    // An instance being made: the font's shape, and its points moved, or of
    // a font of CFF2 outlines its charstrings run (FontInstancerCFF2)
    static final class Instancer {
        final Shape shape;
        final Axis[] axes;
        final double[] coords;
        Points p;
        Glyph[] glyphs;         // The font's, or the instance's of a font of CFF2 outlines
        long[] pp1x;
        long[] pp2x;
        long[] bounds;          // Four for each glyph
        boolean[] outlined;
        boolean[] boundsDone;
        double[][][] composite; // The points of each glyph, its components' moved
        long compositePoints;

        Instancer(Shape shape, Map<String, Float> values) throws IOException {
            this.shape = shape;
            this.axes = readAxes(shape, values);
            this.glyphs = shape.glyphs;
            applyAvar(shape, axes);
            coords = new double[axes.length];
            for (int i = 0; i < axes.length; i++) {
                coords[i] = axes[i].normalized;
            }
        }

        byte[] instance() throws IOException {
            if (shape.cff2 != null) {
                return FontInstancerCFF2.instance(this);
            }
            moveGlyphs();
            TreeMap<String, byte[]> tables = new TreeMap<>();
            for (Map.Entry<String, int[]> e : shape.tables.entrySet()) {
                if (!DROP_FROM_INSTANCE.contains(e.getKey())) {
                    int[] r = e.getValue();
                    tables.put(e.getKey(), Arrays.copyOfRange(shape.file, r[0], r[1]));
                }
            }
            byte[][] glyfLoca = writeGlyphs();
            tables.put("glyf", glyfLoca[0]);
            tables.put("loca", glyfLoca[1]);
            tables.put("hmtx", writeHmtx());
            tables.put("head", writeHead());
            tables.put("hhea", writeHhea());
            tables.put("maxp", writeMaxp());
            patchMetrics(tables);
            Sfnt gpos = shape.table("GPOS");
            if (gpos != null) {
                tables.put("GPOS", patchGpos(gpos));
            }
            Sfnt name = shape.table("name");
            if (name != null) {
                tables.put("name", writeName(name));
            }
            byte[] cmap = FontInstancerRvrn.cmap(shape, coords);
            if (cmap != null) {
                tables.put("cmap", cmap);
            }
            return writeSfnt(tables);
        }

        private void moveGlyphs() throws IOException {
            int count = shape.glyphs.length;
            GvarReader reader = new GvarReader(shape.needed("gvar"), axes.length, count);
            pp1x = new long[count];
            pp2x = new long[count];
            for (int gid = 0; gid < count; gid++) {
                Glyph glyph = shape.glyphs[gid];
                int n = glyph.contours < 0 ? glyph.componentsCount : glyph.pointsCount;
                long p1 = glyph.xMin - p.lsb[gid];
                long p2 = p1 + p.advance[gid];
                if (!reader.deltas(gid, coords, shape, glyph, p, n + 4)) {
                    pp1x[gid] = p1;
                    pp2x[gid] = p2;
                    continue;
                }
                double[] dx = reader.dx;
                double[] dy = reader.dy;
                if (glyph.contours < 0) {
                    for (int i = 0; i < glyph.componentsCount; i++) {
                        int k = glyph.componentsStart + i;
                        if ((shape.componentFlags[k] & ARGS_ARE_XY_VALUES) != 0) {
                            p.arg1[k] = (int) otRound(p.arg1[k] + dx[i]);
                            p.arg2[k] = (int) otRound(p.arg2[k] + dy[i]);
                        }
                    }
                } else {
                    for (int i = 0; i < glyph.pointsCount; i++) {
                        int k = glyph.pointsStart + i;
                        p.x[k] = (int) otRound(p.x[k] + dx[i]);
                        p.y[k] = (int) otRound(p.y[k] + dy[i]);
                    }
                }
                pp1x[gid] = otRound(p1 + dx[n]);
                pp2x[gid] = otRound(p2 + dx[n + 1]);
            }
            bounds = new long[4*count];
            outlined = new boolean[count];
            boundsDone = new boolean[count];
            composite = new double[count][][];
            for (int gid = 0; gid < count; gid++) {
                glyphBounds(gid, 0);
            }
            for (int gid = 0; gid < count; gid++) {
                p.advance[gid] = Math.max(pp2x[gid] - pp1x[gid], 0);
                p.lsb[gid] = bounds[4*gid] - pp1x[gid];
                if (shape.glyphs[gid].contours == 0) {
                    p.lsb[gid] = -pp1x[gid];
                }
            }
        }

        // The bounding box of the glyph as written, and whether it has one: of
        // its points, or of its components' points moved and transformed
        private boolean glyphBounds(int gid, int depth) throws IOException {
            if (boundsDone[gid]) {
                return outlined[gid];
            }
            if (depth > MAX_COMPONENT_DEPTH) {
                throw bad("composite glyphs nested too deep, or in a loop");
            }
            Glyph glyph = shape.glyphs[gid];
            long[] b = new long[4];
            boolean has = false;
            if (glyph.contours > 0) {
                int k = glyph.pointsStart;
                b[0] = b[2] = p.x[k];
                b[1] = b[3] = p.y[k];
                for (int i = k; i < k + glyph.pointsCount; i++) {
                    b[0] = Math.min(b[0], p.x[i]);
                    b[2] = Math.max(b[2], p.x[i]);
                    b[1] = Math.min(b[1], p.y[i]);
                    b[3] = Math.max(b[3], p.y[i]);
                }
                has = true;
            } else if (glyph.contours < 0 && movedOnly(glyph)) {
                for (int k = glyph.componentsStart; k < glyph.componentsStart + glyph.componentsCount; k++) {
                    int child = shape.componentGid[k];
                    if (child >= shape.glyphs.length) {
                        throw bad("a component that is not a glyph of the font");
                    }
                    if (!glyphBounds(child, depth + 1)) {
                        continue;
                    }
                    long dx = p.arg1[k];
                    long dy = p.arg2[k];
                    long x0 = bounds[4*child] + dx;
                    long y0 = bounds[4*child + 1] + dy;
                    long x1 = bounds[4*child + 2] + dx;
                    long y1 = bounds[4*child + 3] + dy;
                    if (!has) {
                        b[0] = x0;
                        b[1] = y0;
                        b[2] = x1;
                        b[3] = y1;
                        has = true;
                        continue;
                    }
                    b[0] = Math.min(b[0], x0);
                    b[1] = Math.min(b[1], y0);
                    b[2] = Math.max(b[2], x1);
                    b[3] = Math.max(b[3], y1);
                }
            } else if (glyph.contours < 0) {
                double[][] points = glyphPoints(gid, depth);
                double[] xs = points[0];
                double[] ys = points[1];
                if (xs.length > 0) {
                    double xMin = xs[0];
                    double yMin = ys[0];
                    double xMax = xs[0];
                    double yMax = ys[0];
                    for (int i = 0; i < xs.length; i++) {
                        xMin = Math.min(xMin, xs[i]);
                        xMax = Math.max(xMax, xs[i]);
                        yMin = Math.min(yMin, ys[i]);
                        yMax = Math.max(yMax, ys[i]);
                    }
                    b[0] = otRound(xMin);
                    b[1] = otRound(yMin);
                    b[2] = otRound(xMax);
                    b[3] = otRound(yMax);
                    has = true;
                }
            }
            System.arraycopy(b, 0, bounds, 4*gid, 4);
            outlined[gid] = has;
            boundsDone[gid] = true;
            return has;
        }

        // Whether each component of the composite glyph is only moved, by an
        // offset: its box is then its component's, moved
        private boolean movedOnly(Glyph glyph) {
            for (int k = glyph.componentsStart; k < glyph.componentsStart + glyph.componentsCount; k++) {
                int f = shape.componentFlags[k];
                if ((f & ARGS_ARE_XY_VALUES) == 0
                        || (f & (WE_HAVE_A_SCALE | WE_HAVE_AN_X_AND_Y_SCALE | WE_HAVE_A_TWO_BY_TWO)) != 0) {
                    return false;
                }
            }
            return true;
        }

        // The points of the glyph, its components' transformed and moved
        private double[][] glyphPoints(int gid, int depth) throws IOException {
            if (composite[gid] != null) {
                return composite[gid];
            }
            if (depth > MAX_COMPONENT_DEPTH) {
                throw bad("composite glyphs nested too deep, or in a loop");
            }
            Glyph glyph = shape.glyphs[gid];
            double[] xs = new double[0];
            double[] ys = new double[0];
            int n = 0;
            if (glyph.contours >= 0) {
                n = glyph.pointsCount;
                xs = new double[n];
                ys = new double[n];
                for (int i = 0; i < n; i++) {
                    xs[i] = p.x[glyph.pointsStart + i];
                    ys[i] = p.y[glyph.pointsStart + i];
                }
            }
            if (glyph.contours < 0) {
                for (int k = glyph.componentsStart; k < glyph.componentsStart + glyph.componentsCount; k++) {
                    int child = shape.componentGid[k];
                    if (child >= shape.glyphs.length) {
                        throw bad("a component that is not a glyph of the font");
                    }
                    double[][] points = glyphPoints(child, depth + 1);
                    double[] cx = points[0];
                    double[] cy = points[1];
                    compositePoints += cx.length;
                    if (compositePoints > MAX_COMPOSITE_POINTS) {
                        throw bad("composite glyphs of too many points");
                    }
                    double a = shape.a[k];
                    double b = shape.b[k];
                    double c = shape.c[k];
                    double d = shape.d[k];
                    double dx;
                    double dy;
                    int f = shape.componentFlags[k];
                    if ((f & ARGS_ARE_XY_VALUES) != 0) {
                        double ox = p.arg1[k];
                        double oy = p.arg2[k];
                        if ((f & SCALED_COMPONENT_OFFSET) != 0) {
                            dx = a*ox + c*oy;
                            dy = b*ox + d*oy;
                        } else {
                            dx = ox;
                            dy = oy;
                        }
                    } else {
                        int p1 = p.arg1[k];
                        int p2 = p.arg2[k];
                        if (p1 >= n || p2 >= cx.length) {
                            throw bad("a component that matches a point it has not");
                        }
                        double x = cx[p2];
                        double y = cy[p2];
                        dx = xs[p1] - (a*x + c*y);
                        dy = ys[p1] - (b*x + d*y);
                    }
                    if (n + cx.length > xs.length) {
                        int size = Math.max(n + cx.length, 2*xs.length);
                        xs = Arrays.copyOf(xs, size);
                        ys = Arrays.copyOf(ys, size);
                    }
                    for (int i = 0; i < cx.length; i++) {
                        double x = cx[i];
                        double y = cy[i];
                        xs[n] = a*x + c*y + dx;
                        ys[n] = b*x + d*y + dy;
                        n++;
                    }
                }
            }
            double[][] points = {Arrays.copyOf(xs, n), Arrays.copyOf(ys, n)};
            composite[gid] = points;
            return points;
        }

        private byte[][] writeGlyphs() {
            Bytes loca = new Bytes(4*(shape.glyphs.length + 1));
            int[] glyfRange = shape.tables.get("glyf");
            Bytes glyf = new Bytes(glyfRange[1] - glyfRange[0]);
            GlyphBuffers buffers = new GlyphBuffers();
            for (int gid = 0; gid < shape.glyphs.length; gid++) {
                loca.u32(glyf.n);
                Glyph glyph = shape.glyphs[gid];
                if (glyph.contours == 0) {
                    continue;
                }
                glyf.u16(glyph.contours);
                for (int i = 0; i < 4; i++) {
                    glyf.u16(clampInt16(bounds[4*gid + i]));
                }
                if (glyph.contours < 0) {
                    for (int i = 0; i < glyph.componentsCount; i++) {
                        int k = glyph.componentsStart + i;
                        int f = shape.componentFlags[k];
                        int flags = f & ~WE_HAVE_INSTRUCTIONS;
                        if (i == 0) {
                            flags |= OVERLAP_COMPOUND;
                        }
                        if ((f & ARGS_ARE_XY_VALUES) != 0) {
                            flags |= ARGS_ARE_WORDS;
                        }
                        glyf.u16(flags);
                        glyf.u16(shape.componentGid[k]);
                        if ((f & ARGS_ARE_XY_VALUES) != 0) {
                            glyf.u16(clampInt16(p.arg1[k]));
                            glyf.u16(clampInt16(p.arg2[k]));
                        } else if ((f & ARGS_ARE_WORDS) != 0) {
                            glyf.u16(p.arg1[k]);
                            glyf.u16(p.arg2[k]);
                        } else {
                            glyf.add(p.arg1[k]);
                            glyf.add(p.arg2[k]);
                        }
                        glyf.add(shape.file, shape.transformAt[k], shape.transformLength[k]);
                    }
                } else {
                    buffers.appendSimpleGlyph(glyf, this, glyph);
                }
                while (glyf.n % 4 != 0) {
                    glyf.add(0);
                }
            }
            loca.u32(glyf.n);
            return new byte[][] {glyf.toArray(), loca.toArray()};
        }

        byte[] writeHmtx() {
            Bytes hmtx = new Bytes(4*p.advance.length);
            for (int gid = 0; gid < p.advance.length; gid++) {
                hmtx.u16(Math.min(p.advance[gid], 0xFFFF));
                hmtx.u16(clampInt16(p.lsb[gid]));
            }
            return hmtx.toArray();
        }

        byte[] writeHead() throws IOException {
            byte[] head = shape.needed("head").bytes();
            if (head.length < 54) {
                throw bad("a head table too short");
            }
            boolean first = true;
            long[] b = new long[4];
            for (int gid = 0; gid < glyphs.length; gid++) {
                if (glyphs[gid].contours == 0) {
                    continue;
                }
                if (first) {
                    System.arraycopy(bounds, 4*gid, b, 0, 4);
                    first = false;
                    continue;
                }
                b[0] = Math.min(b[0], bounds[4*gid]);
                b[1] = Math.min(b[1], bounds[4*gid + 1]);
                b[2] = Math.max(b[2], bounds[4*gid + 2]);
                b[3] = Math.max(b[3], bounds[4*gid + 3]);
            }
            for (int i = 0; i < 4; i++) {
                putU16(head, 36 + 2*i, clampInt16(b[i]));
            }
            putU16(head, 50, 1); // Long offsets in loca
            head[8] = head[9] = head[10] = head[11] = 0; // checkSumAdjustment, set by writeSfnt
            return head;
        }

        byte[] writeHhea() throws IOException {
            byte[] hhea = shape.needed("hhea").bytes();
            if (hhea.length < 36) {
                throw bad("an hhea table too short");
            }
            long advanceMax = 0;
            long minLsb = Long.MAX_VALUE;
            long minRsb = Long.MAX_VALUE;
            long maxExtent = Long.MIN_VALUE;
            for (int gid = 0; gid < glyphs.length; gid++) {
                advanceMax = Math.max(advanceMax, p.advance[gid]);
                if (glyphs[gid].contours == 0) {
                    continue;
                }
                long width = bounds[4*gid + 2] - bounds[4*gid];
                minLsb = Math.min(minLsb, p.lsb[gid]);
                minRsb = Math.min(minRsb, p.advance[gid] - p.lsb[gid] - width);
                maxExtent = Math.max(maxExtent, p.lsb[gid] + width);
            }
            if (minLsb == Long.MAX_VALUE) {
                minLsb = 0;
                minRsb = 0;
                maxExtent = 0;
            }
            putU16(hhea, 10, Math.min(advanceMax, 0xFFFF));
            putU16(hhea, 12, clampInt16(minLsb));
            putU16(hhea, 14, clampInt16(minRsb));
            putU16(hhea, 16, clampInt16(maxExtent));
            putU16(hhea, 34, glyphs.length);
            return hhea;
        }

        private byte[] writeMaxp() throws IOException {
            byte[] maxp = shape.needed("maxp").bytes();
            if (maxp.length >= 32) {
                putU16(maxp, 26, 0); // maxSizeOfInstructions
            }
            return maxp;
        }

        // The metrics of the MVAR table, the weight and width classes of OS/2
        // and the italic angle of post, of the instance
        void patchMetrics(Map<String, byte[]> tables) throws IOException {
            Sfnt mvar = shape.table("MVAR");
            if (mvar != null && mvar.len() >= 12) {
                long recordSize = mvar.u16(6);
                long count = mvar.u16(8);
                long storeOffset = mvar.u16(10);
                if (recordSize >= 8 && storeOffset != 0) {
                    ItemVarStore store = new ItemVarStore(mvar, storeOffset, coords);
                    for (long i = 0; i < count; i++) {
                        long record = 12 + i*recordSize;
                        Object[] field = MVAR_FIELDS.get(tag(mvar, record));
                        if (field == null) {
                            continue;
                        }
                        String table = (String) field[0];
                        int offset = (Integer) field[1];
                        byte[] t = tables.get(table);
                        if (t == null || offset + 2 > t.length) {
                            continue;
                        }
                        double delta = store.delta(mvar.u16(record + 4), mvar.u16(record + 6));
                        Sfnt s = new Sfnt(t);
                        // The win ascent and descent are unsigned
                        boolean unsigned = table.equals("OS/2") && (offset == 74 || offset == 76);
                        long value = unsigned ? s.u16(offset) : s.i16(offset);
                        putU16(t, offset, clampInt16(otRound(value + delta)));
                    }
                }
            }
            for (Axis axis : axes) {
                if (axis.tag.equals("wght")) {
                    byte[] os2 = tables.get("OS/2");
                    if (os2 != null && os2.length >= 6) {
                        putU16(os2, 4, Math.min(Math.max(otRound(axis.value), 1), 1000));
                    }
                } else if (axis.tag.equals("wdth")) {
                    byte[] os2 = tables.get("OS/2");
                    if (os2 != null && os2.length >= 8) {
                        putU16(os2, 6, widthClass(axis.value));
                    }
                } else if (axis.tag.equals("slnt")) {
                    byte[] post = tables.get("post");
                    if (post != null && post.length >= 8) {
                        long angle = otRound(axis.value*65536);
                        putU16(post, 4, (angle >> 16) & 0xFFFF);
                        putU16(post, 6, angle & 0xFFFF);
                    }
                }
            }
        }

        // The GPOS table with each value and anchor of a VariationIndex device
        // table moved by its delta, and the device let go
        byte[] patchGpos(Sfnt gpos) throws IOException {
            Sfnt gdef = shape.table("GDEF");
            if (gdef == null || gdef.len() < 18 || gdef.u16(0) != 1 || gdef.u16(2) < 3 || gdef.u32(14) == 0) {
                return gpos.bytes();
            }
            GposPatcher p = new GposPatcher(gpos.bytes(), new ItemVarStore(gdef, gdef.u32(14), coords));
            Sfnt t = new Sfnt(p.t);
            long lookups = t.u16(8);
            long count = t.u16(lookups);
            for (long i = 0; i < count; i++) {
                long lookup = lookups + t.u16(lookups + 2 + 2*i);
                long lookupType = t.u16(lookup);
                long subtables = t.u16(lookup + 4);
                for (long j = 0; j < subtables; j++) {
                    p.subtable(lookupType, lookup + t.u16(lookup + 6 + 2*j));
                }
            }
            return p.t;
        }

        // The name table with the PostScript name of the instance, and without
        // the names of languages given by a language tag
        byte[] writeName(Sfnt name) throws IOException {
            String psName = postScriptName(name);
            List<long[]> keys = new ArrayList<>();
            List<byte[]> texts = new ArrayList<>();
            long count = name.u16(2);
            long storage = name.u16(4);
            for (long i = 0; i < count; i++) {
                long r = 6 + 12*i;
                long[] key = {name.u16(r), name.u16(r + 2), name.u16(r + 4), name.u16(r + 6)};
                if (key[3] == 6 || key[2] >= 0x8000) {
                    continue;
                }
                long length = name.u16(r + 8);
                long offset = name.u16(r + 10);
                if (storage + offset + length > name.len()) {
                    continue; // A name outside the table is left out
                }
                keys.add(key);
                texts.add(name.slice(storage + offset, storage + offset + length).bytes());
            }
            keys.add(new long[] {1, 0, 0, 6});
            texts.add(psName.getBytes(StandardCharsets.ISO_8859_1));
            keys.add(new long[] {3, 1, 0x409, 6});
            texts.add(psName.getBytes(StandardCharsets.UTF_16BE));
            List<Integer> order = new ArrayList<>();
            for (int i = 0; i < keys.size(); i++) {
                order.add(i);
            }
            Collections.sort(order, (i, j) -> { // Stable
                long[] a = keys.get(i);
                long[] b = keys.get(j);
                for (int k = 0; k < 4; k++) {
                    if (a[k] != b[k]) {
                        return Long.compare(a[k], b[k]);
                    }
                }
                return 0;
            });
            Bytes out = new Bytes(256);
            out.u16(0);
            out.u16(order.size());
            out.u16(6 + 12L*order.size());
            Bytes strings = new Bytes(256);
            for (int i : order) {
                for (long v : keys.get(i)) {
                    out.u16(v);
                }
                byte[] text = texts.get(i);
                out.u16(text.length);
                out.u16(strings.n);
                strings.add(text, 0, text.length);
            }
            out.add(strings.a, 0, strings.n);
            return out.toArray();
        }

        // The PostScript name of the instance, as Adobe's Technical Note #5902
        // makes it: a named instance's own, else the font's prefix (name 25)
        // and the value and tag of each axis not at its default
        String postScriptName(Sfnt name) throws IOException {
            Sfnt fvar = shape.needed("fvar");
            long axisCount = axes.length;
            long instances = fvar.u16(12);
            long size = fvar.u16(14);
            long at = fvar.u16(4) + fvar.u16(8)*fvar.u16(10);
            if (size >= 6 + 4*axisCount) {
                for (long i = 0; i < instances; i++) {
                    long record = at + i*size;
                    boolean match = true;
                    for (int a = 0; a < axes.length; a++) {
                        if (fvar.fixed(record + 4 + 4L*a) != axes[a].value) {
                            match = false;
                            break;
                        }
                    }
                    if (match) {
                        String ps = nameString(name, fvar.u16(record + 4 + 4*axisCount));
                        if (!ps.isEmpty()) {
                            return ps;
                        }
                    }
                }
            }
            StringBuilder suffix = new StringBuilder();
            for (Axis axis : axes) {
                if (axis.value == axis.defValue) {
                    continue;
                }
                suffix.append('_').append(formatValue(roundHalfAway(axis.value*100000) / 100000)).append(axis.name());
            }
            if (suffix.length() == 0) {
                String ps = nameString(name, 6);
                if (!ps.isEmpty()) {
                    return ps;
                }
            }
            String prefix = nameString(name, 25);
            if (prefix.isEmpty()) {
                prefix = nameString(name, 6);
                if (prefix.endsWith("-Regular")) {
                    prefix = prefix.substring(0, prefix.length() - "-Regular".length());
                }
            }
            if (prefix.isEmpty()) {
                prefix = nameString(name, 1);
            }
            String whole = prefix + suffix;
            StringBuilder ps = new StringBuilder();
            for (int i = 0; i < whole.length(); ) {
                int c = whole.codePointAt(i);
                i += Character.charCount(c);
                if (c > ' ' && c < 0x7F && "[](){}<>/%".indexOf(c) < 0) {
                    ps.appendCodePoint(c);
                }
            }
            return ps.toString();
        }
    }

    // Go's math.Round: the nearest whole number, halves away from zero
    static double roundHalfAway(double x) {
        if (Double.isNaN(x) || Double.isInfinite(x)) {
            return x;
        }
        double t = x < 0 ? Math.ceil(x) : Math.floor(x);
        if (Math.abs(x - t) >= 0.5) {
            t += Math.copySign(1.0, x);
        }
        return t;
    }

    // The value as Go's strconv.FormatFloat(v, 'f', -1, 64) writes it: the
    // fewest digits that read back as it, no exponent, no ".0"
    static String formatValue(double v) {
        if (v == 0) {
            return 1 / v < 0 ? "-0" : "0";
        }
        return new BigDecimal(Double.toString(v)).stripTrailingZeros().toPlainString();
    }

    // The fields of the MVAR tags: their table and offset
    static final Map<String, Object[]> MVAR_FIELDS = new HashMap<>();

    static {
        Object[][] fields = {
            {"hasc", "OS/2", 68}, {"hdsc", "OS/2", 70}, {"hlgp", "OS/2", 72},
            {"hcla", "OS/2", 74}, {"hcld", "OS/2", 76},
            {"xhgt", "OS/2", 86}, {"cpht", "OS/2", 88},
            {"sbxs", "OS/2", 10}, {"sbys", "OS/2", 12}, {"sbxo", "OS/2", 14}, {"sbyo", "OS/2", 16},
            {"spxs", "OS/2", 18}, {"spys", "OS/2", 20}, {"spxo", "OS/2", 22}, {"spyo", "OS/2", 24},
            {"strs", "OS/2", 26}, {"stro", "OS/2", 28},
            {"hcrs", "hhea", 18}, {"hcrn", "hhea", 20}, {"hcof", "hhea", 22},
            {"undo", "post", 8}, {"unds", "post", 10},
        };
        for (Object[] f : fields) {
            MVAR_FIELDS.put((String) f[0], new Object[] {f[1], f[2]});
        }
    }

    // The usWidthClass nearest the width, in percent of the normal one
    static int widthClass(double percent) {
        double[] widths = {50, 62.5, 75, 87.5, 100, 112.5, 125, 150, 200};
        int c = 1;
        for (int i = 0; i < widths.length; i++) {
            if (Math.abs(percent - widths[i]) < Math.abs(percent - widths[c - 1])) {
                c = i + 1;
            }
        }
        return c;
    }

    // The deltas of the gvar table for one glyph at a time, in buffers used
    // again for each
    static final class GvarReader {
        final Sfnt t;
        final int axisCount;
        final long sharedTuples;
        final long sharedCount;
        final boolean longOffsets;
        final long dataStart;
        // What is left of the deltas the table may apply: a table made up to
        // apply many tuples to many points is refused, not worked through
        long work;
        double[] dx = new double[0];
        double[] dy = new double[0];
        double[] tx = new double[0];
        double[] ty = new double[0];
        boolean[] touched = new boolean[0];
        final Ints xs = new Ints();
        final Ints ys = new Ints();
        final Ints shared = new Ints();
        final Ints points = new Ints();
        final Ints refs = new Ints();
        final double[] peak;
        final double[] start;
        final double[] end;

        GvarReader(Sfnt t, int axisCount, int numGlyphs) throws IOException {
            if (t.u16(0) != 1) {
                throw bad("a gvar table of an unknown version");
            }
            this.t = t;
            this.axisCount = (int) t.u16(4);
            if (this.axisCount != axisCount) {
                throw bad("a gvar table not of the axes of the fvar table");
            }
            sharedCount = t.u16(6);
            sharedTuples = t.u32(8);
            if (t.u16(12) != numGlyphs) {
                throw bad("a gvar table not of the glyphs of the font");
            }
            longOffsets = (t.u16(14) & 1) != 0;
            dataStart = t.u32(16);
            work = GVAR_WORK_PER_BYTE*t.len() + (GVAR_WORK_PER_BYTE << 16);
            peak = new double[axisCount];
            start = new double[axisCount];
            end = new double[axisCount];
        }

        private Sfnt glyphData(int gid) throws IOException {
            long from;
            long to;
            if (longOffsets) {
                from = t.u32(20 + 4L*gid);
                to = t.u32(24 + 4L*gid);
            } else {
                from = 2*t.u16(20 + 2L*gid);
                to = 2*t.u16(22 + 2L*gid);
            }
            if (from >= to) {
                return null;
            }
            return t.slice(dataStart + from, dataStart + to);
        }

        private static double[] reset(double[] buffer, int n) {
            if (buffer.length < n) {
                return new double[n];
            }
            Arrays.fill(buffer, 0, n, 0.0);
            return buffer;
        }

        // The deltas of the glyph's n points (its points or components, then
        // the four phantom points) at the coordinates, in dx and dy: false if
        // the glyph has none
        boolean deltas(int gid, double[] coords, Shape shape, Glyph glyph, Points p, int n) throws IOException {
            Sfnt data = glyphData(gid);
            if (data == null) {
                return false;
            }
            long count = data.u16(0);
            boolean sharedPointNumbers = (count & 0x8000) != 0;
            count &= 0x0FFF;
            long at = data.u16(2); // The serialized data
            boolean sharedAll = false;
            shared.n = 0;
            if (sharedPointNumbers) {
                long[] r = readPackedPoints(data, at, shared);
                sharedAll = r[0] != 0;
                at = r[1];
            }
            dx = reset(dx, n);
            dy = reset(dy, n);
            long header = 4;
            for (long i = 0; i < count; i++) {
                long size = data.u16(header);
                long index = data.u16(header + 2);
                header += 4;
                if ((index & 0x8000) != 0) {
                    for (int a = 0; a < axisCount; a++) {
                        peak[a] = data.f2dot14(header + 2L*a);
                    }
                    header += 2L*axisCount;
                } else {
                    long s = index & 0x0FFF;
                    if (s >= sharedCount) {
                        throw bad("a tuple that is not one of the shared tuples");
                    }
                    for (int a = 0; a < axisCount; a++) {
                        peak[a] = t.f2dot14(sharedTuples + 2*(s*axisCount + a));
                    }
                }
                boolean intermediate = (index & 0x4000) != 0;
                if (intermediate) {
                    for (int a = 0; a < axisCount; a++) {
                        start[a] = data.f2dot14(header + 2L*a);
                        end[a] = data.f2dot14(header + 2L*(axisCount + a));
                    }
                    header += 4L*axisCount;
                }
                Sfnt tuple = data.slice(at, at + size);
                at += size;
                double scalar = tupleScalar(coords, peak, start, end, intermediate);
                if (scalar == 0) {
                    continue;
                }
                work -= n;
                if (work < 0) {
                    throw bad("a gvar table of more deltas than its size can hold");
                }
                long q = 0;
                boolean all = sharedAll;
                Ints pts = shared;
                if ((index & 0x2000) != 0) {
                    points.n = 0;
                    long[] r = readPackedPoints(tuple, q, points);
                    all = r[0] != 0;
                    q = r[1];
                    pts = points;
                }
                int deltaCount = all ? n : pts.n;
                q = readPackedDeltas(tuple, q, deltaCount, xs);
                readPackedDeltas(tuple, q, deltaCount, ys);
                if (all) {
                    for (int j = 0; j < n; j++) {
                        dx[j] += scalar*xs.a[j];
                        dy[j] += scalar*ys.a[j];
                    }
                    continue;
                }
                tx = reset(tx, n);
                ty = reset(ty, n);
                if (touched.length < n) {
                    touched = new boolean[n];
                } else {
                    Arrays.fill(touched, 0, n, false);
                }
                for (int j = 0; j < pts.n; j++) {
                    int point = pts.a[j];
                    if (point >= 0 && point < n) {
                        tx[point] = xs.a[j];
                        ty[point] = ys.a[j];
                        touched[point] = true;
                    }
                }
                if (glyph.contours > 0) {
                    inferDeltas(shape, glyph, p);
                }
                for (int j = 0; j < n; j++) {
                    dx[j] += scalar*tx[j];
                    dy[j] += scalar*ty[j];
                }
            }
            return true;
        }

        // The deltas of the points a tuple leaves out, inferred from those of
        // the points before and after them on their contour (IUP)
        private void inferDeltas(Shape shape, Glyph glyph, Points p) {
            int base = glyph.pointsStart;
            int from = 0;
            for (int c = 0; c < glyph.endsCount; c++) {
                int to = shape.endPts[glyph.endsStart + c];
                refs.n = 0;
                for (int i = from; i <= to; i++) {
                    if (touched[i]) {
                        refs.add(i);
                    }
                }
                if (refs.n > 0 && refs.n <= to - from) {
                    for (int r = 0; r < refs.n; r++) {
                        int ref = refs.a[r];
                        int next = refs.a[(r + 1) % refs.n];
                        for (int i = ref + 1; ; i++) {
                            if (i > to) {
                                i = from;
                            }
                            if (i == next) {
                                break;
                            }
                            tx[i] = inferDelta(p.x[base + i], p.x[base + ref], p.x[base + next], tx[ref], tx[next]);
                            ty[i] = inferDelta(p.y[base + i], p.y[base + ref], p.y[base + next], ty[ref], ty[next]);
                        }
                    }
                }
                from = to + 1;
            }
        }
    }

    static double inferDelta(long v, long v1, long v2, double d1, double d2) {
        if (v1 == v2) {
            return d1 == d2 ? d1 : 0;
        }
        if (v1 > v2) {
            long tv = v1;
            v1 = v2;
            v2 = tv;
            double td = d1;
            d1 = d2;
            d2 = td;
        }
        if (v <= v1) {
            return d1;
        }
        if (v >= v2) {
            return d2;
        }
        return d1 + (v - v1)*(d2 - d1) / (v2 - v1);
    }

    // The scalar of a tuple's deltas at the coordinates: 1 at its peak, 0
    // outside its region
    static double tupleScalar(double[] coords, double[] peak, double[] start, double[] end,
            boolean intermediate) {
        double scalar = 1;
        for (int a = 0; a < coords.length; a++) {
            double v = coords[a];
            double p = peak[a];
            if (p == 0 || v == p) {
                continue;
            }
            double lower = Math.min(0, p);
            double upper = Math.max(0, p);
            if (intermediate) {
                lower = start[a];
                upper = end[a];
                if (lower > p || p > upper || (lower < 0 && upper > 0)) {
                    continue; // An invalid region: the axis does not limit it
                }
            }
            if (v <= lower || v >= upper) {
                return 0;
            }
            if (v < p) {
                scalar = scalar*(v - lower) / (p - lower);
            } else {
                scalar = scalar*(upper - v) / (upper - p);
            }
        }
        return scalar;
    }

    // The packed point numbers at the offset, appended to points: whether
    // they are all the points (and none appended), and the offset after them
    static long[] readPackedPoints(Sfnt b, long at, Ints points) throws IOException {
        long count = b.u8(at);
        at++;
        if (count == 0) {
            return new long[] {1, at};
        }
        if ((count & 0x80) != 0) {
            count = ((count & 0x7F) << 8) | b.u8(at);
            at++;
        }
        long point = 0;
        int first = points.n;
        while (points.n - first < count) {
            long control = b.u8(at);
            at++;
            long run = (control & 0x7F) + 1;
            for (long j = 0; j < run && points.n - first < count; j++) {
                if ((control & 0x80) != 0) {
                    point += b.u16(at);
                    at += 2;
                } else {
                    point += b.u8(at);
                    at++;
                }
                points.add(point > Integer.MAX_VALUE ? Integer.MAX_VALUE : (int) point);
            }
        }
        return new long[] {0, at};
    }

    // The count packed deltas at the offset, in deltas: the offset after them
    static long readPackedDeltas(Sfnt b, long at, int count, Ints deltas) throws IOException {
        deltas.n = 0;
        while (deltas.n < count) {
            long control = b.u8(at);
            at++;
            long run = (control & 0x3F) + 1;
            for (long j = 0; j < run && deltas.n < count; j++) {
                switch ((int) (control & 0xC0)) {
                    case 0x80:
                        deltas.add(0);
                        break;
                    case 0x40:
                        deltas.add((int) b.i16(at));
                        at += 2;
                        break;
                    case 0xC0:
                        deltas.add((int) b.i32(at));
                        at += 4;
                        break;
                    default:
                        deltas.add((int) b.i8(at));
                        at++;
                        break;
                }
            }
        }
        return at;
    }

    // A growable array of bytes, written big-endian
    static final class Bytes {
        byte[] a;
        int n;

        Bytes(int capacity) {
            a = new byte[Math.max(capacity, 16)];
        }

        private void room(int more) {
            if (n + more > a.length) {
                a = Arrays.copyOf(a, Math.max(n + more, 2*a.length));
            }
        }

        void add(long v) {
            room(1);
            a[n++] = (byte) v;
        }

        void add(byte[] b, int from, int length) {
            room(length);
            System.arraycopy(b, from, a, n, length);
            n += length;
        }

        void u16(long v) {
            room(2);
            a[n++] = (byte) (v >> 8);
            a[n++] = (byte) v;
        }

        void u32(long v) {
            room(4);
            a[n++] = (byte) (v >> 24);
            a[n++] = (byte) (v >> 16);
            a[n++] = (byte) (v >> 8);
            a[n++] = (byte) v;
        }

        byte[] toArray() {
            return Arrays.copyOf(a, n);
        }
    }

    // The simple glyphs' flags and coordinates, packed
    static final class GlyphBuffers {
        byte[] flags = new byte[256];
        final Bytes xs = new Bytes(1024);
        final Bytes ys = new Bytes(1024);

        void appendSimpleGlyph(Bytes glyf, Instancer in, Glyph glyph) {
            Shape shape = in.shape;
            for (int c = 0; c < glyph.endsCount; c++) {
                glyf.u16(shape.endPts[glyph.endsStart + c]);
            }
            glyf.u16(0); // No instructions
            int n = glyph.pointsCount;
            if (flags.length < n) {
                flags = new byte[n];
            }
            xs.n = 0;
            ys.n = 0;
            long lastX = 0;
            long lastY = 0;
            for (int i = 0; i < n; i++) {
                int k = glyph.pointsStart + i;
                int f = shape.onCurve[k] ? 0x01 : 0;
                if (i == 0) {
                    f |= 0x40; // OVERLAP_SIMPLE
                }
                long dx = in.p.x[k] - lastX;
                long dy = in.p.y[k] - lastY;
                lastX = in.p.x[k];
                lastY = in.p.y[k];
                f |= packCoordinate(dx, 0x02, 0x10, xs);
                f |= packCoordinate(dy, 0x04, 0x20, ys);
                flags[i] = (byte) f;
            }
            for (int i = 0; i < n; ) {
                int repeat = 0;
                while (i + repeat + 1 < n && flags[i + repeat + 1] == flags[i] && repeat < 255) {
                    repeat++;
                }
                if (repeat > 0) {
                    glyf.add(flags[i] | 0x08);
                    glyf.add(repeat);
                } else {
                    glyf.add(flags[i]);
                }
                i += repeat + 1;
            }
            glyf.add(xs.a, 0, xs.n);
            glyf.add(ys.a, 0, ys.n);
        }
    }

    // The coordinate's delta packed, a byte or two, and its flags
    static int packCoordinate(long d, int shortFlag, int sameOrPositive, Bytes out) {
        if (d == 0) {
            return sameOrPositive;
        }
        if (d > -256 && d < 256) {
            out.add(Math.abs(d));
            return d > 0 ? shortFlag | sameOrPositive : shortFlag;
        }
        out.u16(clampInt16(d));
        return 0;
    }

    static long clampInt16(long v) {
        return Math.min(Math.max(v, Short.MIN_VALUE), Short.MAX_VALUE) & 0xFFFF;
    }

    static void putU16(byte[] b, int at, long v) {
        b[at] = (byte) (v >> 8);
        b[at + 1] = (byte) v;
    }

    // An item variation store, its deltas read once each
    static final class ItemVarStore {
        final Sfnt t;
        final long[] data; // The offsets of the item variation data
        final double[] scalars;
        final double[][] deltas;

        ItemVarStore(Sfnt t, long at, double[] coords) throws IOException {
            if (t.u16(at) != 1) {
                throw bad("an item variation store of an unknown format");
            }
            this.t = t;
            long regions = at + t.u32(at + 2);
            int count = (int) t.u16(at + 6);
            data = new long[count];
            for (int i = 0; i < count; i++) {
                data[i] = at + t.u32(at + 8 + 4L*i);
            }
            int axisCount = (int) t.u16(regions);
            if (axisCount != coords.length) {
                throw bad("a variation region list not of the axes of the fvar table");
            }
            int regionCount = (int) t.u16(regions + 2);
            double[] start = new double[axisCount];
            double[] peak = new double[axisCount];
            double[] end = new double[axisCount];
            scalars = new double[regionCount];
            for (int r = 0; r < regionCount; r++) {
                for (int a = 0; a < axisCount; a++) {
                    long record = regions + 4 + 6*((long) r*axisCount + a);
                    start[a] = t.f2dot14(record);
                    peak[a] = t.f2dot14(record + 2);
                    end[a] = t.f2dot14(record + 4);
                }
                scalars[r] = tupleScalar(coords, peak, start, end, true);
            }
            deltas = new double[count][];
        }

        double delta(long outer, long inner) throws IOException {
            if (outer >= data.length) {
                return 0;
            }
            int o = (int) outer;
            if (deltas[o] == null) {
                deltas[o] = new double[(int) t.u16(data[o])];
                Arrays.fill(deltas[o], Double.NaN);
            }
            if (inner >= deltas[o].length) {
                return 0;
            }
            int i = (int) inner;
            if (!Double.isNaN(deltas[o][i])) {
                return deltas[o][i];
            }
            double d = readDelta(o, inner);
            deltas[o][i] = d;
            return d;
        }

        private double readDelta(int outer, long inner) throws IOException {
            long d = data[outer];
            long itemCount = t.u16(d);
            long wordCount = t.u16(d + 2);
            boolean isLong = (wordCount & 0x8000) != 0;
            wordCount &= 0x7FFF;
            long regionCount = t.u16(d + 4);
            if (inner >= itemCount || wordCount > regionCount) {
                return 0;
            }
            long wordSize = isLong ? 4 : 2;
            long smallSize = isLong ? 2 : 1;
            long rowSize = wordCount*wordSize + (regionCount - wordCount)*smallSize;
            long at = d + 6 + 2*regionCount + inner*rowSize;
            double sum = 0;
            for (long k = 0; k < regionCount; k++) {
                long v;
                if (k < wordCount && isLong) {
                    v = t.i32(at);
                } else if (k < wordCount || isLong) {
                    v = t.i16(at);
                } else {
                    v = t.i8(at);
                }
                at += k < wordCount ? wordSize : smallSize;
                long region = t.u16(d + 6 + 2*k);
                if (region >= scalars.length) {
                    throw bad("an item variation of a region that is not in the list");
                }
                sum += scalars[(int) region]*v;
            }
            return sum;
        }
    }

    // The offsets in a value record of the values that have a device table,
    // and of their devices
    static final class ValueLayout {
        int count;
        final long[] value = new long[4];
        final long[] devices = new long[4];

        ValueLayout(long format) {
            long[] fields = new long[8];
            long offset = 0;
            for (int bit = 0; bit < 8; bit++) {
                if ((format & (1 << bit)) != 0) {
                    fields[bit] = offset;
                    offset += 2;
                }
            }
            for (int bit = 4; bit < 8; bit++) {
                if ((format & (1 << bit)) != 0 && (format & (1 << (bit - 4))) != 0) {
                    value[count] = fields[bit - 4];
                    devices[count] = fields[bit];
                    count++;
                }
            }
        }
    }

    static long valueRecordSize(long format) {
        return 2L*Long.bitCount(format & 0xFF);
    }

    // The GPOS table copied and its device tables applied, each subtable,
    // pair set and anchor once
    static final class GposPatcher {
        final byte[] t;
        final Sfnt s;
        final ItemVarStore store;
        final HashSet<Long> done = new HashSet<>();

        GposPatcher(byte[] t, ItemVarStore store) {
            this.t = t;
            this.s = new Sfnt(t);
            this.store = store;
        }

        private boolean once(long at) {
            return done.add(at);
        }

        void subtable(long lookupType, long at) throws IOException {
            if (!once(at)) {
                return;
            }
            if (lookupType == 9) {
                long extType = s.u16(at + 2);
                if (extType != 9) {
                    subtable(extType, at + s.u32(at + 4));
                }
            } else if (lookupType == 1) {
                long format = s.u16(at);
                long valueFormat = s.u16(at + 4);
                ValueLayout layout = new ValueLayout(valueFormat);
                if (layout.count == 0) {
                    return;
                }
                if (format == 1) {
                    value(at + 6, layout, at);
                } else if (format == 2) {
                    long size = valueRecordSize(valueFormat);
                    long count = s.u16(at + 6);
                    for (long i = 0; i < count; i++) {
                        value(at + 8 + i*size, layout, at);
                    }
                }
            } else if (lookupType == 2) {
                pairs(at);
            } else if (lookupType == 3) {
                long count = s.u16(at + 4);
                for (long i = 0; i < count; i++) {
                    long entry = s.u16(at + 6 + 4*i);
                    long exit = s.u16(at + 8 + 4*i);
                    if (entry != 0) {
                        anchor(at + entry);
                    }
                    if (exit != 0) {
                        anchor(at + exit);
                    }
                }
            } else if (lookupType == 4 || lookupType == 6) {
                long classCount = s.u16(at + 6);
                markArray(at + s.u16(at + 8));
                long bases = at + s.u16(at + 10);
                long count = s.u16(bases)*classCount;
                for (long i = 0; i < count; i++) {
                    long anchor = s.u16(bases + 2 + 2*i);
                    if (anchor != 0) {
                        anchor(bases + anchor);
                    }
                }
            } else if (lookupType == 5) {
                long classCount = s.u16(at + 6);
                markArray(at + s.u16(at + 8));
                long ligatures = at + s.u16(at + 10);
                long count = s.u16(ligatures);
                for (long i = 0; i < count; i++) {
                    long attach = ligatures + s.u16(ligatures + 2 + 2*i);
                    if (!once(attach)) {
                        continue;
                    }
                    long anchors = s.u16(attach)*classCount;
                    for (long k = 0; k < anchors; k++) {
                        long anchor = s.u16(attach + 2 + 2*k);
                        if (anchor != 0) {
                            anchor(attach + anchor);
                        }
                    }
                }
            }
        }

        private void pairs(long at) throws IOException {
            long format = s.u16(at);
            long format1 = s.u16(at + 4);
            long format2 = s.u16(at + 6);
            long size1 = valueRecordSize(format1);
            long size2 = valueRecordSize(format2);
            ValueLayout layout1 = new ValueLayout(format1);
            ValueLayout layout2 = new ValueLayout(format2);
            if (layout1.count == 0 && layout2.count == 0) {
                return;
            }
            if (format == 1) {
                long sets = s.u16(at + 8);
                for (long i = 0; i < sets; i++) {
                    // The device offsets of a pair set's records are from the set
                    long set = at + s.u16(at + 10 + 2*i);
                    if (!once(set)) {
                        continue;
                    }
                    long count = s.u16(set);
                    for (long j = 0; j < count; j++) {
                        long record = set + 2 + j*(2 + size1 + size2);
                        value(record + 2, layout1, set);
                        value(record + 2 + size1, layout2, set);
                    }
                }
            } else if (format == 2) {
                long records = s.u16(at + 12)*s.u16(at + 14);
                for (long i = 0; i < records; i++) {
                    long record = at + 16 + i*(size1 + size2);
                    value(record, layout1, at);
                    value(record + size1, layout2, at);
                }
            }
        }

        private void markArray(long at) throws IOException {
            if (!once(at)) {
                return;
            }
            long count = s.u16(at);
            for (long i = 0; i < count; i++) {
                long anchor = s.u16(at + 4 + 4*i);
                if (anchor != 0) {
                    anchor(at + anchor);
                }
            }
        }

        private void anchor(long at) throws IOException {
            if (!once(at) || s.u16(at) != 3) {
                return;
            }
            for (int i = 0; i < 2; i++) {
                long device = s.u16(at + 6 + 2*i);
                if (device != 0) {
                    patch(at + 2 + 2*i, at + 6 + 2*i, at + device);
                }
            }
        }

        private void value(long at, ValueLayout layout, long base) throws IOException {
            for (int i = 0; i < layout.count; i++) {
                long device = s.u16(at + layout.devices[i]);
                if (device != 0) {
                    patch(at + layout.value[i], at + layout.devices[i], base + device);
                }
            }
        }

        // The value moved by the delta of its VariationIndex table, and the
        // device offset made null; a device table of hinting is left as it is
        private void patch(long value, long deviceOffset, long device) throws IOException {
            long len = t.length;
            if (device < 0 || device > len - 6 || value > len - 2 || deviceOffset > len - 2) {
                throw bad("a device table outside the GPOS table");
            }
            int dv = (int) device;
            if ((t[dv + 4] & 0xFF) != 0x80 || t[dv + 5] != 0) {
                return; // A device table of the hinting
            }
            long outer = ((t[dv] & 0xFF) << 8) | (t[dv + 1] & 0xFF);
            long inner = ((t[dv + 2] & 0xFF) << 8) | (t[dv + 3] & 0xFF);
            int vi = (int) value;
            long v = (short) (((t[vi] & 0xFF) << 8) | (t[vi + 1] & 0xFF));
            putU16(t, vi, clampInt16(otRound(v + store.delta(outer, inner))));
            putU16(t, (int) deviceOffset, 0);
        }
    }

    // The name of the ID in the name table: of Windows in English, else of
    // the Mac
    static String nameString(Sfnt name, long nameID) throws IOException {
        long count = name.u16(2);
        long storage = name.u16(4);
        String mac = "";
        for (long i = 0; i < count; i++) {
            long r = 6 + 12*i;
            if (name.u16(r + 6) != nameID) {
                continue;
            }
            long platform = name.u16(r);
            long encoding = name.u16(r + 2);
            long language = name.u16(r + 4);
            long length = name.u16(r + 8);
            long offset = name.u16(r + 10);
            if (storage + offset + length > name.len()) {
                continue;
            }
            Sfnt text = name.slice(storage + offset, storage + offset + length);
            if (platform == 3 && (encoding == 1 || encoding == 10) && language == 0x409) {
                return new String(text.b, text.start, text.length & ~1, StandardCharsets.UTF_16BE);
            }
            if (platform == 1 && encoding == 0 && language == 0 && mac.isEmpty()) {
                mac = new String(text.b, text.start, text.length, StandardCharsets.UTF_8);
            }
        }
        return mac;
    }

    // The font file of the tables, in the order of their tags, with their
    // checksums and head's checkSumAdjustment
    static byte[] writeSfnt(TreeMap<String, byte[]> tables) {
        int n = tables.size();
        int entrySelector = 0;
        while (1 << (entrySelector + 1) <= n) {
            entrySelector++;
        }
        int searchRange = 16 << entrySelector;
        int size = 12 + 16*n;
        for (byte[] table : tables.values()) {
            size += (table.length + 3) & ~3;
        }
        Bytes font = new Bytes(size);
        // 'OTTO' for CFF outlines
        font.u32(tables.containsKey("CFF ") ? 0x4F54544F : 0x00010000);
        font.u16(n);
        font.u16(searchRange);
        font.u16(entrySelector);
        font.u16(16*n - searchRange);
        long offset = 12 + 16L*n;
        int fontSum = 0;
        for (Map.Entry<String, byte[]> e : tables.entrySet()) {
            byte[] table = e.getValue();
            int sum = sfntChecksum(table, table.length);
            fontSum += sum;
            font.add(e.getKey().getBytes(StandardCharsets.ISO_8859_1), 0, 4);
            font.u32(sum);
            font.u32(offset);
            font.u32(table.length);
            offset += (table.length + 3) & ~3;
        }
        fontSum += sfntChecksum(font.a, font.n);
        int headAt = -1;
        for (Map.Entry<String, byte[]> e : tables.entrySet()) {
            if (e.getKey().equals("head")) {
                headAt = font.n;
            }
            byte[] table = e.getValue();
            font.add(table, 0, table.length);
            while (font.n % 4 != 0) {
                font.add(0);
            }
        }
        if (headAt >= 0) {
            int adjustment = 0xB1B0AFBA - fontSum;
            font.a[headAt + 8] = (byte) (adjustment >> 24);
            font.a[headAt + 9] = (byte) (adjustment >> 16);
            font.a[headAt + 10] = (byte) (adjustment >> 8);
            font.a[headAt + 11] = (byte) adjustment;
        }
        return font.toArray();
    }

    static int sfntChecksum(byte[] b, int length) {
        int sum = 0;
        int words = length & ~3;
        for (int i = 0; i < words; i += 4) {
            sum += ((b[i] & 0xFF) << 24) | ((b[i + 1] & 0xFF) << 16) | ((b[i + 2] & 0xFF) << 8) | (b[i + 3] & 0xFF);
        }
        int last = 0;
        for (int i = words; i < length; i++) {
            last |= (b[i] & 0xFF) << (24 - 8*(i - words));
        }
        return sum + last;
    }
}

/*
 * FontInstancerCFF2.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.IOException;
import java.math.BigDecimal;
import java.math.MathContext;
import java.math.RoundingMode;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The instances of variable fonts of CFF2 outlines, as Go's varcff2.go makes
 * them: the same bytes, for the same font and values.
 *
 * The CFF2 table, as the OpenType specification, version 1.9, describes it,
 * its charstrings run at the coordinates of the instance, their blends
 * resolved and their subroutines called, and written again as the
 * charstrings of a CFF table of version 1 (Technical Notes #5176 and #5177),
 * which a static .otf has. The advance widths are those of the HVAR table at
 * the coordinates.
 *
 * The instance is a CIDFont of the ordering Adobe-Identity-0, each glyph its
 * own CID, of one Font DICT and no subroutines, as CFFSubset writes a font.
 * Its charstrings draw the outlines and no hints, as viewers draw a PDF's
 * text at any size, which the instances of TrueType fonts leave out too:
 * each point is rounded to the unit of the font, as the points of a glyf
 * table are, and the path written with rmoveto, rlineto and rrcurveto alone.
 *
 * Floating point: the operations are those of the Go port, in its order; Java
 * fuses no multiplication with an addition, as Go's float64(...) keeps arm64
 * from doing.
 */
final class FontInstancerCFF2 {
    private FontInstancerCFF2() {
    }

    // The operators of the DICTs of a CFF2 table that the instance reads
    static final int CHAR_STRINGS = 17;
    static final int PRIVATE = 18;
    static final int SUBRS = 19;
    static final int VS_INDEX = 22;
    static final int BLEND = 23;
    static final int VSTORE = 24;
    static final int FONT_MATRIX = 12 << 8 | 7;
    static final int FD_ARRAY = 12 << 8 | 36;
    static final int FD_SELECT = 12 << 8 | 37;

    // The most operands a charstring of CFF2 may have on its stack, and how
    // deep its subroutines may call each other
    static final int MAX_STACK = 513;
    static final int MAX_DEPTH = 10;

    // The most operators a glyph's charstring may run, its subroutines
    // included: a font of subroutines that call each other ten deep, each
    // calling many, would run billions
    static final int MAX_OPS = 1 << 16;

    // How much work the charstrings of a CFF2 table may do in all, an
    // operator run or a point made each costing 1, for each byte of the
    // table, and for each of 65,536 more: the fonts tried, Source Sans 3 the
    // most, do 1.23 for each byte. The limit of a glyph alone would let an
    // invalid font of 65,535 glyphs, each calling one long subroutine, make
    // billions of points
    static final long WORK_PER_BYTE = 16;

    private static final long[][] NO_SLICES = new long[0][];

    // The CFF2 table of a variable font, read once for its instances
    static final class CFF2Font {
        FontInstancer.Sfnt t;
        long[][] charStrings = NO_SLICES;   // The objects of an INDEX, as offsets in the table
        long[][] globalSubrs = NO_SLICES;
        FD[] fds = new FD[0];
        int[] fdOf = new int[0];            // The Font DICT of each glyph
        long vstore = -1;                   // The offset of the item variation store, or -1
        double[] fontMatrix;                // The Top DICT's FontMatrix, or null
    }

    // A Font DICT of a CFF2 table: the local subroutines of its Private DICT
    // and the vsindex its charstrings start with
    static final class FD {
        long[][] subrs = NO_SLICES;
        long vsindex;
    }

    // An operator of a DICT and its operands
    private static final class DictEntry {
        final int op;
        final double[] operands;

        DictEntry(int op, double[] operands) {
            this.op = op;
            this.operands = operands;
        }
    }

    // Reads the CFF2 table of the font, and of numGlyphs glyphs
    static CFF2Font readCFF2(FontInstancer.Sfnt t, int numGlyphs) throws IOException {
        if (t.u8(0) != 2) {
            throw FontInstancer.bad("a CFF2 table of the major version " + t.u8(0));
        }
        long headerSize = t.u8(2);
        long topSize = t.u16(3);
        CFF2Font font = new CFF2Font();
        font.t = t;
        FontInstancer.Sfnt top = t.slice(headerSize, headerSize + topSize);
        long charStrings = -1;
        long fdArray = -1;
        long fdSelect = -1;
        for (DictEntry e : readCFF2Dict(top)) {
            switch (e.op) {
            case CHAR_STRINGS:
                charStrings = cff2Offset(e.operands);
                break;
            case FD_ARRAY:
                fdArray = cff2Offset(e.operands);
                break;
            case FD_SELECT:
                fdSelect = cff2Offset(e.operands);
                break;
            case VSTORE:
                font.vstore = cff2Offset(e.operands);
                break;
            case FONT_MATRIX:
                if (e.operands.length == 6) {
                    font.fontMatrix = e.operands;
                }
                break;
            default:
                break;
            }
        }
        if (charStrings < 0 || fdArray < 0) {
            throw FontInstancer.bad("a CFF2 table of no CharStrings or no FDArray");
        }
        font.globalSubrs = readCFF2Index(t, headerSize + topSize);
        font.charStrings = readCFF2Index(t, charStrings);
        if (font.charStrings.length != numGlyphs) {
            throw FontInstancer.bad("a CFF2 table not of the glyphs of the maxp table");
        }
        long[][] fds = readCFF2Index(t, fdArray);
        if (fds.length == 0) {
            throw FontInstancer.bad("a CFF2 table of no Font DICTs");
        }
        font.fds = new FD[fds.length];
        for (int i = 0; i < fds.length; i++) {
            long size = 0;
            long offset = 0;
            for (DictEntry e : readCFF2Dict(t.slice(fds[i][0], fds[i][1]))) {
                if (e.op == PRIVATE && e.operands.length == 2) {
                    size = (long) e.operands[0];
                    offset = (long) e.operands[1];
                }
            }
            font.fds[i] = readPrivate(font, size, offset);
        }
        font.fdOf = new int[numGlyphs];
        if (fdSelect >= 0) {
            readFDSelect(font, fdSelect, numGlyphs);
        } else if (font.fds.length > 1) {
            throw FontInstancer.bad("a CFF2 table of many Font DICTs and no FDSelect");
        }
        return font;
    }

    // Reads the Private DICT of the size at the offset: its local subroutines
    // and its vsindex
    private static FD readPrivate(CFF2Font font, long size, long offset) throws IOException {
        FD fd = new FD();
        if (size < 0 || offset < 0 || size > font.t.len() - offset) {
            throw FontInstancer.bad("a Private DICT outside the CFF2 table");
        }
        long subrs = -1;
        for (DictEntry e : readCFF2Dict(font.t.slice(offset, offset + size))) {
            if (e.op == SUBRS) {
                subrs = cff2Offset(e.operands);
            } else if (e.op == VS_INDEX) {
                fd.vsindex = cff2Offset(e.operands);
            }
        }
        if (subrs >= 0) {
            fd.subrs = readCFF2Index(font.t, offset + subrs);
        }
        return fd;
    }

    // Reads the Font DICT of each glyph from the FDSelect at the offset, of
    // the format 0, 3 or 4
    private static void readFDSelect(CFF2Font font, long at, int numGlyphs) throws IOException {
        FontInstancer.Sfnt t = font.t;
        long format = t.u8(at);
        if (format == 0) {
            for (int gid = 0; gid < numGlyphs; gid++) {
                font.fdOf[gid] = (int) t.u8(at + 1 + gid);
                if (font.fdOf[gid] >= font.fds.length) {
                    throw FontInstancer.bad("an FDSelect of a Font DICT it has not");
                }
            }
        } else if (format == 3) {
            ranges(font, t.u16(at + 1), at + 3, 3, false, numGlyphs);
        } else if (format == 4) {
            ranges(font, t.u32(at + 1), at + 5, 6, true, numGlyphs);
        } else {
            throw FontInstancer.bad("an FDSelect of an unknown format");
        }
    }

    // The ranges of an FDSelect of the format 3, of a Card16 first glyph and
    // a Card8 Font DICT, or 4, of a Card32 and a Card16
    private static void ranges(CFF2Font font, long count, long first, long step, boolean wide, int numGlyphs)
            throws IOException {
        FontInstancer.Sfnt t = font.t;
        for (long i = 0; i < count; i++) {
            long record = first + i*step;
            long start = wide ? t.u32(record) : t.u16(record);
            long fd = wide ? t.u16(record + step - 2) : t.u8(record + step - 1);
            long end = wide ? t.u32(first + count*step) : t.u16(first + count*step);
            if (i + 1 < count) {
                end = wide ? t.u32(record + step) : t.u16(record + step);
            }
            if (start > end || end > numGlyphs || fd >= font.fds.length) {
                throw FontInstancer.bad("an FDSelect of ranges out of order");
            }
            for (long gid = start; gid < end; gid++) {
                font.fdOf[(int) gid] = (int) fd;
            }
        }
    }

    // The one operand of an offset, or -1 for operands that are not one
    // offset
    static long cff2Offset(double[] operands) {
        if (operands.length != 1 || operands[0] < 0 || operands[0] > Integer.MAX_VALUE) {
            return -1;
        }
        return (long) operands[0];
    }

    // The objects of the INDEX at the offset, whose count is a Card32 in a
    // CFF2 table, as offsets in the table
    static long[][] readCFF2Index(FontInstancer.Sfnt t, long at) throws IOException {
        long count = t.u32(at);
        if (count == 0) {
            return NO_SLICES;
        }
        long offSize = t.u8(at + 4);
        if (offSize < 1 || offSize > 4 || count > (t.len() - at) / offSize) {
            throw FontInstancer.bad("an INDEX of the CFF2 table that cannot be read");
        }
        long offsets = at + 5;
        long data = offsets + (count + 1)*offSize - 1;
        long[][] objects = new long[(int) count][];
        long previous = indexOffset(t, offsets, offSize, data, 0);
        for (int i = 0; i < count; i++) {
            long next = indexOffset(t, offsets, offSize, data, i + 1);
            if (next < previous || next > t.len()) {
                throw FontInstancer.bad("an INDEX of the CFF2 table of offsets out of order");
            }
            objects[i] = new long[] {previous, next};
            previous = next;
        }
        return objects;
    }

    private static long indexOffset(FontInstancer.Sfnt t, long offsets, long offSize, long data, long i)
            throws IOException {
        long v = 0;
        for (long k = 0; k < offSize; k++) {
            v = v << 8 | t.u8(offsets + i*offSize + k);
        }
        return data + v;
    }

    // The operators of a DICT and their operands. The operands a blend makes
    // are those of its default values: the Top DICT and the Font DICTs have
    // none, and of a Private DICT the instance keeps only the local
    // subroutines and the vsindex, which do not vary
    private static List<DictEntry> readCFF2Dict(FontInstancer.Sfnt d) throws IOException {
        List<DictEntry> entries = new ArrayList<>();
        double[] operands = new double[MAX_STACK + 1];
        int n = 0;
        for (long at = 0; at < d.len(); ) {
            int b0 = (int) d.u8(at);
            if (b0 <= 21) {
                int op = b0;
                at++;
                if (b0 == 12) {
                    op = 12 << 8 | (int) d.u8(at);
                    at++;
                }
                entries.add(new DictEntry(op, Arrays.copyOf(operands, n)));
                n = 0;
            } else if (b0 == BLEND) {
                // The values blended are those of a hint of the Private DICT,
                // which the instance does not keep: they are let go
                at++;
                n = 0;
            } else if (b0 == VS_INDEX || b0 == VSTORE) {
                entries.add(new DictEntry(b0, Arrays.copyOf(operands, n)));
                n = 0;
                at++;
            } else if (b0 == 28) {
                operands[n++] = d.i16(at + 1);
                at += 3;
            } else if (b0 == 29) {
                operands[n++] = d.i32(at + 1);
                at += 5;
            } else if (b0 == 30) {
                long[] next = new long[1];
                operands[n++] = readCFFReal(d, at + 1, next);
                at = next[0];
            } else if (b0 >= 32 && b0 <= 246) {
                operands[n++] = b0 - 139;
                at++;
            } else if (b0 >= 247 && b0 <= 250) {
                operands[n++] = (b0 - 247)*256 + d.u8(at + 1) + 108;
                at += 2;
            } else if (b0 >= 251 && b0 <= 254) {
                operands[n++] = -(b0 - 251)*256 - d.u8(at + 1) - 108;
                at += 2;
            } else {
                throw FontInstancer.bad("a DICT of the CFF2 table that cannot be read");
            }
            if (n > MAX_STACK) {
                throw FontInstancer.bad("a DICT of too many operands");
            }
        }
        return entries;
    }

    // The real number of a DICT, its nibbles after the byte 30; next[0] is
    // where it ends
    static double readCFFReal(FontInstancer.Sfnt d, long at, long[] next) throws IOException {
        StringBuilder text = new StringBuilder();
        for (;;) {
            int b = (int) d.u8(at);
            at++;
            for (int nibble : new int[] {b >> 4, b & 15}) {
                if (nibble <= 9) {
                    text.append((char) ('0' + nibble));
                } else if (nibble == 0xa) {
                    text.append('.');
                } else if (nibble == 0xb) {
                    text.append('E');
                } else if (nibble == 0xc) {
                    text.append("E-");
                } else if (nibble == 0xe) {
                    text.append('-');
                } else if (nibble == 0xf) {
                    next[0] = at;
                    return parseCFFReal(text);
                }
            }
            if (text.length() > 64) {
                throw FontInstancer.bad("a real number of a DICT too long");
            }
        }
    }

    // The text of a real number of a DICT parsed, 0 for one that is not a
    // number
    static double parseCFFReal(CharSequence text) {
        double mantissa = 0.0;
        int exponent = 0;
        int scale = 0;
        boolean negative = false;
        boolean inExponent = false;
        boolean negativeExponent = false;
        boolean point = false;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '-' && i == 0) {
                negative = true;
            } else if (c == '-' && inExponent) {
                negativeExponent = true;
            } else if (c == 'E') {
                inExponent = true;
            } else if (c == '.') {
                point = true;
            } else if (inExponent) {
                exponent = exponent*10 + ((c - '0') & 0xFF);
                if (exponent > 400) {
                    return 0;
                }
            } else {
                // A byte, as in Go: a minus inside the number counts 253
                mantissa = mantissa*10 + ((c - '0') & 0xFF);
                if (point) {
                    scale++;
                }
            }
        }
        if (negativeExponent) {
            exponent = -exponent;
        }
        double v = mantissa*pow10(exponent - scale);
        if (negative) {
            v = -v;
        }
        if (Double.isNaN(v) || Double.isInfinite(v)) {
            return 0;
        }
        return v;
    }

    // 10 to the power of a whole number as Go's math.Pow reckons it: 10 as
    // 0.625 times 2^4, the mantissa squared and the exponent doubled for
    // each bit of n, then for a negative n one over the product, and the
    // power of two applied last
    static double pow10(int n) {
        if (n == 0) {
            return 1;
        }
        if (n == 1) {
            return 10;
        }
        double a1 = 1.0;
        long ae = 0;
        double x1 = 0.625;
        long xe = 4;
        for (long i = Math.abs((long) n); i != 0; i >>= 1) {
            if (xe < -(1 << 12) || (1 << 12) < xe) {
                ae += xe;
                break;
            }
            if ((i & 1) == 1) {
                a1 *= x1;
                ae += xe;
            }
            x1 *= x1;
            xe <<= 1;
            if (x1 < .5) {
                x1 += x1;
                xe--;
            }
        }
        if (n < 0) {
            a1 = 1 / a1;
            ae = -ae;
        }
        return ldexp(a1, ae);
    }

    // frac times 2^exp, rounded once, as Go's math.Ldexp: 0 or an infinity
    // past the doubles
    private static double ldexp(double frac, long exp) {
        if (frac == 0 || Double.isInfinite(frac) || Double.isNaN(frac)) {
            return frac;
        }
        int e = Math.getExponent(frac);
        if (e < Double.MIN_EXPONENT) { // A subnormal, normalized first
            frac *= 0x1p52;
            exp -= 52;
            e = Math.getExponent(frac);
        }
        double m = Math.scalb(frac, -e); // In 1..2, exact
        exp += e;
        if (exp < -1075) {
            return Math.copySign(0.0, frac);
        }
        if (exp > 1023) {
            return Math.copySign(Double.POSITIVE_INFINITY, frac);
        }
        // Rounded once, to the nearest even: scalb's steps are exact but the
        // last, as Go's multiplication by 2^-53 of a subnormal is
        return Math.scalb(m, (int) exp);
    }

    // The outline of a glyph of the instance: its points, rounded, each of a
    // moveto, a lineto or the three of a curveto, and its bounds
    static final class CFF2Glyph {
        byte[] ops = new byte[16];      // 'M', 'L' and 'C', one for each point or each three
        int opCount;
        long[] points = new long[32];   // x and y of each point
        int pointCount;
        double[] bounds = new double[4];
        boolean empty;

        CFF2Glyph() {
        }

        CFF2Glyph(String ops, long... points) {
            this.ops = ops.getBytes(StandardCharsets.ISO_8859_1);
            this.opCount = this.ops.length;
            this.points = points.clone();
            this.pointCount = points.length;
        }

        String ops() {
            return new String(ops, 0, opCount, StandardCharsets.ISO_8859_1);
        }

        long[] points() {
            return Arrays.copyOf(points, pointCount);
        }

        void addOp(byte op) {
            if (opCount == ops.length) {
                ops = Arrays.copyOf(ops, 2*opCount);
            }
            ops[opCount++] = op;
        }

        void addPoint(long x, long y) {
            if (pointCount + 2 > points.length) {
                points = Arrays.copyOf(points, 2*points.length);
            }
            points[pointCount++] = x;
            points[pointCount++] = y;
        }
    }

    // Runs the charstrings of a glyph at the coordinates of an instance
    static final class Runner {
        CFF2Font font;
        FontInstancer.ItemVarStore store;
        FD fd;
        double[] stack = new double[MAX_STACK];
        int sp;
        double[] scalars;   // Those of the regions of the current vsindex
        long vsindex;
        int ops;
        long work;          // The work left in the whole font: each operator and each point costs 1
        // The scalars of the regions of each vsindex, worked out once
        final Map<Long, double[]> scalarsOfIndex = new HashMap<>();
        long stems;
        double x;
        double y;
        // The glyph of the outline run, whose buffers are used again for each
        final CFF2Glyph glyph = new CFF2Glyph();

        Runner(CFF2Font font, long work) {
            this.font = font;
            this.work = work;
        }

        // Runs the charstring of the glyph and returns its outline, whose
        // points are those of the runner's own buffers until the next outline
        CFF2Glyph outline(int gid) throws IOException {
            CFF2Glyph g = glyph;
            g.opCount = 0;
            g.pointCount = 0;
            fd = font.fds[font.fdOf[gid]];
            sp = 0;
            vsindex = fd.vsindex;
            scalars = null;
            ops = 0;
            stems = 0;
            x = 0;
            y = 0;
            long[] cs = font.charStrings[gid];
            run(font.t.slice(cs[0], cs[1]), 0);
            g.empty = g.opCount == 0;
            if (!g.empty) {
                g.bounds = cff2Bounds(g);
            }
            return g;
        }

        // The scalars of the regions of the current vsindex
        double[] scalarsOf() throws IOException {
            if (scalars == null) {
                if (store == null) {
                    throw FontInstancer.bad("a blend in a CFF2 table of no item variation store");
                }
                scalars = scalarsOfIndex.get(vsindex);
                if (scalars == null) {
                    scalars = regionScalars(store, vsindex);
                    scalarsOfIndex.put(vsindex, scalars);
                }
            }
            return scalars;
        }

        // Runs a charstring, or a subroutine at the depth
        void run(FontInstancer.Sfnt cs, int depth) throws IOException {
            if (depth > MAX_DEPTH) {
                throw FontInstancer.bad("subroutines that call each other too deep");
            }
            for (long at = 0; at < cs.len(); ) {
                int b0 = (int) cs.u8(at);
                if (b0 >= 32 || b0 == 28) {
                    double v;
                    if (b0 == 28) {
                        v = cs.i16(at + 1);
                        at += 3;
                    } else if (b0 <= 246) {
                        v = b0 - 139;
                        at++;
                    } else if (b0 <= 250) {
                        v = (b0 - 247)*256 + cs.u8(at + 1) + 108;
                        at += 2;
                    } else if (b0 <= 254) {
                        v = -(b0 - 251)*256 - cs.u8(at + 1) - 108;
                        at += 2;
                    } else {
                        v = cs.i32(at + 1) / 65536.0;
                        at += 5;
                    }
                    if (sp >= MAX_STACK) {
                        throw FontInstancer.bad("a charstring of too many operands");
                    }
                    stack[sp++] = v;
                    continue;
                }
                at++;
                int op = b0;
                if (b0 == 12) {
                    op = 12 << 8 | (int) cs.u8(at);
                    at++;
                }
                ops++;
                spend();
                if (ops > MAX_OPS) {
                    throw FontInstancer.bad("a charstring that runs too long");
                }
                switch (op) {
                case 10: // callsubr
                case 29: { // callgsubr
                    long[][] subrs = op == 29 ? font.globalSubrs : fd.subrs;
                    long n = pop1() + subrBias(subrs.length);
                    if (n < 0 || n >= subrs.length) {
                        throw FontInstancer.bad("a call of a subroutine the font has not");
                    }
                    long[] subr = subrs[(int) n];
                    run(font.t.slice(subr[0], subr[1]), depth + 1);
                    break;
                }
                case 15: // vsindex
                    vsindex = pop1();
                    scalars = null;
                    break;
                case 16: // blend
                    blend();
                    break;
                case 19: // hintmask: its stems first, then its bytes
                case 20: // cntrmask
                    stems += sp / 2;
                    sp = 0;
                    at += (stems + 7) / 8;
                    break;
                case 1:  // hstem
                case 3:  // vstem
                case 18: // hstemhm
                case 23: // vstemhm
                    stems += sp / 2;
                    sp = 0;
                    break;
                default:
                    draw(op);
                    sp = 0;
                    break;
                }
            }
        }

        // Pops the operand of a call or a vsindex
        long pop1() throws IOException {
            if (sp == 0) {
                throw FontInstancer.bad("an operator of no operand");
            }
            double v = stack[--sp];
            if (v < -(1 << 30) || v > 1 << 30) {
                throw FontInstancer.bad("an operand out of range");
            }
            return (long) v;
        }

        // Replaces its operands with the values they blend: n default values,
        // then the deltas of each, one for each region of the vsindex, then n
        void blend() throws IOException {
            long n = pop1();
            double[] s = scalarsOf();
            long k = s.length;
            if (n < 0 || n > sp || n*(k + 1) > sp) {
                throw FontInstancer.bad("a blend of more values than its operands");
            }
            int base = (int) (sp - n*(k + 1));
            int deltas = base + (int) n;
            for (int i = 0; i < n; i++) {
                double v = stack[base + i];
                for (int j = 0; j < k; j++) {
                    v += stack[deltas + i*(int) k + j]*s[j];
                }
                stack[base + i] = v;
            }
            sp = base + (int) n;
        }

        private void line(double dx, double dy) throws IOException {
            x = x + dx;
            y = y + dy;
            point('L', x, y);
        }

        private void curve(double dx1, double dy1, double dx2, double dy2, double dx3, double dy3)
                throws IOException {
            double x1 = x + dx1;
            double y1 = y + dy1;
            double x2 = x1 + dx2;
            double y2 = y1 + dy2;
            x = x2 + dx3;
            y = y2 + dy3;
            point('C', x1, y1);
            point(0, x2, y2);
            point(0, x, y);
        }

        private static void need(boolean ok) throws IOException {
            if (!ok) {
                throw FontInstancer.bad("a path operator of the wrong number of operands");
            }
        }

        // Runs an operator of the path, with the operands on the stack
        void draw(int op) throws IOException {
            double[] s = stack;
            int n = sp;
            switch (op) {
            case 21: // rmoveto
                need(n == 2);
                move(s[0], s[1]);
                break;
            case 22: // hmoveto
                need(n == 1);
                move(s[0], 0);
                break;
            case 4: // vmoveto
                need(n == 1);
                move(0, s[0]);
                break;
            case 5: // rlineto
                need(n >= 2 && n % 2 == 0);
                for (int i = 0; i < n; i += 2) {
                    line(s[i], s[i + 1]);
                }
                break;
            case 6: // hlineto
            case 7: { // vlineto
                need(n >= 1);
                boolean horizontal = op == 6;
                for (int i = 0; i < n; i++) {
                    if (horizontal) {
                        line(s[i], 0);
                    } else {
                        line(0, s[i]);
                    }
                    horizontal = !horizontal;
                }
                break;
            }
            case 8: // rrcurveto
                need(n >= 6 && n % 6 == 0);
                for (int i = 0; i < n; i += 6) {
                    curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                }
                break;
            case 24: { // rcurveline
                need(n >= 8 && (n - 2) % 6 == 0);
                int i = 0;
                for (; i + 6 < n; i += 6) {
                    curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                }
                line(s[i], s[i + 1]);
                break;
            }
            case 25: { // rlinecurve
                need(n >= 8 && (n - 6) % 2 == 0);
                int i = 0;
                for (; i + 6 < n; i += 2) {
                    line(s[i], s[i + 1]);
                }
                curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                break;
            }
            case 26: // vvcurveto
            case 27: { // hhcurveto
                need(n >= 4 && n % 4 <= 1);
                int i = 0;
                double first = 0.0;
                if (n % 4 == 1) {
                    first = s[0];
                    i = 1;
                }
                for (; i < n; i += 4) {
                    if (op == 26) {
                        curve(first, s[i], s[i + 1], s[i + 2], 0, s[i + 3]);
                    } else {
                        curve(s[i], first, s[i + 1], s[i + 2], s[i + 3], 0);
                    }
                    first = 0;
                }
                break;
            }
            case 30: // vhcurveto
            case 31: { // hvcurveto
                need(n >= 4 && n % 4 <= 1);
                boolean horizontal = op == 31;
                for (int i = 0; i + 4 <= n; i += 4) {
                    double last = 0.0;
                    if (i + 5 == n) {
                        last = s[i + 4];
                    }
                    if (horizontal) {
                        curve(s[i], 0, s[i + 1], s[i + 2], last, s[i + 3]);
                    } else {
                        curve(0, s[i], s[i + 1], s[i + 2], s[i + 3], last);
                    }
                    horizontal = !horizontal;
                }
                break;
            }
            case 12 << 8 | 35: // flex
                need(n == 13);
                curve(s[0], s[1], s[2], s[3], s[4], s[5]);
                curve(s[6], s[7], s[8], s[9], s[10], s[11]);
                break;
            case 12 << 8 | 34: { // hflex
                need(n == 7);
                double y0 = y;
                curve(s[0], 0, s[1], s[2], s[3], 0);
                curve(s[4], 0, s[5], y0 - y, s[6], 0);
                break;
            }
            case 12 << 8 | 36: { // hflex1
                need(n == 9);
                double y0 = y;
                curve(s[0], s[1], s[2], s[3], s[4], 0);
                curve(s[5], 0, s[6], s[7], s[8], y0 - (y + s[7]));
                break;
            }
            case 12 << 8 | 37: { // flex1
                need(n == 11);
                double dx = s[0] + s[2] + s[4] + s[6] + s[8];
                double dy = s[1] + s[3] + s[5] + s[7] + s[9];
                curve(s[0], s[1], s[2], s[3], s[4], s[5]);
                if (Math.abs(dx) > Math.abs(dy)) {
                    curve(s[6], s[7], s[8], s[9], s[10], -dy);
                } else {
                    curve(s[6], s[7], s[8], s[9], -dx, s[10]);
                }
                break;
            }
            default:
                throw FontInstancer.bad("a charstring of an operator CFF2 has not");
            }
        }

        // Starts a contour at the point moved to
        private void move(double dx, double dy) throws IOException {
            x = x + dx;
            y = y + dy;
            point('M', x, y);
        }

        // Adds a point of the outline, rounded, under its operator, or 0 for
        // the second and third points of a curve
        private void point(int op, double px, double py) throws IOException {
            CFF2Glyph g = glyph;
            if ((op == 'L' || op == 'C') && g.opCount == 0) {
                // A path that does not start with a moveto starts at 0, 0
                g.addOp((byte) 'M');
                g.addPoint(0, 0);
            }
            if (op != 0) {
                g.addOp((byte) op);
            }
            if (g.pointCount >= 2*MAX_OPS) {
                throw FontInstancer.bad("a glyph of too many points");
            }
            g.addPoint(FontInstancer.otRound(px), FontInstancer.otRound(py));
            spend();
        }

        // Spends a unit of the work left in the font
        private void spend() throws IOException {
            work--;
            if (work < 0) {
                throw FontInstancer.bad("a CFF2 table of more work than its size can hold");
            }
        }
    }

    // The scalars of the regions of the item variation data of the index, at
    // the coordinates of the store
    static double[] regionScalars(FontInstancer.ItemVarStore s, long outer) throws IOException {
        if (outer < 0 || outer >= s.data.length) {
            throw FontInstancer.bad("a vsindex of item variation data the store has not");
        }
        long d = s.data[(int) outer];
        int count = (int) s.t.u16(d + 4);
        double[] scalars = new double[count];
        for (int k = 0; k < count; k++) {
            long region = s.t.u16(d + 6 + 2L*k);
            if (region >= s.scalars.length) {
                throw FontInstancer.bad("an item variation of a region that is not in the list");
            }
            scalars[k] = s.scalars[(int) region];
        }
        return scalars;
    }

    // The bias of the numbers of the subroutines of an INDEX
    static int subrBias(int count) {
        if (count < 1240) {
            return 107;
        }
        if (count < 33900) {
            return 1131;
        }
        return 32768;
    }

    // The bounds of the outline: those of its points and of the farthest
    // reach of its curves, not of their control points
    static double[] cff2Bounds(CFF2Glyph g) {
        double[] b = {Double.POSITIVE_INFINITY, Double.POSITIVE_INFINITY,
                Double.NEGATIVE_INFINITY, Double.NEGATIVE_INFINITY};
        long[] p = g.points;
        int at = 0;
        for (int i = 0; i < g.opCount; i++) {
            if (g.ops[i] == 'C') {
                double px = p[at - 2];
                double py = p[at - 1];
                double[] xr = SVGGradient.cubicReach(px, p[at], p[at + 2], p[at + 4]);
                double[] yr = SVGGradient.cubicReach(py, p[at + 1], p[at + 3], p[at + 5]);
                add(b, xr[0], xr[1], yr[0], yr[1]);
                at += 6;
            } else {
                double x = p[at];
                double y = p[at + 1];
                add(b, x, x, y, y);
                at += 2;
            }
        }
        return b;
    }

    private static void add(double[] b, double x0, double x1, double y0, double y1) {
        b[0] = Math.min(b[0], x0);
        b[1] = Math.min(b[1], y0);
        b[2] = Math.max(b[2], x1);
        b[3] = Math.max(b[3], y1);
    }

    // Appends an integer operand of a charstring or a DICT, in the fewest
    // bytes, -32768 to 32767
    static void appendCFFInt(CFFSubset.ByteBuffer b, long v) {
        if (v >= -107 && v <= 107) {
            b.add((int) v + 139);
        } else if (v >= 108 && v <= 1131) {
            v -= 108;
            b.add((int) (v >> 8) + 247);
            b.add((int) v);
        } else if (v >= -1131 && v <= -108) {
            v = -v - 108;
            b.add((int) (v >> 8) + 251);
            b.add((int) v);
        } else {
            v = Math.max(-32768, Math.min(v, 32767));
            b.add(28);
            b.add((int) (v >> 8));
            b.add((int) v);
        }
    }

    // Appends the Type 2 charstring of the outline and the advance width: the
    // width, then each contour's moveto and its lines and curves, at most 48
    // operands to an operator, and endchar
    static void appendCharString(CFFSubset.ByteBuffer cs, CFF2Glyph g, long advance) {
        appendCFFInt(cs, advance);
        long[] p = g.points;
        long x = 0;
        long y = 0;
        int at = 0;
        int args = 0;
        int pending = 0; // The operator of the operands written, not yet written itself
        for (int i = 0; i < g.opCount; i++) {
            byte op = g.ops[i];
            int count = 2;
            int operator = 21;
            if (op == 'L') {
                operator = 5;
            } else if (op == 'C') {
                count = 6;
                operator = 8;
            }
            if (pending != 0 && (operator != pending || operator == 21 || args + count > 48)) {
                cs.add(pending);
                pending = 0;
                args = 0;
            }
            for (int k = 0; k < count; k += 2) {
                appendCFFInt(cs, p[at] - x);
                appendCFFInt(cs, p[at + 1] - y);
                x = p[at];
                y = p[at + 1];
                at += 2;
            }
            pending = operator;
            args += count;
        }
        if (pending != 0) {
            cs.add(pending);
        }
        cs.add(14);
    }

    // The size of an INDEX of the count of objects, of the size in all, as
    // CFFSubset.appendIndex writes it
    static int cffIndexSize(int count, int size) {
        if (count == 0) {
            return 2;
        }
        int offSize = 1;
        while (offSize < 4 && size + 1 >= 1 << (8*offSize)) {
            offSize++;
        }
        return 3 + (count + 1)*offSize + size;
    }

    // Appends the INDEX of the charstrings written one after another, each
    // ending where ends has it, as CFFSubset.appendIndex writes it
    static void appendCharStringIndex(CFFSubset.ByteBuffer out, CFFSubset.ByteBuffer charStrings, int[] ends) {
        out.add2(ends.length);
        if (ends.length == 0) {
            return;
        }
        int offSize = 1;
        while (offSize < 4 && charStrings.size() + 1 >= 1 << (8*offSize)) {
            offSize++;
        }
        out.add(offSize);
        for (int i = 0; i <= ends.length; i++) {
            int offset = 1 + (i == 0 ? 0 : ends[i - 1]);
            for (int j = offSize - 1; j >= 0; j--) {
                out.add(offset >> (8*j));
            }
        }
        out.add(charStrings);
    }

    private static byte[] index(List<byte[]> objects) {
        CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
        CFFSubset.appendIndex(b, objects);
        return b.toBytes();
    }

    // The Font DICT of the instance, of its Private DICT at the offset
    private static byte[] fdDict(int privateSize, int privateOffset) {
        CFFSubset.ByteBuffer d = new CFFSubset.ByteBuffer();
        d.add(CFFSubset.IDENTITY_MATRIX);
        appendCFFInt(d, privateSize);
        CFFSubset.appendOffset(d, privateOffset);
        d.add(18);
        return d.toBytes();
    }

    // The Top DICT of the instance
    private static byte[] topDict(long[] bbox, double[] fontMatrix, int numGlyphs,
            int charset, int fdSelect, int charStringsAt, int fdArray) {
        CFFSubset.ByteBuffer d = new CFFSubset.ByteBuffer();
        appendCFFInt(d, 391);
        appendCFFInt(d, 392);
        appendCFFInt(d, 0);
        d.add(12); // ROS
        d.add(30);
        // FontBBox between the ROS and the FontMatrix, as fonts have it: a
        // reader, veraPDF 1.30, took the operands of the ROS for those of a
        // FontMatrix right after it
        for (long v : bbox) {
            appendCFFInt(d, v);
        }
        d.add(5); // FontBBox
        if (fontMatrix != null) {
            for (double v : fontMatrix) {
                appendCFFReal(d, v);
            }
            d.add(12);
            d.add(7);
        } else {
            d.add(CFFSubset.THOUSANDTH_MATRIX);
        }
        // CIDCount, in the five-byte form past 32767: a font may have 65,535
        // glyphs, as Noto Sans CJK has
        if (numGlyphs > 32767) {
            CFFSubset.appendOffset(d, numGlyphs);
        } else {
            appendCFFInt(d, numGlyphs);
        }
        d.add(12);
        d.add(34);
        CFFSubset.appendOffset(d, charset);
        d.add(15);
        CFFSubset.appendOffset(d, fdSelect);
        d.add(12);
        d.add(37);
        CFFSubset.appendOffset(d, charStringsAt);
        d.add(17);
        CFFSubset.appendOffset(d, fdArray);
        d.add(12);
        d.add(36);
        return d.toBytes();
    }

    // The CFF table of the instance, a CIDFont of the name, of the
    // charstrings, written one after another, each ending where ends has it,
    // and of the bounds of all its glyphs
    static byte[] writeCFF(String name, CFFSubset.ByteBuffer charStrings, int[] ends, long[] bbox,
            double[] fontMatrix) {
        int numGlyphs = ends.length;
        // The strings of the ROS, Adobe and Identity, are the first two SIDs
        // past the standard strings
        List<byte[]> strings = Arrays.asList("Adobe".getBytes(StandardCharsets.ISO_8859_1),
                "Identity".getBytes(StandardCharsets.ISO_8859_1));
        byte[] privateDict = {(byte) 139, 20, (byte) 139, 21}; // defaultWidthX 0, nominalWidthX 0
        // The charset: the CIDs 1 to numGlyphs-1, of the glyphs 1 and on
        CFFSubset.ByteBuffer charset = new CFFSubset.ByteBuffer(16);
        charset.add(2);
        if (numGlyphs > 1) {
            charset.add(0);
            charset.add(1);
            charset.add((numGlyphs - 2) >> 8);
            charset.add(numGlyphs - 2);
        }
        byte[] fdSelect = {3, 0, 1, 0, 0, 0, (byte) (numGlyphs >> 8), (byte) numGlyphs};
        byte[] header = {1, 0, 4, 4};
        byte[] names = index(Arrays.asList(name.getBytes(StandardCharsets.ISO_8859_1)));
        byte[] stringIndex = index(strings);
        byte[] globalSubrs = index(new ArrayList<byte[]>());
        int topSize = index(Arrays.asList(topDict(bbox, fontMatrix, numGlyphs, 0, 0, 0, 0))).length;
        int charsetAt = header.length + names.length + topSize + stringIndex.length + globalSubrs.length;
        int fdSelectAt = charsetAt + charset.size();
        int charStringsAt = fdSelectAt + fdSelect.length;
        int fdArrayAt = charStringsAt + cffIndexSize(numGlyphs, charStrings.size());
        int fdArraySize = index(Arrays.asList(fdDict(privateDict.length, 0))).length;
        int privateAt = fdArrayAt + fdArraySize;
        CFFSubset.ByteBuffer cff = new CFFSubset.ByteBuffer(privateAt + privateDict.length);
        cff.add(header);
        cff.add(names);
        CFFSubset.appendIndex(cff, Arrays.asList(
                topDict(bbox, fontMatrix, numGlyphs, charsetAt, fdSelectAt, charStringsAt, fdArrayAt)));
        cff.add(stringIndex);
        cff.add(globalSubrs);
        cff.add(charset.toBytes());
        cff.add(fdSelect);
        appendCharStringIndex(cff, charStrings, ends);
        CFFSubset.appendIndex(cff, Arrays.asList(fdDict(privateDict.length, privateAt)));
        cff.add(privateDict);
        return cff.toBytes();
    }

    // Appends a real operand of a DICT, its nibbles after the byte 30, of the
    // number written with up to 8 significant digits
    static void appendCFFReal(CFFSubset.ByteBuffer b, double v) {
        String text = formatG8(v);
        CFFSubset.ByteBuffer nibbles = new CFFSubset.ByteBuffer(32);
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c >= '0' && c <= '9') {
                nibbles.add(c - '0');
            } else if (c == '.') {
                nibbles.add(0xa);
            } else if (c == '-') {
                nibbles.add(0xe);
            } else if (c == 'e' && i + 1 < text.length() && text.charAt(i + 1) == '-') {
                nibbles.add(0xc);
                i++;
            } else if (c == 'e') {
                nibbles.add(0xb);
                if (i + 1 < text.length() && text.charAt(i + 1) == '+') {
                    i++;
                }
            }
        }
        nibbles.add(0xf);
        if (nibbles.size() % 2 == 1) {
            nibbles.add(0xf);
        }
        b.add(30);
        for (int i = 0; i < nibbles.size(); i += 2) {
            b.add(nibbles.get(i) << 4 | nibbles.get(i + 1));
        }
    }

    // The number as Go's strconv.FormatFloat(v, 'g', 8, 64) writes it: 8
    // significant digits, rounded half to even from the exact value, without
    // trailing zeros; with an exponent of two digits at least, as 1e-05, for
    // an exponent under -4 or of 8 and over
    static String formatG8(double v) {
        if (Double.isNaN(v)) {
            return "NaN";
        }
        if (Double.isInfinite(v)) {
            return v > 0 ? "+Inf" : "-Inf";
        }
        if (v == 0) {
            return 1 / v < 0 ? "-0" : "0";
        }
        BigDecimal d = new BigDecimal(v).round(new MathContext(8, RoundingMode.HALF_EVEN)).stripTrailingZeros();
        String digits = d.unscaledValue().abs().toString();
        int nd = digits.length();
        int dp = nd - d.scale(); // Where the decimal point is, after the digit dp
        StringBuilder s = new StringBuilder();
        if (v < 0) {
            s.append('-');
        }
        int exp = dp - 1;
        if (exp < -4 || exp >= 8) {
            s.append(digits.charAt(0));
            if (nd > 1) {
                s.append('.').append(digits, 1, nd);
            }
            s.append('e').append(exp < 0 ? '-' : '+');
            int e = Math.abs(exp);
            if (e < 10) {
                s.append('0');
            }
            s.append(e);
            return s.toString();
        }
        if (dp <= 0) {
            s.append("0.");
            for (int i = dp; i < 0; i++) {
                s.append('0');
            }
            s.append(digits);
        } else if (dp >= nd) {
            s.append(digits);
            for (int i = nd; i < dp; i++) {
                s.append('0');
            }
        } else {
            s.append(digits, 0, dp).append('.').append(digits, dp, nd);
        }
        return s.toString();
    }

    // The advance widths of the hmtx table of a font of CFF2 outlines, whose
    // side bearings are those of the outlines of each instance, and its CFF2
    // table
    static FontInstancer.Points readCFF2Metrics(FontInstancer.Shape shape) throws IOException {
        FontInstancer.Sfnt maxp = shape.needed("maxp");
        FontInstancer.Sfnt hhea = shape.needed("hhea");
        FontInstancer.Sfnt hmtx = shape.needed("hmtx");
        int numGlyphs = (int) maxp.u16(4);
        long numMetrics = hhea.u16(34);
        if (numMetrics == 0 || numMetrics > numGlyphs) {
            throw FontInstancer.bad("no horizontal metrics");
        }
        FontInstancer.Points p = new FontInstancer.Points();
        p.x = new int[0];
        p.y = new int[0];
        p.arg1 = new int[0];
        p.arg2 = new int[0];
        p.advance = new long[numGlyphs];
        p.lsb = new long[numGlyphs];
        for (int gid = 0; gid < numGlyphs; gid++) {
            p.advance[gid] = hmtx.u16(4*Math.min(gid, numMetrics - 1));
        }
        shape.cff2 = readCFF2(shape.needed("CFF2"), numGlyphs);
        return p;
    }

    // Adds to each advance width its delta at the coordinates, of the HVAR
    // table, by its delta-set index map or by the glyph's own index
    static void applyHVAR(FontInstancer.Instancer in) throws IOException {
        FontInstancer.Sfnt hvar = in.shape.table("HVAR");
        if (hvar == null) {
            return;
        }
        if (hvar.u16(0) != 1) {
            throw FontInstancer.bad("an HVAR table of an unknown version");
        }
        FontInstancer.ItemVarStore store = new FontInstancer.ItemVarStore(hvar, hvar.u32(4), in.coords);
        long mapAt = hvar.u32(8);
        long[] advance = in.p.advance;
        for (int gid = 0; gid < advance.length; gid++) {
            long outer = 0;
            long inner = gid;
            if (mapAt != 0) {
                long[] index = deltaSetIndex(hvar, mapAt, gid);
                outer = index[0];
                inner = index[1];
            }
            advance[gid] = Math.max(FontInstancer.otRound(advance[gid] + store.delta(outer, inner)), 0);
        }
    }

    // The outer and inner index of the item of the glyph in the delta-set
    // index map at the offset; the last one for a glyph past them
    static long[] deltaSetIndex(FontInstancer.Sfnt t, long at, long gid) throws IOException {
        long format = t.u8(at);
        long entryFormat = t.u8(at + 1);
        long count;
        long data;
        if (format == 0) {
            count = t.u16(at + 2);
            data = at + 4;
        } else if (format == 1) {
            count = t.u32(at + 2);
            data = at + 6;
        } else {
            throw FontInstancer.bad("a delta-set index map of an unknown format");
        }
        if (count == 0) {
            return new long[] {0, gid};
        }
        long size = ((entryFormat >> 4) & 3) + 1;
        long innerBits = (entryFormat & 15) + 1;
        long entry = 0;
        long record = data + size*Math.min(gid, count - 1);
        for (long k = 0; k < size; k++) {
            entry = entry << 8 | t.u8(record + k);
        }
        return new long[] {entry >> innerBits, entry & ((1L << innerBits) - 1)};
    }

    // The font of the instance of a font of CFF2 outlines: its CFF table, and
    // its metrics of its outlines and of the HVAR table
    static byte[] instance(FontInstancer.Instancer in) throws IOException {
        CFF2Font font = in.shape.cff2;
        applyHVAR(in);
        Runner runner = new Runner(font, WORK_PER_BYTE*font.t.len() + (WORK_PER_BYTE << 16));
        if (font.vstore >= 0) {
            runner.store = new FontInstancer.ItemVarStore(font.t, font.vstore + 2, in.coords);
        }
        int numGlyphs = font.charStrings.length;
        in.glyphs = new FontInstancer.Glyph[numGlyphs];
        in.bounds = new long[4*numGlyphs];
        // The charstrings written one after another in one buffer, each
        // ending where ends has it
        CFFSubset.ByteBuffer charStrings = new CFFSubset.ByteBuffer((int) font.t.len());
        int[] ends = new int[numGlyphs];
        boolean first = true;
        long[] bbox = new long[4];
        for (int gid = 0; gid < numGlyphs; gid++) {
            CFF2Glyph glyph = runner.outline(gid);
            in.glyphs[gid] = new FontInstancer.Glyph();
            in.p.lsb[gid] = 0;
            if (!glyph.empty) {
                double[] b = glyph.bounds;
                long[] g = {(long) Math.floor(b[0]), (long) Math.floor(b[1]),
                        (long) Math.ceil(b[2]), (long) Math.ceil(b[3])};
                in.glyphs[gid].contours = 1;
                System.arraycopy(g, 0, in.bounds, 4*gid, 4);
                in.p.lsb[gid] = g[0];
                if (first) {
                    bbox = g;
                    first = false;
                } else {
                    bbox = new long[] {Math.min(bbox[0], g[0]), Math.min(bbox[1], g[1]),
                            Math.max(bbox[2], g[2]), Math.max(bbox[3], g[3])};
                }
            }
            appendCharString(charStrings, glyph, in.p.advance[gid]);
            ends[gid] = charStrings.size();
        }
        TreeMap<String, byte[]> tables = new TreeMap<>();
        for (Map.Entry<String, int[]> e : in.shape.tables.entrySet()) {
            String tag = e.getKey();
            if (!FontInstancer.DROP_FROM_INSTANCE.contains(tag) && !tag.equals("CFF2") && !tag.equals("BASE")) {
                int[] r = e.getValue();
                tables.put(tag, Arrays.copyOfRange(in.shape.file, r[0], r[1]));
            }
        }
        String psName = "Instance";
        FontInstancer.Sfnt name = in.shape.table("name");
        if (name != null) {
            psName = in.postScriptName(name);
            tables.put("name", in.writeName(name));
        }
        tables.put("CFF ", writeCFF(psName, charStrings, ends, bbox, font.fontMatrix));
        tables.put("hmtx", in.writeHmtx());
        byte[] head = in.writeHead();
        FontInstancer.putU16(head, 50, 0); // indexToLocFormat, of no loca table
        tables.put("head", head);
        tables.put("hhea", in.writeHhea());
        in.patchMetrics(tables);
        FontInstancer.Sfnt gpos = in.shape.table("GPOS");
        if (gpos != null) {
            tables.put("GPOS", in.patchGpos(gpos));
        }
        byte[] cmap = FontInstancerRvrn.cmap(in.shape, in.coords);
        if (cmap != null) {
            tables.put("cmap", cmap);
        }
        return FontInstancer.writeSfnt(tables);
    }
}

/*
 * FontInstancerCFF2.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace PDFjet.NET {
// The instances of variable fonts of CFF2 outlines, variable .otf files such
// as Adobe's Source Serif 4 and Source Sans 3, as Go's varcff2.go makes them,
// byte for byte: the CFF2 table, as the OpenType specification, version 1.9,
// describes it, its charstrings run at the coordinates of the instance, their
// blends resolved and their subroutines called, and written again as the
// charstrings of a CFF table of version 1 (Technical Notes #5176 and #5177),
// which a static .otf has. The advance widths are those of the HVAR table at
// the coordinates.
//
// The instance is a CIDFont of the ordering Adobe-Identity-0, each glyph its
// own CID, of one Font DICT and no subroutines, as CFFSubset writes a font.
// Its charstrings draw the outlines and no hints, as viewers draw a PDF's
// text at any size, which the instances of TrueType fonts leave out too: each
// point is rounded to the unit of the font, as the points of a glyf table
// are, and the path written with rmoveto, rlineto and rrcurveto alone.
//
// Floating point: the operations are those of Go, in its order, and none is
// fused, as in FontInstancer.cs.
internal sealed partial class FontInstancer {

    // The operators of the DICTs of a CFF2 table that the instance reads
    internal const int CFF2_CHAR_STRINGS = 17;
    internal const int CFF2_PRIVATE = 18;
    internal const int CFF2_SUBRS = 19;
    internal const int CFF2_VS_INDEX = 22;
    internal const int CFF2_BLEND = 23;
    internal const int CFF2_VSTORE = 24;
    internal const int CFF2_FONT_MATRIX = 12 << 8 | 7;
    internal const int CFF2_FD_ARRAY = 12 << 8 | 36;
    internal const int CFF2_FD_SELECT = 12 << 8 | 37;

    // The most operands a charstring of CFF2 may have on its stack, and how
    // deep its subroutines may call each other
    internal const int CFF2_MAX_STACK = 513;
    internal const int CFF2_MAX_DEPTH = 10;

    // The most operators a glyph's charstring may run, its subroutines
    // included: a font of subroutines that call each other ten deep, each
    // calling many, would run billions
    internal const int CFF2_MAX_OPS = 1 << 16;

    // How much work the charstrings of a CFF2 table may do in all, an
    // operator run or a point made each costing 1, for each byte of the
    // table, and for each of 65,536 more: the fonts tried, Source Sans 3 the
    // most, do 1.23 for each byte. The limit of a glyph alone would let an
    // invalid font of 65,535 glyphs, each calling one long subroutine, make
    // billions of points.
    internal const long CFF2_WORK_PER_BYTE = 16;

    // The CFF2 table of a variable font, read once for its instances. The
    // objects of an INDEX are their offsets in the table, from and to.
    internal sealed class CFF2Font {
        internal Sfnt t;
        internal long[][] charStrings;
        internal long[][] globalSubrs = new long[0][];
        internal List<CFF2FD> fds = new List<CFF2FD>();
        internal int[] fdOf;            // The Font DICT of each glyph
        internal long vstore = -1;      // The offset of the item variation store, or -1
        internal double[] fontMatrix;   // The Top DICT's FontMatrix, or null
    }

    // A Font DICT of a CFF2 table: the local subroutines of its Private DICT
    // and the vsindex its charstrings start with
    internal sealed class CFF2FD {
        internal long[][] subrs = new long[0][];
        internal long vsindex;
    }

    // The CFF2 table of the font, and of numGlyphs glyphs
    internal static CFF2Font ReadCFF2(Sfnt t, long numGlyphs) {
        if (t.U8(0) != 2) {
            throw Bad("a CFF2 table of the major version " + t.U8(0).ToString(CultureInfo.InvariantCulture));
        }
        long headerSize = t.U8(2);
        long topSize = t.U16(3);
        CFF2Font font = new CFF2Font();
        Sfnt top = t.Slice(headerSize, headerSize + topSize);
        long charStrings = -1;
        long fdArray = -1;
        long fdSelect = -1;
        ReadCFF2Dict(top, (op, operands) => {
            switch (op) {
            case CFF2_CHAR_STRINGS:
                charStrings = CFF2Offset(operands);
                break;
            case CFF2_FD_ARRAY:
                fdArray = CFF2Offset(operands);
                break;
            case CFF2_FD_SELECT:
                fdSelect = CFF2Offset(operands);
                break;
            case CFF2_VSTORE:
                font.vstore = CFF2Offset(operands);
                break;
            case CFF2_FONT_MATRIX:
                if (operands.Count == 6) {
                    font.fontMatrix = operands.ToArray();
                }
                break;
            }
        });
        if (charStrings < 0 || fdArray < 0) {
            throw Bad("a CFF2 table of no CharStrings or no FDArray");
        }
        font.t = t;
        font.globalSubrs = ReadCFF2Index(t, headerSize + topSize);
        font.charStrings = ReadCFF2Index(t, charStrings);
        if (font.charStrings.Length != numGlyphs) {
            throw Bad("a CFF2 table not of the glyphs of the maxp table");
        }
        long[][] fds = ReadCFF2Index(t, fdArray);
        if (fds.Length == 0) {
            throw Bad("a CFF2 table of no Font DICTs");
        }
        foreach (long[] fd in fds) {
            long[] priv = new long[2];
            ReadCFF2Dict(t.Slice(fd[0], fd[1]), (op, operands) => {
                if (op == CFF2_PRIVATE && operands.Count == 2) {
                    priv[0] = (long) operands[0];
                    priv[1] = (long) operands[1];
                }
            });
            font.fds.Add(ReadPrivate(font, priv[0], priv[1]));
        }
        font.fdOf = new int[numGlyphs];
        if (fdSelect >= 0) {
            ReadFDSelect(font, fdSelect, numGlyphs);
        } else if (font.fds.Count > 1) {
            throw Bad("a CFF2 table of many Font DICTs and no FDSelect");
        }
        return font;
    }

    // The Private DICT of the size at the offset: its local subroutines and
    // its vsindex
    private static CFF2FD ReadPrivate(CFF2Font font, long size, long offset) {
        CFF2FD fd = new CFF2FD();
        if (size < 0 || offset < 0 || size > font.t.length - offset) {
            throw Bad("a Private DICT outside the CFF2 table");
        }
        long subrs = -1;
        ReadCFF2Dict(font.t.Slice(offset, offset + size), (op, operands) => {
            if (op == CFF2_SUBRS) {
                subrs = CFF2Offset(operands);
            } else if (op == CFF2_VS_INDEX) {
                fd.vsindex = CFF2Offset(operands);
            }
        });
        if (subrs >= 0) {
            fd.subrs = ReadCFF2Index(font.t, offset + subrs);
        }
        return fd;
    }

    // The Font DICT of each glyph, of the FDSelect at the offset, of the
    // format 0, 3 or 4
    private static void ReadFDSelect(CFF2Font font, long at, long numGlyphs) {
        Sfnt t = font.t;
        long format = t.U8(at);
        if (format == 0) {
            for (long gid = 0; gid < numGlyphs; gid++) {
                font.fdOf[gid] = (int) t.U8(at + 1 + gid);
                if (font.fdOf[gid] >= font.fds.Count) {
                    throw Bad("an FDSelect of a Font DICT it has not");
                }
            }
        } else if (format == 3) {
            FDRanges(font, numGlyphs, t.U16(at + 1), at + 3, 1, 3);
        } else if (format == 4) {
            FDRanges(font, numGlyphs, t.U32(at + 1), at + 5, 2, 6);
        } else {
            throw Bad("an FDSelect of an unknown format");
        }
    }

    // The ranges of an FDSelect of the format 3, of a Card16 first glyph and
    // a Card8 Font DICT, or 4, of a Card32 and a Card16: each record's first
    // glyph, then its Font DICT, and the sentinel after the last
    private static void FDRanges(CFF2Font font, long numGlyphs, long count, long first, int fdSize, long step) {
        Sfnt t = font.t;
        for (long i = 0; i < count; i++) {
            long record = first + i * step;
            long start = fdSize == 1 ? t.U16(record) : t.U32(record);
            long fd = fdSize == 1 ? t.U8(record + step - 1) : t.U16(record + step - 2);
            long end;
            if (i + 1 < count) {
                end = fdSize == 1 ? t.U16(record + step) : t.U32(record + step);
            } else {
                long sentinel = first + count * step;
                end = fdSize == 1 ? t.U16(sentinel) : t.U32(sentinel);
            }
            if (start > end || end > numGlyphs || fd >= font.fds.Count) {
                throw Bad("an FDSelect of ranges out of order");
            }
            for (long gid = start; gid < end; gid++) {
                font.fdOf[gid] = (int) fd;
            }
        }
    }

    // The one operand of an offset, or -1 for operands that are not one offset
    private static long CFF2Offset(List<double> operands) {
        if (operands.Count != 1 || operands[0] < 0 || operands[0] > int.MaxValue) {
            return -1;
        }
        return (long) operands[0];
    }

    // The objects of the INDEX at the offset, whose count is a Card32 in a
    // CFF2 table
    internal static long[][] ReadCFF2Index(Sfnt t, long at) {
        long count = t.U32(at);
        if (count == 0) {
            return new long[0][];
        }
        long offSize = t.U8(at + 4);
        if (offSize < 1 || offSize > 4 || count > (t.length - at) / offSize) {
            throw Bad("an INDEX of the CFF2 table that cannot be read");
        }
        long offsets = at + 5;
        long data = offsets + (count + 1) * offSize - 1;
        long[][] objects = new long[count][];
        long previous = IndexOffset(t, offsets, offSize, data, 0);
        for (long i = 0; i < count; i++) {
            long next = IndexOffset(t, offsets, offSize, data, i + 1);
            if (next < previous || next > t.length) {
                throw Bad("an INDEX of the CFF2 table of offsets out of order");
            }
            objects[i] = new long[] {previous, next};
            previous = next;
        }
        return objects;
    }

    // The offset of the object i of an INDEX, in the table
    private static long IndexOffset(Sfnt t, long offsets, long offSize, long data, long i) {
        long v = 0;
        for (long k = 0; k < offSize; k++) {
            v = v << 8 | t.U8(offsets + i * offSize + k);
        }
        return data + v;
    }

    // Reads the operators of a DICT and gives each its operands. The operands
    // a blend makes are those of its default values: the Top DICT and the Font
    // DICTs have none, and of a Private DICT the instance keeps only the local
    // subroutines and the vsindex, which do not vary.
    internal static void ReadCFF2Dict(Sfnt d, Action<int, List<double>> operatorOf) {
        List<double> operands = new List<double>();
        for (long at = 0; at < d.length;) {
            long b0 = d.U8(at);
            if (b0 <= 21) {
                int op = (int) b0;
                at++;
                if (b0 == 12) {
                    op = 12 << 8 | (int) d.U8(at);
                    at++;
                }
                operatorOf(op, operands);
                operands.Clear();
            } else if (b0 == CFF2_BLEND) {
                // The values blended are those of a hint of the Private DICT,
                // which the instance does not keep: they are let go
                at++;
                operands.Clear();
            } else if (b0 == CFF2_VS_INDEX || b0 == CFF2_VSTORE) {
                operatorOf((int) b0, operands);
                operands.Clear();
                at++;
            } else if (b0 == 28) {
                operands.Add(d.I16(at + 1));
                at += 3;
            } else if (b0 == 29) {
                operands.Add(d.I32(at + 1));
                at += 5;
            } else if (b0 == 30) {
                long next;
                operands.Add(ReadCFFReal(d, at + 1, out next));
                at = next;
            } else if (b0 >= 32 && b0 <= 246) {
                operands.Add(b0 - 139);
                at++;
            } else if (b0 >= 247 && b0 <= 250) {
                operands.Add((b0 - 247) * 256 + d.U8(at + 1) + 108);
                at += 2;
            } else if (b0 >= 251 && b0 <= 254) {
                operands.Add(-(b0 - 251) * 256 - d.U8(at + 1) - 108);
                at += 2;
            } else {
                throw Bad("a DICT of the CFF2 table that cannot be read");
            }
            if (operands.Count > CFF2_MAX_STACK) {
                throw Bad("a DICT of too many operands");
            }
        }
    }

    // The real number of a DICT, its nibbles after the byte 30, and where it
    // ends
    internal static double ReadCFFReal(Sfnt d, long at, out long next) {
        StringBuilder text = new StringBuilder();
        while (true) {
            long b = d.U8(at);
            at++;
            foreach (long nibble in new long[] {b >> 4, b & 15}) {
                if (nibble <= 9) {
                    text.Append((char) ('0' + nibble));
                } else if (nibble == 0xa) {
                    text.Append('.');
                } else if (nibble == 0xb) {
                    text.Append('E');
                } else if (nibble == 0xc) {
                    text.Append("E-");
                } else if (nibble == 0xe) {
                    text.Append('-');
                } else if (nibble == 0xf) {
                    next = at;
                    return ParseCFFReal(text.ToString());
                }
            }
            if (text.Length > 64) {
                throw Bad("a real number of a DICT too long");
            }
        }
    }

    // The real number of the text of a DICT's, 0 for one that is not a number
    private static double ParseCFFReal(string text) {
        double mantissa = 0.0;
        long exponent = 0;
        long scale = 0;
        bool negative = false;
        bool inExponent = false;
        bool negativeExponent = false;
        bool point = false;
        for (int i = 0; i < text.Length; i++) {
            char c = text[i];
            if (c == '-' && i == 0) {
                negative = true;
            } else if (c == '-' && inExponent) {
                negativeExponent = true;
            } else if (c == 'E') {
                inExponent = true;
            } else if (c == '.') {
                point = true;
            } else if (inExponent) {
                exponent = exponent * 10 + (byte) (c - '0');
                if (exponent > 400) {
                    return 0;
                }
            } else {
                // A '-' within the digits is the byte '-' - '0', as in Go
                mantissa = mantissa * 10 + (byte) (c - '0');
                if (point) {
                    scale++;
                }
            }
        }
        if (negativeExponent) {
            exponent = -exponent;
        }
        double v = mantissa * GoPow10(exponent - scale);
        if (negative) {
            v = -v;
        }
        if (double.IsNaN(v) || double.IsInfinity(v)) {
            return 0;
        }
        return v;
    }

    // 10 to the power n as Go's math.Pow(10, n) reckons it for an integer n:
    // the power by squaring the mantissa of 10, inverted for a negative n,
    // then scaled by its power of 2
    private static double GoPow10(long n) {
        double a1 = 1.0;
        long ae = 0;
        double x1 = 0.625;  // 10 is 0.625 times 2 to the 4
        long xe = 4;
        for (long i = Math.Abs(n); i != 0; i >>= 1) {
            if (xe < -(1 << 12) || 1 << 12 < xe) {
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
        return GoLdexp(a1, ae);
    }

    // frac times 2 to the exp, as Go's math.Ldexp makes it: 0 below the
    // smallest denormal, and a denormal rounded once
    private static double GoLdexp(double frac, long exp) {
        if (frac == 0 || double.IsInfinity(frac) || double.IsNaN(frac)) {
            return frac;
        }
        if (Math.Abs(frac) < 2.2250738585072014e-308) {
            frac *= 4503599627370496.0;     // 2 to the 52
            exp -= 52;
        }
        long x = BitConverter.DoubleToInt64Bits(frac);
        exp += (x >> 52 & 0x7FF) - 1023;
        if (exp < -1075) {
            return frac < 0 ? -0.0 : 0.0;
        }
        if (exp > 1023) {
            return frac < 0 ? double.NegativeInfinity : double.PositiveInfinity;
        }
        double m = 1;
        if (exp < -1022) {
            exp += 53;
            m = 1.0 / (1L << 53);
        }
        x &= ~(0x7FFL << 52);
        x |= (exp + 1023) << 52;
        return m * BitConverter.Int64BitsToDouble(x);
    }

    // The outline of a glyph of the instance: its points, rounded, each of a
    // moveto, a lineto or the three of a curveto, and its bounds
    internal sealed class CFF2Glyph {
        internal List<byte> ops = new List<byte>();     // 'M', 'L' and 'C', one for each point or each three
        internal List<long> points = new List<long>();  // x and y of each point
        internal double[] bounds = new double[4];
        internal bool empty;

        internal CFF2Glyph() {
        }

        internal CFF2Glyph(string ops, params long[] points) {
            this.ops.AddRange(Encoding.ASCII.GetBytes(ops));
            this.points.AddRange(points);
        }
    }

    // Runs the charstrings of a glyph at the coordinates of an instance
    internal sealed class CFF2Runner {
        internal CFF2Font font;
        internal ItemVarStore store;
        internal CFF2FD fd;
        internal double[] stack = new double[CFF2_MAX_STACK];
        internal int count;             // The operands on the stack
        internal double[] scalars;      // Those of the regions of the current vsindex
        internal long vsindex;
        internal long ops;
        internal long work;             // The work left in the whole font: each operator and each point costs 1
        // The scalars of the regions of each vsindex, worked out once
        private Dictionary<long, double[]> scalarsOfIndex;
        internal long stems;
        internal double x;
        internal double y;
        internal CFF2Glyph glyph;
        private readonly CFF2Glyph current = new CFF2Glyph();  // The glyph of the outline run

        internal CFF2Runner(CFF2Font font, long work) {
            this.font = font;
            this.work = work;
        }

        // Runs the charstring of the glyph and returns its outline, whose
        // points are those of the runner's own buffers until the next outline
        internal CFF2Glyph Outline(int gid) {
            CFF2Glyph g = current;
            g.ops.Clear();
            g.points.Clear();
            glyph = g;
            fd = font.fds[font.fdOf[gid]];
            count = 0;
            vsindex = fd.vsindex;
            scalars = null;
            ops = 0;
            stems = 0;
            x = 0;
            y = 0;
            long[] cs = font.charStrings[gid];
            Run(font.t.Slice(cs[0], cs[1]), 0);
            g.empty = g.ops.Count == 0;
            if (g.empty) {
                Array.Clear(g.bounds, 0, 4);
            } else {
                CFF2Bounds(g);
            }
            return g;
        }

        // The scalars of the regions of the current vsindex
        private double[] ScalarsOf() {
            if (scalars == null) {
                if (store == null) {
                    throw Bad("a blend in a CFF2 table of no item variation store");
                }
                if (scalarsOfIndex == null) {
                    scalarsOfIndex = new Dictionary<long, double[]>();
                }
                if (!scalarsOfIndex.TryGetValue(vsindex, out scalars)) {
                    scalars = store.RegionScalars(vsindex);
                    scalarsOfIndex[vsindex] = scalars;
                }
            }
            return scalars;
        }

        // Runs a charstring, or a subroutine at the depth
        private void Run(Sfnt cs, int depth) {
            if (depth > CFF2_MAX_DEPTH) {
                throw Bad("subroutines that call each other too deep");
            }
            for (long at = 0; at < cs.length;) {
                long b0 = cs.U8(at);
                if (b0 >= 32 || b0 == 28) {
                    double v;
                    if (b0 == 28) {
                        v = cs.I16(at + 1);
                        at += 3;
                    } else if (b0 <= 246) {
                        v = b0 - 139;
                        at++;
                    } else if (b0 <= 250) {
                        v = (b0 - 247) * 256 + cs.U8(at + 1) + 108;
                        at += 2;
                    } else if (b0 <= 254) {
                        v = -(b0 - 251) * 256 - cs.U8(at + 1) - 108;
                        at += 2;
                    } else {
                        v = cs.I32(at + 1) / 65536.0;
                        at += 5;
                    }
                    if (count >= CFF2_MAX_STACK) {
                        throw Bad("a charstring of too many operands");
                    }
                    stack[count++] = v;
                    continue;
                }
                at++;
                long op = b0;
                if (b0 == 12) {
                    op = 12 << 8 | cs.U8(at);
                    at++;
                }
                ops++;
                Spend();
                if (ops > CFF2_MAX_OPS) {
                    throw Bad("a charstring that runs too long");
                }
                if (op == 10 || op == 29) {     // callsubr, callgsubr
                    long[][] subrs = op == 29 ? font.globalSubrs : fd.subrs;
                    long n = Pop1() + SubrBias(subrs.Length);
                    if (n < 0 || n >= subrs.Length) {
                        throw Bad("a call of a subroutine the font has not");
                    }
                    Run(font.t.Slice(subrs[n][0], subrs[n][1]), depth + 1);
                } else if (op == 15) {          // vsindex
                    vsindex = Pop1();
                    scalars = null;
                } else if (op == 16) {          // blend
                    Blend();
                } else if (op == 19 || op == 20) {  // hintmask, cntrmask: their stems first, then their bytes
                    stems += count / 2;
                    count = 0;
                    at += (stems + 7) / 8;
                } else if (op == 1 || op == 3 || op == 18 || op == 23) {    // hstem, vstem, hstemhm, vstemhm
                    stems += count / 2;
                    count = 0;
                } else {
                    Draw(op);
                    count = 0;
                }
            }
        }

        // Pops the operand of a call or a vsindex
        private long Pop1() {
            if (count == 0) {
                throw Bad("an operator of no operand");
            }
            double v = stack[--count];
            if (v < -(1 << 30) || v > 1 << 30) {
                throw Bad("an operand out of range");
            }
            return (long) v;
        }

        // Replaces its operands with the values they blend: n default values,
        // then the deltas of each, one for each region of the vsindex, then n
        internal void Blend() {
            long n = Pop1();
            double[] s = ScalarsOf();
            long k = s.Length;
            if (n < 0 || n > count || n * (k + 1) > count) {
                throw Bad("a blend of more values than its operands");
            }
            long values = count - n * (k + 1);
            long deltas = values + n;
            for (long i = 0; i < n; i++) {
                double v = stack[values + i];
                for (long j = 0; j < k; j++) {
                    v += stack[deltas + i * k + j] * s[j];
                }
                stack[values + i] = v;
            }
            count = (int) (values + n);
        }

        private void Line(double dx, double dy) {
            x = x + dx;
            y = y + dy;
            Point('L', x, y);
        }

        private void Curve(double dx1, double dy1, double dx2, double dy2, double dx3, double dy3) {
            double x1 = x + dx1;
            double y1 = y + dy1;
            double x2 = x1 + dx2;
            double y2 = y1 + dy2;
            x = x2 + dx3;
            y = y2 + dy3;
            Point('C', x1, y1);
            Point('\0', x2, y2);
            Point('\0', x, y);
        }

        private static void Need(bool ok) {
            if (!ok) {
                throw Bad("a path operator of the wrong number of operands");
            }
        }

        // Runs an operator of the path, with the operands on the stack
        private void Draw(long op) {
            double[] s = stack;
            int n = count;
            switch (op) {
            case 21:    // rmoveto
                Need(n == 2);
                Move(s[0], s[1]);
                break;
            case 22:    // hmoveto
                Need(n == 1);
                Move(s[0], 0);
                break;
            case 4:     // vmoveto
                Need(n == 1);
                Move(0, s[0]);
                break;
            case 5:     // rlineto
                Need(n >= 2 && n % 2 == 0);
                for (int i = 0; i < n; i += 2) {
                    Line(s[i], s[i + 1]);
                }
                break;
            case 6:     // hlineto
            case 7: {   // vlineto
                Need(n >= 1);
                bool horizontal = op == 6;
                for (int i = 0; i < n; i++) {
                    if (horizontal) {
                        Line(s[i], 0);
                    } else {
                        Line(0, s[i]);
                    }
                    horizontal = !horizontal;
                }
                break;
            }
            case 8:     // rrcurveto
                Need(n >= 6 && n % 6 == 0);
                for (int i = 0; i < n; i += 6) {
                    Curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                }
                break;
            case 24: {  // rcurveline
                Need(n >= 8 && (n - 2) % 6 == 0);
                int i = 0;
                for (; i + 6 < n; i += 6) {
                    Curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                }
                Line(s[i], s[i + 1]);
                break;
            }
            case 25: {  // rlinecurve
                Need(n >= 8 && (n - 6) % 2 == 0);
                int i = 0;
                for (; i + 6 < n; i += 2) {
                    Line(s[i], s[i + 1]);
                }
                Curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                break;
            }
            case 26:    // vvcurveto
            case 27: {  // hhcurveto
                Need(n >= 4 && n % 4 <= 1);
                int i = 0;
                double first = 0.0;
                if (n % 4 == 1) {
                    first = s[0];
                    i = 1;
                }
                for (; i < n; i += 4) {
                    if (op == 26) {
                        Curve(first, s[i], s[i + 1], s[i + 2], 0, s[i + 3]);
                    } else {
                        Curve(s[i], first, s[i + 1], s[i + 2], s[i + 3], 0);
                    }
                    first = 0;
                }
                break;
            }
            case 30:    // vhcurveto
            case 31: {  // hvcurveto
                Need(n >= 4 && n % 4 <= 1);
                bool horizontal = op == 31;
                for (int i = 0; i + 4 <= n; i += 4) {
                    double last = 0.0;
                    if (i + 5 == n) {
                        last = s[i + 4];
                    }
                    if (horizontal) {
                        Curve(s[i], 0, s[i + 1], s[i + 2], last, s[i + 3]);
                    } else {
                        Curve(0, s[i], s[i + 1], s[i + 2], s[i + 3], last);
                    }
                    horizontal = !horizontal;
                }
                break;
            }
            case 12 << 8 | 35:  // flex
                Need(n == 13);
                Curve(s[0], s[1], s[2], s[3], s[4], s[5]);
                Curve(s[6], s[7], s[8], s[9], s[10], s[11]);
                break;
            case 12 << 8 | 34: {    // hflex
                Need(n == 7);
                double y0 = y;
                Curve(s[0], 0, s[1], s[2], s[3], 0);
                Curve(s[4], 0, s[5], y0 - y, s[6], 0);
                break;
            }
            case 12 << 8 | 36: {    // hflex1
                Need(n == 9);
                double y0 = y;
                Curve(s[0], s[1], s[2], s[3], s[4], 0);
                Curve(s[5], 0, s[6], s[7], s[8], y0 - (y + s[7]));
                break;
            }
            case 12 << 8 | 37: {    // flex1
                Need(n == 11);
                double dx = s[0] + s[2] + s[4] + s[6] + s[8];
                double dy = s[1] + s[3] + s[5] + s[7] + s[9];
                Curve(s[0], s[1], s[2], s[3], s[4], s[5]);
                if (Math.Abs(dx) > Math.Abs(dy)) {
                    Curve(s[6], s[7], s[8], s[9], s[10], -dy);
                } else {
                    Curve(s[6], s[7], s[8], s[9], -dx, s[10]);
                }
                break;
            }
            default:
                throw Bad("a charstring of an operator CFF2 has not");
            }
        }

        // Starts a contour at the point moved to
        private void Move(double dx, double dy) {
            x = x + dx;
            y = y + dy;
            Point('M', x, y);
        }

        // Adds a point of the outline, rounded, under its operator, or 0 for
        // the second and third points of a curve
        private void Point(char op, double px, double py) {
            CFF2Glyph g = glyph;
            if ((op == 'L' || op == 'C') && g.ops.Count == 0) {
                // A path that does not start with a moveto starts at 0, 0
                g.ops.Add((byte) 'M');
                g.points.Add(0);
                g.points.Add(0);
            }
            if (op != '\0') {
                g.ops.Add((byte) op);
            }
            if (g.points.Count >= 2 * CFF2_MAX_OPS) {
                throw Bad("a glyph of too many points");
            }
            g.points.Add(OtRound(px));
            g.points.Add(OtRound(py));
            Spend();
        }

        // Spends a unit of the work left in the font
        private void Spend() {
            work--;
            if (work < 0) {
                throw Bad("a CFF2 table of more work than its size can hold");
            }
        }
    }

    // The bias of the numbers of the subroutines of an INDEX
    internal static long SubrBias(long count) {
        if (count < 1240) {
            return 107;
        }
        if (count < 33900) {
            return 1131;
        }
        return 32768;
    }

    // The bounds of the outline: those of its points and of the farthest
    // reach of its curves, not of their control points, written in its own
    // bounds
    internal static double[] CFF2Bounds(CFF2Glyph g) {
        double[] b = g.bounds;
        b[0] = double.PositiveInfinity;
        b[1] = double.PositiveInfinity;
        b[2] = double.NegativeInfinity;
        b[3] = double.NegativeInfinity;
        List<long> p = g.points;
        int at = 0;
        foreach (byte op in g.ops) {
            double x0;
            double x1;
            double y0;
            double y1;
            if (op == 'C') {
                SVGGradient.CubicReach(p[at - 2], p[at], p[at + 2], p[at + 4], out x0, out x1);
                SVGGradient.CubicReach(p[at - 1], p[at + 1], p[at + 3], p[at + 5], out y0, out y1);
                at += 6;
            } else {
                x0 = p[at];
                x1 = x0;
                y0 = p[at + 1];
                y1 = y0;
                at += 2;
            }
            b[0] = Math.Min(b[0], x0);
            b[1] = Math.Min(b[1], y0);
            b[2] = Math.Max(b[2], x1);
            b[3] = Math.Max(b[3], y1);
        }
        return b;
    }

    // Appends an integer operand of a charstring or a DICT, in the fewest
    // bytes, -32768 to 32767
    internal static void AppendCFFInt(CFFSubset.ByteBuffer b, long v) {
        if (v >= -107 && v <= 107) {
            b.Add((int) (v + 139));
        } else if (v >= 108 && v <= 1131) {
            v -= 108;
            b.Add((int) ((v >> 8) + 247));
            b.Add((int) v);
        } else if (v >= -1131 && v <= -108) {
            v = -v - 108;
            b.Add((int) ((v >> 8) + 251));
            b.Add((int) v);
        } else {
            v = Math.Max(-32768, Math.Min(v, 32767));
            b.Add(28);
            b.Add((int) (v >> 8));
            b.Add((int) v);
        }
    }

    // Appends the Type 2 charstring of the outline and the advance width: the
    // width, then each contour's moveto and its lines and curves, at most 48
    // operands to an operator, and endchar
    internal static void AppendCharString(CFFSubset.ByteBuffer cs, CFF2Glyph g, long advance) {
        AppendCFFInt(cs, advance);
        List<long> p = g.points;
        long x = 0;
        long y = 0;
        int at = 0;
        int args = 0;
        int pending = 0;    // The operator of the operands written, not yet written itself
        foreach (byte op in g.ops) {
            int count = 2;
            int operatorOf = 21;
            if (op == 'L') {
                operatorOf = 5;
            } else if (op == 'C') {
                count = 6;
                operatorOf = 8;
            }
            if (pending != 0 && (operatorOf != pending || operatorOf == 21 || args + count > 48)) {
                cs.Add(pending);
                pending = 0;
                args = 0;
            }
            for (int k = 0; k < count; k += 2) {
                AppendCFFInt(cs, p[at] - x);
                AppendCFFInt(cs, p[at + 1] - y);
                x = p[at];
                y = p[at + 1];
                at += 2;
            }
            pending = operatorOf;
            args += count;
        }
        if (pending != 0) {
            cs.Add(pending);
        }
        cs.Add(14);
    }

    // The size of the INDEX of the objects
    private static int CFFIndexSize(List<byte[]> objects) {
        int size = 0;
        foreach (byte[] obj in objects) {
            size += obj.Length;
        }
        return CFFIndexSize(objects.Count, size);
    }

    // The size of an INDEX of the count of objects, of the size in all, as
    // CFFSubset.appendIndex writes it
    private static int CFFIndexSize(int count, int size) {
        if (count == 0) {
            return 2;
        }
        return 3 + (count + 1) * CFFOffSize(size) + size;
    }

    // The size of the offsets of an INDEX of objects of the size in all
    private static int CFFOffSize(int size) {
        int offSize = 1;
        while (offSize < 4 && size + 1 >= 1 << (8 * offSize)) {
            offSize++;
        }
        return offSize;
    }

    // Appends the INDEX of the objects written one after another in data,
    // each ending where ends has it, as CFFSubset.appendIndex writes it
    private static void AppendCFFIndex(CFFSubset.ByteBuffer output, CFFSubset.ByteBuffer data, int[] ends) {
        output.Add2(ends.Length);
        if (ends.Length == 0) {
            return;
        }
        int offSize = CFFOffSize(data.Count);
        output.Add(offSize);
        for (int i = 0; i <= ends.Length; i++) {
            int offset = 1 + (i == 0 ? 0 : ends[i - 1]);
            for (int j = offSize - 1; j >= 0; j--) {
                output.Add(offset >> (8 * j));
            }
        }
        output.Add(data);
    }

    // The CFF table of the instance, a CIDFont of the name, of the
    // charstrings, written one after another in one buffer, each ending
    // where ends has it, and of the bounds of all its glyphs
    internal static byte[] WriteCFF(
            string name, CFFSubset.ByteBuffer charStrings, int[] ends, long[] bbox, double[] fontMatrix) {
        int numGlyphs = ends.Length;
        // The strings of the ROS, Adobe and Identity, are the first two SIDs
        // past the standard strings
        List<byte[]> strings = new List<byte[]> {Encoding.ASCII.GetBytes("Adobe"), Encoding.ASCII.GetBytes("Identity")};
        byte[] priv = {139, 20, 139, 21};   // defaultWidthX 0, nominalWidthX 0
        // The charset: the CIDs 1 to numGlyphs-1, of the glyphs 1 and on
        List<byte> charsetList = new List<byte> {2};
        if (numGlyphs > 1) {
            charsetList.AddRange(new byte[] {0, 1, (byte) ((numGlyphs - 2) >> 8), (byte) (numGlyphs - 2)});
        }
        byte[] charset = charsetList.ToArray();
        byte[] fdSelect = {3, 0, 1, 0, 0, 0, (byte) (numGlyphs >> 8), (byte) numGlyphs};
        byte[] header = {1, 0, 4, 4};
        CFFSubset.ByteBuffer names = new CFFSubset.ByteBuffer();
        CFFSubset.appendIndex(names, new List<byte[]> {Encoding.UTF8.GetBytes(name)});
        CFFSubset.ByteBuffer stringIndex = new CFFSubset.ByteBuffer();
        CFFSubset.appendIndex(stringIndex, strings);
        CFFSubset.ByteBuffer globalSubrs = new CFFSubset.ByteBuffer();
        CFFSubset.appendIndex(globalSubrs, new List<byte[]>());
        int topSize = CFFIndexSize(new List<byte[]> {TopDict(numGlyphs, bbox, fontMatrix, 0, 0, 0, 0)});
        int charsetAt = header.Length + names.ToBytes().Length + topSize + stringIndex.ToBytes().Length
                + globalSubrs.ToBytes().Length;
        int fdSelectAt = charsetAt + charset.Length;
        int charStringsAt = fdSelectAt + fdSelect.Length;
        int fdArrayAt = charStringsAt + CFFIndexSize(numGlyphs, charStrings.Count);
        int fdArraySize = CFFIndexSize(new List<byte[]> {FDDict(priv.Length, 0)});
        int privateAt = fdArrayAt + fdArraySize;
        CFFSubset.ByteBuffer cff = new CFFSubset.ByteBuffer(privateAt + priv.Length);
        cff.Add(header);
        cff.Add(names.ToBytes());
        CFFSubset.appendIndex(cff, new List<byte[]> {
                TopDict(numGlyphs, bbox, fontMatrix, charsetAt, fdSelectAt, charStringsAt, fdArrayAt)});
        cff.Add(stringIndex.ToBytes());
        cff.Add(globalSubrs.ToBytes());
        cff.Add(charset);
        cff.Add(fdSelect);
        AppendCFFIndex(cff, charStrings, ends);
        CFFSubset.appendIndex(cff, new List<byte[]> {FDDict(priv.Length, privateAt)});
        cff.Add(priv);
        return cff.ToBytes();
    }

    // The Font DICT of the instance, of the Private DICT of the size at the
    // offset
    private static byte[] FDDict(int privateSize, int privateOffset) {
        CFFSubset.ByteBuffer d = new CFFSubset.ByteBuffer();
        d.Add(CFFSubset.IDENTITY_MATRIX);
        AppendCFFInt(d, privateSize);
        CFFSubset.appendOffset(d, privateOffset);
        d.Add(18);
        return d.ToBytes();
    }

    // The Top DICT of the instance, of the offsets of its charset, FDSelect,
    // CharStrings and FDArray
    private static byte[] TopDict(int numGlyphs, long[] bbox, double[] fontMatrix,
            int charset, int fdSelect, int charStringsAt, int fdArray) {
        CFFSubset.ByteBuffer d = new CFFSubset.ByteBuffer();
        AppendCFFInt(d, 391);
        AppendCFFInt(d, 392);
        AppendCFFInt(d, 0);
        d.Add(12);
        d.Add(30);  // ROS
        // FontBBox between the ROS and the FontMatrix, as fonts have it: a
        // reader, veraPDF 1.30, took the operands of the ROS for those of a
        // FontMatrix right after it
        foreach (long v in bbox) {
            AppendCFFInt(d, v);
        }
        d.Add(5);   // FontBBox
        if (fontMatrix != null) {
            foreach (double v in fontMatrix) {
                AppendCFFReal(d, v);
            }
            d.Add(12);
            d.Add(7);
        } else {
            d.Add(CFFSubset.THOUSANDTH_MATRIX);
        }
        // CIDCount, in the five-byte form past 32767: a font may have 65,535
        // glyphs, as Noto Sans CJK has
        if (numGlyphs > 32767) {
            CFFSubset.appendOffset(d, numGlyphs);
        } else {
            AppendCFFInt(d, numGlyphs);
        }
        d.Add(12);
        d.Add(34);
        CFFSubset.appendOffset(d, charset);
        d.Add(15);
        CFFSubset.appendOffset(d, fdSelect);
        d.Add(12);
        d.Add(37);
        CFFSubset.appendOffset(d, charStringsAt);
        d.Add(17);
        CFFSubset.appendOffset(d, fdArray);
        d.Add(12);
        d.Add(36);
        return d.ToBytes();
    }

    // Appends a real operand of a DICT, its nibbles after the byte 30, of the
    // number written with up to 8 significant digits
    internal static void AppendCFFReal(CFFSubset.ByteBuffer b, double v) {
        string text = FormatG8(v);
        List<int> nibbles = new List<int>();
        for (int i = 0; i < text.Length; i++) {
            char c = text[i];
            if (c >= '0' && c <= '9') {
                nibbles.Add(c - '0');
            } else if (c == '.') {
                nibbles.Add(0xa);
            } else if (c == '-') {
                nibbles.Add(0xe);
            } else if (c == 'e' && i + 1 < text.Length && text[i + 1] == '-') {
                nibbles.Add(0xc);
                i++;
            } else if (c == 'e') {
                nibbles.Add(0xb);
                if (i + 1 < text.Length && text[i + 1] == '+') {
                    i++;
                }
            }
        }
        nibbles.Add(0xf);
        if (nibbles.Count % 2 == 1) {
            nibbles.Add(0xf);
        }
        b.Add(30);
        for (int i = 0; i < nibbles.Count; i += 2) {
            b.Add(nibbles[i] << 4 | nibbles[i + 1]);
        }
    }

    // The number as Go's strconv.FormatFloat(v, 'g', 8, 64) writes it: its 8
    // significant digits, rounded half to even, without the zeros that end
    // them, in the form of an exponent, as 1e-05, for one of an exponent less
    // than -4 or 8 and more
    internal static string FormatG8(double v) {
        if (double.IsNaN(v)) {
            return "NaN";
        }
        if (double.IsInfinity(v)) {
            return v > 0 ? "+Inf" : "-Inf";
        }
        // The exact digits of the number, more than enough to round it
        string e = v.ToString("E40", CultureInfo.InvariantCulture);
        bool negative = e[0] == '-';
        if (negative) {
            e = e.Substring(1);
        }
        int ePos = e.IndexOf('E');
        string all = e.Substring(0, ePos).Replace(".", "");
        int exp = int.Parse(e.Substring(ePos + 1), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture);
        StringBuilder text = new StringBuilder();
        if (negative) {
            text.Append('-');
        }
        if (all.TrimEnd('0').Length == 0) {
            return text.Append('0').ToString();
        }
        char[] digits = all.Substring(0, 8).ToCharArray();
        string rest = all.Substring(8);
        bool roundUp = rest[0] > '5' || (rest[0] == '5'
                && (rest.Substring(1).TrimEnd('0').Length > 0 || (digits[7] - '0') % 2 == 1));
        if (roundUp) {
            int i = 7;
            while (i >= 0 && digits[i] == '9') {
                digits[i] = '0';
                i--;
            }
            if (i < 0) {
                digits[0] = '1';
                exp++;
            } else {
                digits[i]++;
            }
        }
        string d = new string(digits).TrimEnd('0');
        int dp = exp + 1;   // The digits before the point
        if (exp < -4 || exp >= 8) {
            text.Append(d[0]);
            if (d.Length > 1) {
                text.Append('.').Append(d, 1, d.Length - 1);
            }
            text.Append('e').Append(exp < 0 ? '-' : '+');
            text.Append(Math.Abs(exp).ToString("00", CultureInfo.InvariantCulture));
        } else if (dp <= 0) {
            text.Append("0.").Append('0', -dp).Append(d);
        } else if (dp >= d.Length) {
            text.Append(d).Append('0', dp - d.Length);
        } else {
            text.Append(d, 0, dp).Append('.').Append(d, dp, d.Length - dp);
        }
        return text.ToString();
    }

    // The advance widths of the hmtx table of a font of CFF2 outlines, whose
    // side bearings are those of the outlines of each instance, and its CFF2
    // table
    private static Points ReadCFF2Metrics(Shape shape) {
        Sfnt maxp = shape.Needed("maxp");
        Sfnt hhea = shape.Needed("hhea");
        Sfnt hmtx = shape.Needed("hmtx");
        long numGlyphs = maxp.U16(4);
        long numMetrics = hhea.U16(34);
        if (numMetrics == 0 || numMetrics > numGlyphs) {
            throw Bad("no horizontal metrics");
        }
        Points points = new Points();
        points.x = new int[0];
        points.y = new int[0];
        points.components = new Component[0];
        points.advance = new long[numGlyphs];
        points.lsb = new long[numGlyphs];
        for (long gid = 0; gid < numGlyphs; gid++) {
            points.advance[gid] = hmtx.U16(4 * Math.Min(gid, numMetrics - 1));
        }
        shape.cff2 = ReadCFF2(shape.Needed("CFF2"), numGlyphs);
        return points;
    }

    // Adds to each advance width its delta at the coordinates, of the HVAR
    // table, by its delta-set index map or by the glyph's own index
    private void ApplyHVAR() {
        Sfnt hvar = shape.Table("HVAR");
        if (hvar.IsNull()) {
            return;
        }
        if (hvar.U16(0) != 1) {
            throw Bad("an HVAR table of an unknown version");
        }
        ItemVarStore store = new ItemVarStore(hvar, hvar.U32(4), coords);
        long mapAt = hvar.U32(8);
        for (long gid = 0; gid < p.advance.Length; gid++) {
            long outer = 0;
            long inner = gid;
            if (mapAt != 0) {
                DeltaSetIndex(hvar, mapAt, gid, out outer, out inner);
            }
            p.advance[gid] = Math.Max(OtRound(p.advance[gid] + store.Delta(outer, inner)), 0);
        }
    }

    // The outer and inner index of the item of the glyph in the delta-set
    // index map at the offset; the last one for a glyph past them
    private static void DeltaSetIndex(Sfnt t, long at, long gid, out long outer, out long inner) {
        long format = t.U8(at);
        long entryFormat = t.U8(at + 1);
        long count;
        long data;
        if (format == 0) {
            count = t.U16(at + 2);
            data = at + 4;
        } else if (format == 1) {
            count = t.U32(at + 2);
            data = at + 6;
        } else {
            throw Bad("a delta-set index map of an unknown format");
        }
        if (count == 0) {
            outer = 0;
            inner = gid;
            return;
        }
        long size = (entryFormat >> 4 & 3) + 1;
        int innerBits = (int) (entryFormat & 15) + 1;
        long entry = 0;
        long record = data + size * Math.Min(gid, count - 1);
        for (long k = 0; k < size; k++) {
            entry = entry << 8 | t.U8(record + k);
        }
        outer = entry >> innerBits;
        inner = entry & ((1L << innerBits) - 1);
    }

    // The font of the instance of a font of CFF2 outlines: its CFF table, and
    // its metrics of its outlines and of the HVAR table
    private byte[] CFF2Instance() {
        CFF2Font font = shape.cff2;
        ApplyHVAR();
        CFF2Runner runner = new CFF2Runner(font, CFF2_WORK_PER_BYTE * font.t.length + (CFF2_WORK_PER_BYTE << 16));
        if (font.vstore >= 0) {
            runner.store = new ItemVarStore(font.t, font.vstore + 2, coords);
        }
        int numGlyphs = font.charStrings.Length;
        glyphs = new Glyph[numGlyphs];
        bounds = new long[numGlyphs][];
        // The charstrings written one after another in one buffer, each ending
        // where ends has it
        CFFSubset.ByteBuffer charStrings = new CFFSubset.ByteBuffer((int) font.t.length);
        int[] ends = new int[numGlyphs];
        bool first = true;
        long[] bbox = new long[4];
        for (int gid = 0; gid < numGlyphs; gid++) {
            CFF2Glyph glyph = runner.Outline(gid);
            p.lsb[gid] = 0;
            bounds[gid] = new long[4];
            if (!glyph.empty) {
                double[] b = glyph.bounds;
                long[] g = {
                    (long) Math.Floor(b[0]), (long) Math.Floor(b[1]), (long) Math.Ceiling(b[2]),
                    (long) Math.Ceiling(b[3])};
                glyphs[gid].contours = 1;
                bounds[gid] = g;
                p.lsb[gid] = g[0];
                if (first) {
                    Array.Copy(g, bbox, 4);
                    first = false;
                } else {
                    bbox = new long[] {
                        Math.Min(bbox[0], g[0]), Math.Min(bbox[1], g[1]),
                        Math.Max(bbox[2], g[2]), Math.Max(bbox[3], g[3])};
                }
            }
            AppendCharString(charStrings, glyph, p.advance[gid]);
            ends[gid] = charStrings.Count;
        }
        SortedDictionary<string, byte[]> tables = new SortedDictionary<string, byte[]>(StringComparer.Ordinal);
        foreach (KeyValuePair<string, long[]> e in shape.tables) {
            if (Array.IndexOf(DROP_FROM_INSTANCE, e.Key) < 0 && e.Key != "CFF2" && e.Key != "BASE") {
                tables[e.Key] = new Sfnt(shape.file, e.Value[0], e.Value[1]).ToArray();
            }
        }
        string psName = "Instance";
        Sfnt name = shape.Table("name");
        if (!name.IsNull()) {
            psName = PostScriptName(name);
            tables["name"] = WriteName(name);
        }
        tables["CFF "] = WriteCFF(psName, charStrings, ends, bbox, font.fontMatrix);
        tables["hmtx"] = WriteHmtx();
        byte[] head = WriteHead();
        SetU16(head, 50, 0);    // indexToLocFormat, of no loca table
        tables["head"] = head;
        tables["hhea"] = WriteHhea();
        PatchMetrics(tables);
        Sfnt gpos = shape.Table("GPOS");
        if (!gpos.IsNull()) {
            tables["GPOS"] = PatchGpos(gpos);
        }
        byte[] cmap = RvrnCmap();
        if (cmap != null) {
            tables["cmap"] = cmap;
        }
        return WriteSfnt(tables);
    }

    internal sealed partial class ItemVarStore {
        // The scalars of the regions of the item variation data of the index,
        // at the coordinates
        internal double[] RegionScalars(long outer) {
            if (outer < 0 || outer >= data.Count) {
                throw Bad("a vsindex of item variation data the store has not");
            }
            long d = data[(int) outer];
            long count = t.U16(d + 4);
            double[] result = new double[count];
            for (long k = 0; k < count; k++) {
                long region = t.U16(d + 6 + 2 * k);
                if (region >= scalars.Count) {
                    throw Bad("an item variation of a region that is not in the list");
                }
                result[k] = scalars[(int) region];
            }
            return result;
        }
    }
}
}   // End of namespace PDFjet.NET

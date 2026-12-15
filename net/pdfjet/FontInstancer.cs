/*
 * FontInstancer.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// An instance of a variable font made, as Go's varfont.go makes it, byte
/// for byte: the font's tables and glyphs read (Parse), the axes at the
/// values given (At), the glyphs' points moved by the gvar deltas, and the
/// instance's tables written (Instance). The instances of a variable font of
/// CFF2 outlines are made in FontInstancerCFF2.cs. Each offset read is
/// checked and reckoned in long: a font cut short or made up is an
/// InvalidDataException with the words "Invalid variable font", never an
/// index out of range.
/// </summary>
internal sealed partial class FontInstancer {

    // A table of a font, or the whole font, read with every offset checked
    internal struct Sfnt {
        internal readonly byte[] b;
        internal readonly long start;
        internal readonly long length;

        internal Sfnt(byte[] b, long start, long length) {
            this.b = b;
            this.start = start;
            this.length = length;
        }

        internal Sfnt(byte[] b) : this(b, 0, b.Length) {
        }

        internal bool IsNull() {
            return b == null;
        }

        internal long U8(long at) {
            if (at < 0 || at >= length) {
                throw Bad("an offset outside its table");
            }
            return b[start + at];
        }

        internal long I8(long at) {
            return (sbyte) U8(at);
        }

        internal long U16(long at) {
            if (at < 0 || at > length - 2) {
                throw Bad("an offset outside its table");
            }
            long i = start + at;
            return b[i] << 8 | b[i + 1];
        }

        internal long I16(long at) {
            return (short) U16(at);
        }

        // The unsigned 32 bits at the offset; one over 2^31, more than any
        // font has bytes, is an invalid font, as in Go
        internal long U32(long at) {
            long v = U16(at) << 16 | U16(at + 2);
            if (v > int.MaxValue) {
                throw Bad("an offset or a count too large");
            }
            return v;
        }

        internal long I32(long at) {
            return (int) (uint) (U16(at) << 16 | U16(at + 2));
        }

        internal double F2Dot14(long at) {
            return I16(at) / 16384.0;
        }

        internal double Fixed(long at) {
            return I32(at) / 65536.0;
        }

        internal Sfnt Slice(long from, long to) {
            if (from < 0 || to < from || to > length) {
                throw Bad("a table or a record outside the font");
            }
            return new Sfnt(b, start + from, to - from);
        }

        internal byte[] ToArray() {
            byte[] copy = new byte[length];
            Array.Copy(b, start, copy, 0, length);
            return copy;
        }

        internal string Tag(long at) {
            Sfnt t = Slice(at, at + 4);
            return Encoding.GetEncoding(28591).GetString(t.b, (int) t.start, 4);
        }
    }

    internal static Exception Bad(string what) {
        return new InvalidDataException("Invalid variable font: " + what + ".");
    }

    internal static long OtRound(double v) {
        return (long) Math.Floor(v + 0.5);
    }

    internal sealed class Axis {
        internal string tag;
        internal double min;
        internal double defValue;
        internal double max;
        internal double value;          // The user's value, in the axis's range
        internal double normalized;     // In -1..1, after avar

        // The tag without the spaces that pad it to four letters
        internal string Name() {
            return tag.TrimEnd(' ');
        }
    }

    internal const int ARGS_ARE_WORDS = 0x0001;
    internal const int ARGS_ARE_XY_VALUES = 0x0002;
    internal const int WE_HAVE_A_SCALE = 0x0008;
    internal const int MORE_COMPONENTS = 0x0020;
    internal const int WE_HAVE_AN_X_AND_Y_SCALE = 0x0040;
    internal const int WE_HAVE_A_TWO_BY_TWO = 0x0080;
    internal const int WE_HAVE_INSTRUCTIONS = 0x0100;
    internal const int OVERLAP_COMPOUND = 0x0400;
    internal const int SCALED_COMPONENT_OFFSET = 0x0800;

    // A glyph: its contours, points and components are ranges of the font's
    // arrays of them
    internal struct Glyph {
        internal int contours;          // -1 for a composite glyph, 0 for one of no outline
        internal int endsStart;
        internal int endsCount;
        internal int pointsStart;
        internal int pointsCount;
        internal int componentsStart;
        internal int componentsCount;
        internal int xMin;
    }

    internal struct Component {
        internal int flags;
        internal int gid;
        internal int arg1;              // The offset, or the numbers of the points matched
        internal int arg2;
        internal byte[] transform;      // The scale or the 2x2 matrix, as read
        internal double a;
        internal double b;
        internal double c;
        internal double d;
    }

    // What the instances of a font share: its tables, the contours of its
    // glyphs and their flags, which no instance changes
    internal sealed class Shape {
        internal byte[] file;
        internal Dictionary<string, long[]> tables = new Dictionary<string, long[]>();
        internal Glyph[] glyphs;
        internal List<int> endPts = new List<int>();
        internal List<bool> onCurve = new List<bool>();
        internal CFF2Font cff2;     // The CFF2 table of a variable .otf, null for a .ttf

        internal Sfnt Table(string tag) {
            long[] r;
            if (!tables.TryGetValue(tag, out r)) {
                return default(Sfnt);
            }
            return new Sfnt(file, r[0], r[1]);
        }

        internal Sfnt Needed(string tag) {
            Sfnt t = Table(tag);
            if (t.IsNull()) {
                throw Bad("no " + tag + " table");
            }
            return t;
        }
    }

    // What each instance moves: a copy of the font's points, components and
    // metrics
    internal sealed class Points {
        internal int[] x;
        internal int[] y;
        internal Component[] components;
        internal long[] advance;
        internal long[] lsb;

        internal Points Copy() {
            Points p = new Points();
            p.x = (int[]) x.Clone();
            p.y = (int[]) y.Clone();
            p.components = (Component[]) components.Clone();
            p.advance = (long[]) advance.Clone();
            p.lsb = (long[]) lsb.Clone();
            return p;
        }
    }

    // The font read: its tables, its axes checked, and its glyphs
    internal static Shape Parse(byte[] file, out Points points) {
        Shape shape = new Shape();
        shape.file = file;
        ReadTables(shape);
        if (shape.tables.ContainsKey("CFF2")) {
            if (!shape.tables.ContainsKey("fvar")) {
                throw new InvalidDataException("The font is not a variable font: it has no fvar table.");
            }
            foreach (string tag in new string[] {"head", "hhea", "hmtx", "maxp"}) {
                shape.Needed(tag);
            }
            ReadAxes(shape, null);  // Checks the axes
            points = ReadCFF2Metrics(shape);
            return shape;
        }
        if (!shape.tables.ContainsKey("fvar") || !shape.tables.ContainsKey("gvar")) {
            throw new InvalidDataException(
                    "The font is not a variable font: it has no fvar table, or neither a gvar nor a CFF2 table.");
        }
        foreach (string tag in new string[] {"head", "hhea", "hmtx", "maxp", "loca", "glyf"}) {
            shape.Needed(tag);
        }
        ReadAxes(shape, null);  // Checks the axes
        points = ReadGlyphs(shape);
        return shape;
    }

    private static void ReadTables(Shape shape) {
        Sfnt f = new Sfnt(shape.file);
        long version = f.length >= 4 ? f.U16(0) << 16 | f.U16(2) : 0;
        if (version != 0x00010000 && version != 0x74727565 && version != 0x4F54544F) {
            throw new InvalidDataException("Not a TrueType or OpenType font.");
        }
        long count = f.U16(4);
        for (long i = 0; i < count; i++) {
            long record = 12 + 16 * i;
            string tag = f.Tag(record);
            long offset = f.U32(record + 8);
            long length = f.U32(record + 12);
            if (length > f.length - offset) {
                throw Bad("the " + tag + " table outside the font");
            }
            f.Slice(offset, offset + length);
            shape.tables[tag] = new long[] {offset, length};
        }
    }

    // The axes of the fvar table at the values given: each in its range, one
    // not given at its default, and normalized (before avar)
    internal static List<Axis> ReadAxes(Shape shape, IDictionary<string, float> values) {
        Sfnt fvar = shape.Needed("fvar");
        long axesOffset = fvar.U16(4);
        long count = fvar.U16(8);
        long size = fvar.U16(10);
        if (size < 20 || count == 0) {
            throw Bad("an fvar table with no axes");
        }
        List<Axis> axes = new List<Axis>();
        int used = 0;
        for (long i = 0; i < count; i++) {
            long record = axesOffset + i * size;
            Axis axis = new Axis();
            axis.tag = fvar.Tag(record);
            axis.min = fvar.Fixed(record + 4);
            axis.defValue = fvar.Fixed(record + 8);
            axis.max = fvar.Fixed(record + 12);
            if (axis.min > axis.defValue || axis.defValue > axis.max) {
                throw Bad("the axis " + axis.tag + " has its default outside its range");
            }
            axis.value = axis.defValue;
            float v;
            if (values != null && values.TryGetValue(axis.Name(), out v)) {
                used++;
                if (float.IsNaN(v)) {
                    throw new ArgumentException("The value of the axis " + axis.tag + " is not a number.");
                }
                axis.value = Math.Min(Math.Max((double) v, axis.min), axis.max);
            }
            if (axis.value < axis.defValue) {
                axis.normalized = (axis.value - axis.defValue) / (axis.defValue - axis.min);
            } else if (axis.value > axis.defValue) {
                axis.normalized = (axis.value - axis.defValue) / (axis.max - axis.defValue);
            }
            axes.Add(axis);
        }
        if (values != null && used < values.Count) {
            List<string> tags = new List<string>();
            foreach (Axis axis in axes) {
                tags.Add(axis.Name());
            }
            List<string> unknown = new List<string>();
            foreach (string tag in values.Keys) {
                if (!tags.Contains(tag)) {
                    unknown.Add(tag);
                }
            }
            unknown.Sort(StringComparer.Ordinal);
            throw new ArgumentException("The font has no axis " + string.Join(", ", unknown)
                    + ": its axes are " + string.Join(", ", tags) + ".");
        }
        return axes;
    }

    // The normalized values mapped by the avar table, then rounded to 2.14,
    // as the deltas are reckoned with them
    private static void ApplyAvar(Shape shape, List<Axis> axes) {
        Sfnt avar = shape.Table("avar");
        if (!avar.IsNull()) {
            if (avar.U16(0) != 1) {
                throw new NotSupportedException("The font's avar table is of version "
                        + avar.U16(0).ToString(CultureInfo.InvariantCulture) + ": PDFjet reads version 1.");
            }
            if (avar.U16(6) != axes.Count) {
                throw Bad("an avar table not of the axes of the fvar table");
            }
            long at = 8;
            foreach (Axis axis in axes) {
                long count = avar.U16(at);
                double v = axis.normalized;
                double mapped = v;
                for (long j = 0; j < count; j++) {
                    double from = avar.F2Dot14(at + 2 + 4 * j);
                    double to = avar.F2Dot14(at + 4 + 4 * j);
                    if (v == from) {
                        mapped = to;
                        break;
                    }
                    if (v < from) {
                        if (j > 0) {
                            double fromBefore = avar.F2Dot14(at + 4 * j - 2);
                            double toBefore = avar.F2Dot14(at + 4 * j);
                            if (from > fromBefore) {
                                mapped = toBefore + (v - fromBefore) * (to - toBefore) / (from - fromBefore);
                            }
                        }
                        break;
                    }
                }
                axis.normalized = mapped;
                at += 2 + 4 * count;
            }
        }
        foreach (Axis axis in axes) {
            axis.normalized = OtRound(axis.normalized * 16384) / 16384.0;
        }
    }

    private static Points ReadGlyphs(Shape shape) {
        Sfnt head = shape.Needed("head");
        Sfnt maxp = shape.Needed("maxp");
        Sfnt hhea = shape.Needed("hhea");
        Sfnt hmtx = shape.Needed("hmtx");
        Sfnt loca = shape.Needed("loca");
        Sfnt glyf = shape.Needed("glyf");
        long numGlyphs = maxp.U16(4);
        bool longLoca = head.I16(50) == 1;
        long numMetrics = hhea.U16(34);
        if (numMetrics == 0) {
            throw Bad("no horizontal metrics");
        }
        Points points = new Points();
        points.advance = new long[numGlyphs];
        points.lsb = new long[numGlyphs];
        shape.glyphs = new Glyph[numGlyphs];
        List<int> xs = new List<int>();
        List<int> ys = new List<int>();
        List<Component> components = new List<Component>();
        List<byte> flags = new List<byte>();
        for (long gid = 0; gid < numGlyphs; gid++) {
            if (gid < numMetrics) {
                points.advance[gid] = hmtx.U16(4 * gid);
                points.lsb[gid] = hmtx.I16(4 * gid + 2);
            } else {
                points.advance[gid] = points.advance[numMetrics - 1];
                points.lsb[gid] = hmtx.I16(4 * numMetrics + 2 * (gid - numMetrics));
            }
            long start;
            long end;
            if (longLoca) {
                start = loca.U32(4 * gid);
                end = loca.U32(4 * gid + 4);
            } else {
                start = 2 * loca.U16(2 * gid);
                end = 2 * loca.U16(2 * gid + 2);
            }
            if (start == end) {
                continue;
            }
            shape.glyphs[gid] = ReadGlyph(glyf.Slice(start, end), shape, xs, ys, components, flags);
        }
        points.x = xs.ToArray();
        points.y = ys.ToArray();
        points.components = components.ToArray();
        return points;
    }

    private static Glyph ReadGlyph(
            Sfnt g, Shape shape, List<int> xs, List<int> ys, List<Component> components, List<byte> flags) {
        Glyph glyph = new Glyph();
        glyph.contours = (int) g.I16(0);
        glyph.xMin = (int) g.I16(2);
        if (glyph.contours < 0) {
            glyph.contours = -1;
            glyph.componentsStart = components.Count;
            long at = 10;
            while (true) {
                Component c = new Component();
                c.flags = (int) g.U16(at);
                c.gid = (int) g.U16(at + 2);
                c.a = 1;
                c.d = 1;
                at += 4;
                if ((c.flags & ARGS_ARE_WORDS) != 0 && (c.flags & ARGS_ARE_XY_VALUES) != 0) {
                    c.arg1 = (int) g.I16(at);
                    c.arg2 = (int) g.I16(at + 2);
                    at += 4;
                } else if ((c.flags & ARGS_ARE_WORDS) != 0) {
                    c.arg1 = (int) g.U16(at);
                    c.arg2 = (int) g.U16(at + 2);
                    at += 4;
                } else if ((c.flags & ARGS_ARE_XY_VALUES) != 0) {
                    c.arg1 = (int) g.I8(at);
                    c.arg2 = (int) g.I8(at + 1);
                    at += 2;
                } else {
                    c.arg1 = (int) g.U8(at);
                    c.arg2 = (int) g.U8(at + 1);
                    at += 2;
                }
                int size = 0;
                if ((c.flags & WE_HAVE_A_SCALE) != 0) {
                    size = 2;
                    c.a = g.F2Dot14(at);
                    c.d = c.a;
                } else if ((c.flags & WE_HAVE_AN_X_AND_Y_SCALE) != 0) {
                    size = 4;
                    c.a = g.F2Dot14(at);
                    c.d = g.F2Dot14(at + 2);
                } else if ((c.flags & WE_HAVE_A_TWO_BY_TWO) != 0) {
                    size = 8;
                    c.a = g.F2Dot14(at);
                    c.b = g.F2Dot14(at + 2);
                    c.c = g.F2Dot14(at + 4);
                    c.d = g.F2Dot14(at + 6);
                }
                c.transform = g.Slice(at, at + size).ToArray();
                at += size;
                components.Add(c);
                if ((c.flags & MORE_COMPONENTS) == 0) {
                    break;
                }
            }
            glyph.componentsCount = components.Count - glyph.componentsStart;
            return glyph;
        }
        long n = 0;
        glyph.endsStart = shape.endPts.Count;
        glyph.endsCount = glyph.contours;
        for (long i = 0; i < glyph.contours; i++) {
            long end = g.U16(10 + 2 * i);
            if (i > 0 && end < n) {
                throw Bad("a glyph whose contours end out of order");
            }
            shape.endPts.Add((int) end);
            n = end + 1;
        }
        long at2 = 12 + 2 * (long) glyph.contours;
        at2 += g.U16(at2 - 2);  // The instructions, left out
        flags.Clear();
        while (flags.Count < n) {
            byte f = (byte) g.U8(at2);
            at2++;
            flags.Add(f);
            if ((f & 0x08) != 0) {
                long repeat = g.U8(at2);
                at2++;
                for (long r = 0; r < repeat && flags.Count < n; r++) {
                    flags.Add(f);
                }
            }
        }
        glyph.pointsStart = xs.Count;
        glyph.pointsCount = (int) n;
        foreach (byte f in flags) {
            shape.onCurve.Add((f & 0x01) != 0);
        }
        long v = 0;
        foreach (byte f in flags) {
            if ((f & 0x02) != 0 && (f & 0x10) != 0) {
                v += g.U8(at2);
                at2++;
            } else if ((f & 0x02) != 0) {
                v -= g.U8(at2);
                at2++;
            } else if ((f & 0x10) == 0) {
                v += g.I16(at2);
                at2 += 2;
            }
            xs.Add((int) v);
        }
        v = 0;
        foreach (byte f in flags) {
            if ((f & 0x04) != 0 && (f & 0x20) != 0) {
                v += g.U8(at2);
                at2++;
            } else if ((f & 0x04) != 0) {
                v -= g.U8(at2);
                at2++;
            } else if ((f & 0x20) == 0) {
                v += g.I16(at2);
                at2 += 2;
            }
            ys.Add((int) v);
        }
        return glyph;
    }

    // Nested components deeper than this are refused: a glyph in a loop of
    // components, or a font made up to exhaust the stack
    private const int MAX_COMPONENT_DEPTH = 16;

    // The points of all composite glyphs, gathered from their components, at
    // most: 105,386 in Alegreya, the most of the fonts it was checked with
    private const long MAX_COMPOSITE_POINTS = 1 << 21;

    // The deltas a gvar table may apply, per byte of it: 0.43 points a byte
    // in the fonts it was checked with
    private const long GVAR_WORK_PER_BYTE = 16;

    private readonly Shape shape;
    internal readonly List<Axis> axes;
    private readonly double[] coords;
    private Points p;
    private Glyph[] glyphs;     // The font's, or for CFF2 outlines the instance's
    private long[] pp1x;
    private long[] pp2x;
    private long[][] bounds;
    private bool[] outlined;
    private bool[] boundsDone;
    private double[][] compositeX;
    private double[][] compositeY;
    private long compositePoints;

    // An instancer of the font at the values, its points not given yet
    internal FontInstancer(Shape shape, IDictionary<string, float> values) {
        this.shape = shape;
        axes = ReadAxes(shape, values ?? new Dictionary<string, float>());
        ApplyAvar(shape, axes);
        coords = new double[axes.Count];
        for (int i = 0; i < axes.Count; i++) {
            coords[i] = axes[i].normalized;
        }
    }

    // The instance of the font, its glyphs moved from these points
    internal byte[] Instance(Points points) {
        p = points;
        if (shape.cff2 != null) {
            return CFF2Instance();
        }
        glyphs = shape.glyphs;
        MoveGlyphs();
        SortedDictionary<string, byte[]> tables = new SortedDictionary<string, byte[]>(StringComparer.Ordinal);
        foreach (KeyValuePair<string, long[]> e in shape.tables) {
            if (Array.IndexOf(DROP_FROM_INSTANCE, e.Key) < 0) {
                tables[e.Key] = new Sfnt(shape.file, e.Value[0], e.Value[1]).ToArray();
            }
        }
        byte[] loca;
        tables["glyf"] = WriteGlyphs(out loca);
        tables["loca"] = loca;
        tables["hmtx"] = WriteHmtx();
        tables["head"] = WriteHead();
        tables["hhea"] = WriteHhea();
        tables["maxp"] = WriteMaxp();
        PatchMetrics(tables);
        Sfnt gpos = shape.Table("GPOS");
        if (!gpos.IsNull()) {
            tables["GPOS"] = PatchGpos(gpos);
        }
        Sfnt name = shape.Table("name");
        if (!name.IsNull()) {
            tables["name"] = WriteName(name);
        }
        byte[] cmap = RvrnCmap();
        if (cmap != null) {
            tables["cmap"] = cmap;
        }
        return WriteSfnt(tables);
    }

    // The tables an instance leaves out: those of the variations, and those
    // of hinting, which an instance has not
    internal static readonly string[] DROP_FROM_INSTANCE = {
        "fvar", "gvar", "avar", "HVAR", "VVAR", "MVAR", "STAT", "cvar", "fpgm", "prep", "cvt ", "gasp",
        "hdmx", "LTSH", "VDMX", "vhea", "vmtx", "VORG", "DSIG",
    };

    private void MoveGlyphs() {
        int count = glyphs.Length;
        GvarReader reader = new GvarReader(shape.Needed("gvar"), axes.Count, count);
        pp1x = new long[count];
        pp2x = new long[count];
        for (int gid = 0; gid < count; gid++) {
            Glyph glyph = glyphs[gid];
            int n = glyph.contours < 0 ? glyph.componentsCount : glyph.pointsCount;
            long x1 = glyph.xMin - p.lsb[gid];
            long x2 = x1 + p.advance[gid];
            if (!reader.Deltas(gid, coords, shape, glyph, p, n + 4)) {
                pp1x[gid] = x1;
                pp2x[gid] = x2;
                continue;
            }
            double[] dx = reader.dx;
            double[] dy = reader.dy;
            if (glyph.contours < 0) {
                for (int i = 0; i < glyph.componentsCount; i++) {
                    int k = glyph.componentsStart + i;
                    if ((p.components[k].flags & ARGS_ARE_XY_VALUES) != 0) {
                        p.components[k].arg1 = (int) OtRound(p.components[k].arg1 + dx[i]);
                        p.components[k].arg2 = (int) OtRound(p.components[k].arg2 + dy[i]);
                    }
                }
            } else {
                for (int i = 0; i < glyph.pointsCount; i++) {
                    int k = glyph.pointsStart + i;
                    p.x[k] = (int) OtRound(p.x[k] + dx[i]);
                    p.y[k] = (int) OtRound(p.y[k] + dy[i]);
                }
            }
            pp1x[gid] = OtRound(x1 + dx[n]);
            pp2x[gid] = OtRound(x2 + dx[n + 1]);
        }
        bounds = new long[count][];
        outlined = new bool[count];
        boundsDone = new bool[count];
        compositeX = new double[count][];
        compositeY = new double[count][];
        for (int gid = 0; gid < count; gid++) {
            GlyphBounds(gid, 0);
        }
        for (int gid = 0; gid < count; gid++) {
            p.advance[gid] = Math.Max(pp2x[gid] - pp1x[gid], 0);
            p.lsb[gid] = bounds[gid][0] - pp1x[gid];
            if (glyphs[gid].contours == 0) {
                p.lsb[gid] = -pp1x[gid];
            }
        }
    }

    // The bounding box of the glyph as written, and whether it has one: of
    // its points, or of its components' points moved and transformed
    private long[] GlyphBounds(int gid, int depth) {
        if (boundsDone[gid]) {
            return bounds[gid];
        }
        if (depth > MAX_COMPONENT_DEPTH) {
            throw Bad("composite glyphs nested too deep, or in a loop");
        }
        Glyph glyph = glyphs[gid];
        long[] b = new long[4];
        bool has = false;
        if (glyph.contours > 0) {
            int s = glyph.pointsStart;
            b[0] = p.x[s];
            b[1] = p.y[s];
            b[2] = p.x[s];
            b[3] = p.y[s];
            for (int i = s; i < s + glyph.pointsCount; i++) {
                b[0] = Math.Min(b[0], p.x[i]);
                b[2] = Math.Max(b[2], p.x[i]);
                b[1] = Math.Min(b[1], p.y[i]);
                b[3] = Math.Max(b[3], p.y[i]);
            }
            has = true;
        } else if (glyph.contours < 0 && MovedOnly(glyph)) {
            for (int i = glyph.componentsStart; i < glyph.componentsStart + glyph.componentsCount; i++) {
                Component c = p.components[i];
                if (c.gid >= glyphs.Length) {
                    throw Bad("a component that is not a glyph of the font");
                }
                long[] cb = GlyphBounds(c.gid, depth + 1);
                if (!outlined[c.gid]) {
                    continue;
                }
                long[] moved = {cb[0] + c.arg1, cb[1] + c.arg2, cb[2] + c.arg1, cb[3] + c.arg2};
                if (!has) {
                    b = moved;
                    has = true;
                    continue;
                }
                b = new long[] {
                    Math.Min(b[0], moved[0]), Math.Min(b[1], moved[1]),
                    Math.Max(b[2], moved[2]), Math.Max(b[3], moved[3])};
            }
        } else if (glyph.contours < 0) {
            GlyphPoints(gid, depth);
            double[] xs = compositeX[gid];
            double[] ys = compositeY[gid];
            if (xs.Length > 0) {
                double xMin = xs[0];
                double yMin = ys[0];
                double xMax = xs[0];
                double yMax = ys[0];
                for (int i = 0; i < xs.Length; i++) {
                    xMin = Math.Min(xMin, xs[i]);
                    xMax = Math.Max(xMax, xs[i]);
                    yMin = Math.Min(yMin, ys[i]);
                    yMax = Math.Max(yMax, ys[i]);
                }
                b = new long[] {OtRound(xMin), OtRound(yMin), OtRound(xMax), OtRound(yMax)};
                has = true;
            }
        }
        bounds[gid] = b;
        outlined[gid] = has;
        boundsDone[gid] = true;
        return b;
    }

    // Whether each component of the composite glyph is only moved, by an
    // offset: its box is then its component's, moved
    private bool MovedOnly(Glyph glyph) {
        for (int i = glyph.componentsStart; i < glyph.componentsStart + glyph.componentsCount; i++) {
            int flags = p.components[i].flags;
            if ((flags & ARGS_ARE_XY_VALUES) == 0
                    || (flags & (WE_HAVE_A_SCALE | WE_HAVE_AN_X_AND_Y_SCALE | WE_HAVE_A_TWO_BY_TWO)) != 0) {
                return false;
            }
        }
        return true;
    }

    // The points of the glyph, its components' transformed and moved
    private void GlyphPoints(int gid, int depth) {
        if (compositeX[gid] != null) {
            return;
        }
        if (depth > MAX_COMPONENT_DEPTH) {
            throw Bad("composite glyphs nested too deep, or in a loop");
        }
        Glyph glyph = glyphs[gid];
        List<double> xs = new List<double>();
        List<double> ys = new List<double>();
        if (glyph.contours >= 0) {
            for (int i = glyph.pointsStart; i < glyph.pointsStart + glyph.pointsCount; i++) {
                xs.Add(p.x[i]);
                ys.Add(p.y[i]);
            }
        } else {
            for (int i = glyph.componentsStart; i < glyph.componentsStart + glyph.componentsCount; i++) {
                Component c = p.components[i];
                if (c.gid >= glyphs.Length) {
                    throw Bad("a component that is not a glyph of the font");
                }
                GlyphPoints(c.gid, depth + 1);
                double[] cx = compositeX[c.gid];
                double[] cy = compositeY[c.gid];
                compositePoints += cx.Length;
                if (compositePoints > MAX_COMPOSITE_POINTS) {
                    throw Bad("composite glyphs of too many points");
                }
                double dx;
                double dy;
                if ((c.flags & ARGS_ARE_XY_VALUES) != 0) {
                    dx = c.arg1;
                    dy = c.arg2;
                    if ((c.flags & SCALED_COMPONENT_OFFSET) != 0) {
                        double ox = dx;
                        dx = c.a * ox + c.c * dy;
                        dy = c.b * ox + c.d * dy;
                    }
                } else {
                    if (c.arg1 >= xs.Count || c.arg2 >= cx.Length) {
                        throw Bad("a component that matches a point it has not");
                    }
                    double x = cx[c.arg2];
                    double y = cy[c.arg2];
                    dx = xs[c.arg1] - (c.a * x + c.c * y);
                    dy = ys[c.arg1] - (c.b * x + c.d * y);
                }
                for (int k = 0; k < cx.Length; k++) {
                    double x = cx[k];
                    double y = cy[k];
                    xs.Add(c.a * x + c.c * y + dx);
                    ys.Add(c.b * x + c.d * y + dy);
                }
            }
        }
        compositeX[gid] = xs.ToArray();
        compositeY[gid] = ys.ToArray();
    }

    // The deltas of the gvar table for one glyph at a time, in buffers used
    // again for each
    private sealed class GvarReader {
        private readonly Sfnt t;
        private readonly int axisCount;
        private readonly long sharedTuples;
        private readonly long sharedCount;
        private readonly bool longOffsets;
        private readonly long dataStart;
        // What is left of the deltas the table may apply: a table made up to
        // apply many tuples to many points is refused, not worked through
        private long work;
        internal double[] dx = new double[0];
        internal double[] dy = new double[0];
        private double[] tx = new double[0];
        private double[] ty = new double[0];
        private bool[] touched = new bool[0];
        private readonly List<long> xs = new List<long>();
        private readonly List<long> ys = new List<long>();
        private readonly List<long> shared = new List<long>();
        private readonly List<long> points = new List<long>();
        private readonly List<int> refs = new List<int>();
        private readonly double[] peak;
        private readonly double[] start;
        private readonly double[] end;

        internal GvarReader(Sfnt t, int axisCount, int numGlyphs) {
            if (t.U16(0) != 1) {
                throw Bad("a gvar table of an unknown version");
            }
            this.t = t;
            this.axisCount = (int) t.U16(4);
            if (this.axisCount != axisCount) {
                throw Bad("a gvar table not of the axes of the fvar table");
            }
            sharedCount = t.U16(6);
            sharedTuples = t.U32(8);
            if (t.U16(12) != numGlyphs) {
                throw Bad("a gvar table not of the glyphs of the font");
            }
            longOffsets = (t.U16(14) & 1) != 0;
            dataStart = t.U32(16);
            work = GVAR_WORK_PER_BYTE * t.length + (GVAR_WORK_PER_BYTE << 16);
            peak = new double[axisCount];
            start = new double[axisCount];
            end = new double[axisCount];
        }

        private static double[] Reset(double[] buffer, int n) {
            if (buffer.Length < n) {
                return new double[n];
            }
            Array.Clear(buffer, 0, n);
            return buffer;
        }

        // The deltas of the glyph's n points (its points or components, then
        // the four phantom points) at the coordinates, in dx and dy: false if
        // the glyph has none
        internal bool Deltas(int gid, double[] coords, Shape shape, Glyph glyph, Points p, int n) {
            long from;
            long to;
            if (longOffsets) {
                from = t.U32(20 + 4 * (long) gid);
                to = t.U32(24 + 4 * (long) gid);
            } else {
                from = 2 * t.U16(20 + 2 * (long) gid);
                to = 2 * t.U16(22 + 2 * (long) gid);
            }
            if (from >= to) {
                return false;
            }
            Sfnt data = t.Slice(dataStart + from, dataStart + to);
            long count = data.U16(0);
            bool sharedPointNumbers = (count & 0x8000) != 0;
            count &= 0x0FFF;
            long at = data.U16(2);  // The serialized data
            bool sharedAll = false;
            shared.Clear();
            if (sharedPointNumbers) {
                at = ReadPackedPoints(data, at, shared, out sharedAll);
            }
            dx = Reset(dx, n);
            dy = Reset(dy, n);
            long header = 4;
            for (long i = 0; i < count; i++) {
                long size = data.U16(header);
                long index = data.U16(header + 2);
                header += 4;
                if ((index & 0x8000) != 0) {
                    for (int a = 0; a < axisCount; a++) {
                        peak[a] = data.F2Dot14(header + 2 * a);
                    }
                    header += 2 * axisCount;
                } else {
                    long sharedIndex = index & 0x0FFF;
                    if (sharedIndex >= sharedCount) {
                        throw Bad("a tuple that is not one of the shared tuples");
                    }
                    for (int a = 0; a < axisCount; a++) {
                        peak[a] = t.F2Dot14(sharedTuples + 2 * (sharedIndex * axisCount + a));
                    }
                }
                bool intermediate = (index & 0x4000) != 0;
                if (intermediate) {
                    for (int a = 0; a < axisCount; a++) {
                        start[a] = data.F2Dot14(header + 2 * a);
                        end[a] = data.F2Dot14(header + 2 * (axisCount + a));
                    }
                    header += 4 * axisCount;
                }
                Sfnt tuple = data.Slice(at, at + size);
                at += size;
                double scalar = TupleScalar(coords, peak, start, end, intermediate);
                if (scalar == 0) {
                    continue;
                }
                work -= n;
                if (work < 0) {
                    throw Bad("a gvar table of more deltas than its size can hold");
                }
                List<long> pointNumbers = shared;
                bool all = sharedAll;
                long q = 0;
                if ((index & 0x2000) != 0) {
                    points.Clear();
                    q = ReadPackedPoints(tuple, q, points, out all);
                    pointNumbers = points;
                }
                int deltaCount = all ? n : pointNumbers.Count;
                q = ReadPackedDeltas(tuple, q, deltaCount, xs);
                ReadPackedDeltas(tuple, q, deltaCount, ys);
                if (all) {
                    for (int j = 0; j < n; j++) {
                        dx[j] += scalar * xs[j];
                        dy[j] += scalar * ys[j];
                    }
                    continue;
                }
                tx = Reset(tx, n);
                ty = Reset(ty, n);
                if (touched.Length < n) {
                    touched = new bool[n];
                } else {
                    Array.Clear(touched, 0, n);
                }
                for (int j = 0; j < pointNumbers.Count; j++) {
                    long point = pointNumbers[j];
                    if (point < n) {
                        tx[point] = xs[j];
                        ty[point] = ys[j];
                        touched[point] = true;
                    }
                }
                if (glyph.contours > 0) {
                    InferDeltas(shape, glyph, p);
                }
                for (int j = 0; j < n; j++) {
                    dx[j] += scalar * tx[j];
                    dy[j] += scalar * ty[j];
                }
            }
            return true;
        }

        // The deltas of the points a tuple leaves out, inferred from those of
        // the points before and after them on their contour (IUP)
        private void InferDeltas(Shape shape, Glyph glyph, Points p) {
            int first = 0;
            for (int c = 0; c < glyph.endsCount; c++) {
                int last = shape.endPts[glyph.endsStart + c];
                refs.Clear();
                for (int i = first; i <= last; i++) {
                    if (touched[i]) {
                        refs.Add(i);
                    }
                }
                if (refs.Count > 0 && refs.Count <= last - first) {
                    for (int r = 0; r < refs.Count; r++) {
                        int reference = refs[r];
                        int next = refs[(r + 1) % refs.Count];
                        for (int i = reference + 1; ; i++) {
                            if (i > last) {
                                i = first;
                            }
                            if (i == next) {
                                break;
                            }
                            int s = glyph.pointsStart;
                            tx[i] = InferDelta(p.x[s + i], p.x[s + reference], p.x[s + next], tx[reference], tx[next]);
                            ty[i] = InferDelta(p.y[s + i], p.y[s + reference], p.y[s + next], ty[reference], ty[next]);
                        }
                    }
                }
                first = last + 1;
            }
        }
    }

    private static double InferDelta(long v, long v1, long v2, double d1, double d2) {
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
        return d1 + (double) (v - v1) * (d2 - d1) / (double) (v2 - v1);
    }

    // The scalar of a tuple's deltas at the coordinates: 1 at its peak, 0
    // outside its region
    private static double TupleScalar(
            double[] coords, double[] peak, double[] start, double[] end, bool intermediate) {
        double scalar = 1.0;
        for (int a = 0; a < coords.Length; a++) {
            double v = coords[a];
            double p = peak[a];
            if (p == 0 || v == p) {
                continue;
            }
            double lower = Math.Min(0, p);
            double upper = Math.Max(0, p);
            if (intermediate) {
                lower = start[a];
                upper = end[a];
                if (lower > p || p > upper || (lower < 0 && upper > 0)) {
                    continue;   // An invalid region: the axis does not limit it
                }
            }
            if (v <= lower || v >= upper) {
                return 0;
            }
            if (v < p) {
                scalar = scalar * (v - lower) / (p - lower);
            } else {
                scalar = scalar * (upper - v) / (upper - p);
            }
        }
        return scalar;
    }

    // The packed point numbers at the offset, added to points, and whether
    // they are all the points (and none added): the offset after them
    private static long ReadPackedPoints(Sfnt b, long at, List<long> points, out bool all) {
        long count = b.U8(at);
        at++;
        if (count == 0) {
            all = true;
            return at;
        }
        all = false;
        if ((count & 0x80) != 0) {
            count = (count & 0x7F) << 8 | b.U8(at);
            at++;
        }
        long point = 0;
        int first = points.Count;
        while (points.Count - first < count) {
            long control = b.U8(at);
            at++;
            long run = (control & 0x7F) + 1;
            for (long j = 0; j < run && points.Count - first < count; j++) {
                if ((control & 0x80) != 0) {
                    point += b.U16(at);
                    at += 2;
                } else {
                    point += b.U8(at);
                    at++;
                }
                points.Add(point);
            }
        }
        return at;
    }

    // The count packed deltas at the offset, in deltas: the offset after them
    private static long ReadPackedDeltas(Sfnt b, long at, int count, List<long> deltas) {
        deltas.Clear();
        while (deltas.Count < count) {
            long control = b.U8(at);
            at++;
            long run = (control & 0x3F) + 1;
            for (long j = 0; j < run && deltas.Count < count; j++) {
                switch (control & 0xC0) {
                case 0x80:
                    deltas.Add(0);
                    break;
                case 0x40:
                    deltas.Add(b.I16(at));
                    at += 2;
                    break;
                case 0xC0:
                    deltas.Add(b.I32(at));
                    at += 4;
                    break;
                default:
                    deltas.Add(b.I8(at));
                    at++;
                    break;
                }
            }
        }
        return at;
    }

    private byte[] WriteGlyphs(out byte[] locaTable) {
        ByteBuilder loca = new ByteBuilder(4 * (glyphs.Length + 1));
        ByteBuilder glyf = new ByteBuilder((int) shape.Needed("glyf").length);
        ByteBuilder flags = new ByteBuilder(256);
        ByteBuilder xs = new ByteBuilder(256);
        ByteBuilder ys = new ByteBuilder(256);
        for (int gid = 0; gid < glyphs.Length; gid++) {
            loca.U32(glyf.Count);
            Glyph glyph = glyphs[gid];
            if (glyph.contours == 0) {
                continue;
            }
            glyf.U16(glyph.contours);
            foreach (long v in bounds[gid]) {
                glyf.U16(ClampInt16(v));
            }
            if (glyph.contours < 0) {
                for (int i = 0; i < glyph.componentsCount; i++) {
                    Component c = p.components[glyph.componentsStart + i];
                    int f = c.flags & ~WE_HAVE_INSTRUCTIONS;
                    if (i == 0) {
                        f |= OVERLAP_COMPOUND;
                    }
                    if ((c.flags & ARGS_ARE_XY_VALUES) != 0) {
                        f |= ARGS_ARE_WORDS;
                    }
                    glyf.U16(f);
                    glyf.U16(c.gid);
                    if ((c.flags & ARGS_ARE_XY_VALUES) != 0) {
                        glyf.U16(ClampInt16(c.arg1));
                        glyf.U16(ClampInt16(c.arg2));
                    } else if ((c.flags & ARGS_ARE_WORDS) != 0) {
                        glyf.U16(c.arg1);
                        glyf.U16(c.arg2);
                    } else {
                        glyf.Add((byte) c.arg1);
                        glyf.Add((byte) c.arg2);
                    }
                    glyf.Add(c.transform, 0, c.transform.Length);
                }
            } else {
                AppendSimpleGlyph(glyf, glyph, flags, xs, ys);
            }
            while (glyf.Count % 4 != 0) {
                glyf.Add(0);
            }
        }
        loca.U32(glyf.Count);
        locaTable = loca.ToArray();
        return glyf.ToArray();
    }

    // The simple glyph's contours, flags and coordinates, packed
    private void AppendSimpleGlyph(ByteBuilder glyf, Glyph glyph, ByteBuilder flags, ByteBuilder xs, ByteBuilder ys) {
        for (int i = 0; i < glyph.endsCount; i++) {
            glyf.U16(shape.endPts[glyph.endsStart + i]);
        }
        glyf.U16(0);    // No instructions
        int n = glyph.pointsCount;
        flags.Clear();
        xs.Clear();
        ys.Clear();
        long lastX = 0;
        long lastY = 0;
        for (int i = 0; i < n; i++) {
            int k = glyph.pointsStart + i;
            int f = shape.onCurve[k] ? 0x01 : 0;
            if (i == 0) {
                f |= 0x40;  // OVERLAP_SIMPLE
            }
            long dx = p.x[k] - lastX;
            long dy = p.y[k] - lastY;
            lastX = p.x[k];
            lastY = p.y[k];
            f |= PackCoordinate(dx, 0x02, 0x10, xs);
            f |= PackCoordinate(dy, 0x04, 0x20, ys);
            flags.Add((byte) f);
        }
        byte[] fl = flags.Buffer;
        for (int i = 0; i < n; ) {
            int repeat = 0;
            while (i + repeat + 1 < n && fl[i + repeat + 1] == fl[i] && repeat < 255) {
                repeat++;
            }
            if (repeat > 0) {
                glyf.Add((byte) (fl[i] | 0x08));
                glyf.Add((byte) repeat);
            } else {
                glyf.Add(fl[i]);
            }
            i += repeat + 1;
        }
        glyf.Add(xs.Buffer, 0, xs.Count);
        glyf.Add(ys.Buffer, 0, ys.Count);
    }

    // The coordinate's delta packed, a byte or two, and its flags
    private static int PackCoordinate(long d, int shortFlag, int sameOrPositive, ByteBuilder output) {
        if (d == 0) {
            return sameOrPositive;
        }
        if (d > -256 && d < 256) {
            output.Add((byte) Math.Abs(d));
            return d > 0 ? shortFlag | sameOrPositive : shortFlag;
        }
        output.U16(ClampInt16(d));
        return 0;
    }

    internal static long ClampInt16(long v) {
        return Math.Min(Math.Max(v, short.MinValue), short.MaxValue) & 0xFFFF;
    }

    private static void SetU16(byte[] b, long at, long v) {
        b[at] = (byte) (v >> 8);
        b[at + 1] = (byte) v;
    }

    private byte[] WriteHmtx() {
        ByteBuilder hmtx = new ByteBuilder(4 * glyphs.Length);
        for (int gid = 0; gid < glyphs.Length; gid++) {
            hmtx.U16(Math.Min(p.advance[gid], 0xFFFF));
            hmtx.U16(ClampInt16(p.lsb[gid]));
        }
        return hmtx.ToArray();
    }

    private byte[] WriteHead() {
        byte[] head = shape.Needed("head").ToArray();
        if (head.Length < 54) {
            throw Bad("a head table too short");
        }
        bool first = true;
        long[] b = new long[4];
        for (int gid = 0; gid < glyphs.Length; gid++) {
            if (glyphs[gid].contours == 0) {
                continue;
            }
            long[] g = bounds[gid];
            if (first) {
                Array.Copy(g, b, 4);
                first = false;
                continue;
            }
            b[0] = Math.Min(b[0], g[0]);
            b[1] = Math.Min(b[1], g[1]);
            b[2] = Math.Max(b[2], g[2]);
            b[3] = Math.Max(b[3], g[3]);
        }
        for (int i = 0; i < 4; i++) {
            SetU16(head, 36 + 2 * i, ClampInt16(b[i]));
        }
        SetU16(head, 50, 1);    // Long offsets in loca
        head[8] = 0;            // checkSumAdjustment, set by WriteSfnt
        head[9] = 0;
        head[10] = 0;
        head[11] = 0;
        return head;
    }

    private byte[] WriteHhea() {
        byte[] hhea = shape.Needed("hhea").ToArray();
        if (hhea.Length < 36) {
            throw Bad("an hhea table too short");
        }
        long advanceMax = 0;
        long minLsb = long.MaxValue;
        long minRsb = long.MaxValue;
        long maxExtent = long.MinValue;
        for (int gid = 0; gid < glyphs.Length; gid++) {
            advanceMax = Math.Max(advanceMax, p.advance[gid]);
            if (glyphs[gid].contours == 0) {
                continue;
            }
            long width = bounds[gid][2] - bounds[gid][0];
            minLsb = Math.Min(minLsb, p.lsb[gid]);
            minRsb = Math.Min(minRsb, p.advance[gid] - p.lsb[gid] - width);
            maxExtent = Math.Max(maxExtent, p.lsb[gid] + width);
        }
        if (minLsb == long.MaxValue) {
            minLsb = 0;
            minRsb = 0;
            maxExtent = 0;
        }
        SetU16(hhea, 10, Math.Min(advanceMax, 0xFFFF));
        SetU16(hhea, 12, ClampInt16(minLsb));
        SetU16(hhea, 14, ClampInt16(minRsb));
        SetU16(hhea, 16, ClampInt16(maxExtent));
        SetU16(hhea, 34, glyphs.Length);
        return hhea;
    }

    private byte[] WriteMaxp() {
        byte[] maxp = shape.Needed("maxp").ToArray();
        if (maxp.Length >= 32) {
            SetU16(maxp, 26, 0);    // maxSizeOfInstructions
        }
        return maxp;
    }

    // The fields of the MVAR tags: their table and offset
    private static readonly Dictionary<string, KeyValuePair<string, int>> MVAR_FIELDS =
            new Dictionary<string, KeyValuePair<string, int>> {
        {"hasc", new KeyValuePair<string, int>("OS/2", 68)},
        {"hdsc", new KeyValuePair<string, int>("OS/2", 70)},
        {"hlgp", new KeyValuePair<string, int>("OS/2", 72)},
        {"hcla", new KeyValuePair<string, int>("OS/2", 74)},
        {"hcld", new KeyValuePair<string, int>("OS/2", 76)},
        {"xhgt", new KeyValuePair<string, int>("OS/2", 86)},
        {"cpht", new KeyValuePair<string, int>("OS/2", 88)},
        {"sbxs", new KeyValuePair<string, int>("OS/2", 10)},
        {"sbys", new KeyValuePair<string, int>("OS/2", 12)},
        {"sbxo", new KeyValuePair<string, int>("OS/2", 14)},
        {"sbyo", new KeyValuePair<string, int>("OS/2", 16)},
        {"spxs", new KeyValuePair<string, int>("OS/2", 18)},
        {"spys", new KeyValuePair<string, int>("OS/2", 20)},
        {"spxo", new KeyValuePair<string, int>("OS/2", 22)},
        {"spyo", new KeyValuePair<string, int>("OS/2", 24)},
        {"strs", new KeyValuePair<string, int>("OS/2", 26)},
        {"stro", new KeyValuePair<string, int>("OS/2", 28)},
        {"hcrs", new KeyValuePair<string, int>("hhea", 18)},
        {"hcrn", new KeyValuePair<string, int>("hhea", 20)},
        {"hcof", new KeyValuePair<string, int>("hhea", 22)},
        {"undo", new KeyValuePair<string, int>("post", 8)},
        {"unds", new KeyValuePair<string, int>("post", 10)},
    };

    // The metrics of the MVAR table, the weight and width classes of OS/2
    // and the italic angle of post, of the instance
    private void PatchMetrics(SortedDictionary<string, byte[]> tables) {
        Sfnt mvar = shape.Table("MVAR");
        if (!mvar.IsNull() && mvar.length >= 12) {
            long recordSize = mvar.U16(6);
            long count = mvar.U16(8);
            long storeOffset = mvar.U16(10);
            if (recordSize >= 8 && storeOffset != 0) {
                ItemVarStore store = new ItemVarStore(mvar, storeOffset, coords);
                for (long i = 0; i < count; i++) {
                    long record = 12 + i * recordSize;
                    KeyValuePair<string, int> field;
                    if (!MVAR_FIELDS.TryGetValue(mvar.Tag(record), out field)) {
                        continue;
                    }
                    byte[] t;
                    if (!tables.TryGetValue(field.Key, out t) || field.Value + 2 > t.Length) {
                        continue;
                    }
                    double delta = store.Delta(mvar.U16(record + 4), mvar.U16(record + 6));
                    Sfnt s = new Sfnt(t);
                    long value = s.I16(field.Value);
                    if (field.Key == "OS/2" && (field.Value == 74 || field.Value == 76)) {
                        value = s.U16(field.Value);     // The win ascent and descent are unsigned
                    }
                    SetU16(t, field.Value, ClampInt16(OtRound(value + delta)));
                }
            }
        }
        foreach (Axis axis in axes) {
            byte[] t;
            if (axis.tag == "wght") {
                if (tables.TryGetValue("OS/2", out t) && t.Length >= 6) {
                    SetU16(t, 4, Math.Min(Math.Max(OtRound(axis.value), 1), 1000));
                }
            } else if (axis.tag == "wdth") {
                if (tables.TryGetValue("OS/2", out t) && t.Length >= 8) {
                    SetU16(t, 6, WidthClass(axis.value));
                }
            } else if (axis.tag == "slnt") {
                if (tables.TryGetValue("post", out t) && t.Length >= 8) {
                    long angle = OtRound(axis.value * 65536);
                    SetU16(t, 4, angle >> 16 & 0xFFFF);
                    SetU16(t, 6, angle & 0xFFFF);
                }
            }
        }
    }

    // The usWidthClass nearest the width, in percent of the normal one
    private static int WidthClass(double percent) {
        double[] widths = {50, 62.5, 75, 87.5, 100, 112.5, 125, 150, 200};
        int widthClass = 1;
        for (int i = 0; i < widths.Length; i++) {
            if (Math.Abs(percent - widths[i]) < Math.Abs(percent - widths[widthClass - 1])) {
                widthClass = i + 1;
            }
        }
        return widthClass;
    }

    // An item variation store, its deltas read once each
    internal sealed partial class ItemVarStore {
        private readonly Sfnt t;
        private readonly List<long> data = new List<long>();   // The offsets of the item variation data
        private readonly List<double> scalars = new List<double>();
        private double[][] deltas;

        internal ItemVarStore(Sfnt t, long at, double[] coords) {
            if (t.U16(at) != 1) {
                throw Bad("an item variation store of an unknown format");
            }
            this.t = t;
            long regions = at + t.U32(at + 2);
            long count = t.U16(at + 6);
            for (long i = 0; i < count; i++) {
                data.Add(at + t.U32(at + 8 + 4 * i));
            }
            long axisCount = t.U16(regions);
            if (axisCount != coords.Length) {
                throw Bad("a variation region list not of the axes of the fvar table");
            }
            long regionCount = t.U16(regions + 2);
            double[] start = new double[axisCount];
            double[] peak = new double[axisCount];
            double[] end = new double[axisCount];
            for (long r = 0; r < regionCount; r++) {
                for (long a = 0; a < axisCount; a++) {
                    long record = regions + 4 + 6 * (r * axisCount + a);
                    start[a] = t.F2Dot14(record);
                    peak[a] = t.F2Dot14(record + 2);
                    end[a] = t.F2Dot14(record + 4);
                }
                scalars.Add(TupleScalar(coords, peak, start, end, true));
            }
            deltas = new double[data.Count][];
        }

        internal double Delta(long outer, long inner) {
            if (outer >= data.Count) {
                return 0;
            }
            if (deltas[outer] == null) {
                double[] row = new double[t.U16(data[(int) outer])];
                for (int i = 0; i < row.Length; i++) {
                    row[i] = double.NaN;
                }
                deltas[outer] = row;
            }
            if (inner >= deltas[outer].Length) {
                return 0;
            }
            double d = deltas[outer][inner];
            if (!double.IsNaN(d)) {
                return d;
            }
            d = ReadDelta((int) outer, inner);
            deltas[outer][inner] = d;
            return d;
        }

        private double ReadDelta(int outer, long inner) {
            long d = data[outer];
            long itemCount = t.U16(d);
            long wordCount = t.U16(d + 2);
            bool longWords = (wordCount & 0x8000) != 0;
            wordCount &= 0x7FFF;
            long regionCount = t.U16(d + 4);
            if (inner >= itemCount || wordCount > regionCount) {
                return 0;
            }
            long wordSize = longWords ? 4 : 2;
            long smallSize = longWords ? 2 : 1;
            long rowSize = wordCount * wordSize + (regionCount - wordCount) * smallSize;
            long at = d + 6 + 2 * regionCount + inner * rowSize;
            double sum = 0.0;
            for (long k = 0; k < regionCount; k++) {
                long v;
                if (k < wordCount && longWords) {
                    v = t.I32(at);
                } else if (k < wordCount || longWords) {
                    v = t.I16(at);
                } else {
                    v = t.I8(at);
                }
                at += k < wordCount ? wordSize : smallSize;
                long region = t.U16(d + 6 + 2 * k);
                if (region >= scalars.Count) {
                    throw Bad("an item variation of a region that is not in the list");
                }
                sum += scalars[(int) region] * v;
            }
            return sum;
        }
    }

    // The GPOS table with each value and anchor of a VariationIndex device
    // table moved by its delta, and the device let go
    private byte[] PatchGpos(Sfnt gpos) {
        Sfnt gdef = shape.Table("GDEF");
        if (gdef.IsNull() || gdef.length < 18 || gdef.U16(0) != 1 || gdef.U16(2) < 3 || gdef.U32(14) == 0) {
            return gpos.ToArray();
        }
        GposPatcher p = new GposPatcher(gpos.ToArray(), new ItemVarStore(gdef, gdef.U32(14), coords));
        long lookups = p.U16(8);
        long count = p.U16(lookups);
        for (long i = 0; i < count; i++) {
            long lookup = lookups + p.U16(lookups + 2 + 2 * i);
            long lookupType = p.U16(lookup);
            long subtables = p.U16(lookup + 4);
            for (long j = 0; j < subtables; j++) {
                p.Subtable(lookupType, lookup + p.U16(lookup + 6 + 2 * j));
            }
        }
        return p.t;
    }

    // The offsets in a value record of the values that have a device table,
    // and of their devices
    private sealed class ValueLayout {
        internal int count;
        internal readonly long[] value = new long[4];
        internal readonly long[] devices = new long[4];

        internal ValueLayout(long format) {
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

    private static long ValueRecordSize(long format) {
        long size = 0;
        for (int bit = 0; bit < 8; bit++) {
            if ((format & (1 << bit)) != 0) {
                size += 2;
            }
        }
        return size;
    }

    // The GPOS table copied and its device tables applied, each subtable,
    // pair set and anchor once
    private sealed class GposPatcher {
        internal readonly byte[] t;
        private readonly ItemVarStore store;
        private readonly HashSet<long> done = new HashSet<long>();

        internal GposPatcher(byte[] t, ItemVarStore store) {
            this.t = t;
            this.store = store;
        }

        internal long U16(long at) {
            return new Sfnt(t).U16(at);
        }

        private bool Once(long at) {
            return done.Add(at);
        }

        internal void Subtable(long lookupType, long at) {
            if (!Once(at)) {
                return;
            }
            switch (lookupType) {
            case 9: {
                long extType = U16(at + 2);
                if (extType != 9) {
                    Subtable(extType, at + new Sfnt(t).U32(at + 4));
                }
                break;
            }
            case 1: {
                long format = U16(at);
                long valueFormat = U16(at + 4);
                ValueLayout layout = new ValueLayout(valueFormat);
                if (layout.count == 0) {
                    return;
                }
                if (format == 1) {
                    Value(at + 6, layout, at);
                } else if (format == 2) {
                    long size = ValueRecordSize(valueFormat);
                    long count = U16(at + 6);
                    for (long i = 0; i < count; i++) {
                        Value(at + 8 + i * size, layout, at);
                    }
                }
                break;
            }
            case 2:
                Pairs(at);
                break;
            case 3: {
                long count = U16(at + 4);
                for (long i = 0; i < count; i++) {
                    long entry = U16(at + 6 + 4 * i);
                    long exit = U16(at + 8 + 4 * i);
                    if (entry != 0) {
                        Anchor(at + entry);
                    }
                    if (exit != 0) {
                        Anchor(at + exit);
                    }
                }
                break;
            }
            case 4:
            case 6: {
                long classCount = U16(at + 6);
                MarkArray(at + U16(at + 8));
                long bases = at + U16(at + 10);
                long count = U16(bases) * classCount;
                for (long i = 0; i < count; i++) {
                    long anchor = U16(bases + 2 + 2 * i);
                    if (anchor != 0) {
                        Anchor(bases + anchor);
                    }
                }
                break;
            }
            case 5: {
                long classCount = U16(at + 6);
                MarkArray(at + U16(at + 8));
                long ligatures = at + U16(at + 10);
                long count = U16(ligatures);
                for (long i = 0; i < count; i++) {
                    long attach = ligatures + U16(ligatures + 2 + 2 * i);
                    if (!Once(attach)) {
                        continue;
                    }
                    long anchors = U16(attach) * classCount;
                    for (long k = 0; k < anchors; k++) {
                        long anchor = U16(attach + 2 + 2 * k);
                        if (anchor != 0) {
                            Anchor(attach + anchor);
                        }
                    }
                }
                break;
            }
            }
        }

        private void Pairs(long at) {
            long format = U16(at);
            long format1 = U16(at + 4);
            long format2 = U16(at + 6);
            long size1 = ValueRecordSize(format1);
            long size2 = ValueRecordSize(format2);
            ValueLayout layout1 = new ValueLayout(format1);
            ValueLayout layout2 = new ValueLayout(format2);
            if (layout1.count == 0 && layout2.count == 0) {
                return;
            }
            if (format == 1) {
                long sets = U16(at + 8);
                for (long i = 0; i < sets; i++) {
                    // The device offsets of a pair set's records are from the set
                    long set = at + U16(at + 10 + 2 * i);
                    if (!Once(set)) {
                        continue;
                    }
                    long count = U16(set);
                    for (long j = 0; j < count; j++) {
                        long record = set + 2 + j * (2 + size1 + size2);
                        Value(record + 2, layout1, set);
                        Value(record + 2 + size1, layout2, set);
                    }
                }
            } else if (format == 2) {
                long records = U16(at + 12) * U16(at + 14);
                for (long i = 0; i < records; i++) {
                    long record = at + 16 + i * (size1 + size2);
                    Value(record, layout1, at);
                    Value(record + size1, layout2, at);
                }
            }
        }

        private void MarkArray(long at) {
            if (!Once(at)) {
                return;
            }
            long count = U16(at);
            for (long i = 0; i < count; i++) {
                long anchor = U16(at + 4 + 4 * i);
                if (anchor != 0) {
                    Anchor(at + anchor);
                }
            }
        }

        private void Anchor(long at) {
            if (!Once(at) || U16(at) != 3) {
                return;
            }
            for (long i = 0; i < 2; i++) {
                long device = U16(at + 6 + 2 * i);
                if (device != 0) {
                    Patch(at + 2 + 2 * i, at + 6 + 2 * i, at + device);
                }
            }
        }

        private void Value(long at, ValueLayout layout, long b) {
            for (int i = 0; i < layout.count; i++) {
                long device = U16(at + layout.devices[i]);
                if (device != 0) {
                    Patch(at + layout.value[i], at + layout.devices[i], b + device);
                }
            }
        }

        // The value moved by the delta of its VariationIndex table, and the
        // device offset made null; a device table of hinting is left as it is
        private void Patch(long value, long deviceOffset, long device) {
            long len = t.Length;
            if (device < 0 || device > len - 6 || value > len - 2 || deviceOffset > len - 2) {
                throw Bad("a device table outside the GPOS table");
            }
            if (t[device + 4] != 0x80 || t[device + 5] != 0) {
                return;     // A device table of the hinting
            }
            long outer = t[device] << 8 | t[device + 1];
            long inner = t[device + 2] << 8 | t[device + 3];
            long v = (short) (t[value] << 8 | t[value + 1]);
            SetU16(t, value, ClampInt16(OtRound(v + store.Delta(outer, inner))));
            SetU16(t, deviceOffset, 0);
        }
    }

    // The name table with the PostScript name of the instance, and without
    // the names of languages given by a language tag
    private byte[] WriteName(Sfnt name) {
        string psName = PostScriptName(name);
        List<KeyValuePair<long[], byte[]>> records = new List<KeyValuePair<long[], byte[]>>();
        long count = name.U16(2);
        long storage = name.U16(4);
        for (long i = 0; i < count; i++) {
            long r = 6 + 12 * i;
            long[] key = {name.U16(r), name.U16(r + 2), name.U16(r + 4), name.U16(r + 6)};
            if (key[3] == 6 || key[2] >= 0x8000) {
                continue;
            }
            long length = name.U16(r + 8);
            long offset = name.U16(r + 10);
            if (storage + offset + length > name.length) {
                continue;   // A name outside the table is left out
            }
            records.Add(new KeyValuePair<long[], byte[]>(
                    key, name.Slice(storage + offset, storage + offset + length).ToArray()));
        }
        records.Add(new KeyValuePair<long[], byte[]>(
                new long[] {1, 0, 0, 6}, Encoding.ASCII.GetBytes(psName)));
        records.Add(new KeyValuePair<long[], byte[]>(
                new long[] {3, 1, 0x409, 6}, Encoding.BigEndianUnicode.GetBytes(psName)));
        // A stable sort: List.Sort is not
        List<KeyValuePair<long[], byte[]>> sorted = new List<KeyValuePair<long[], byte[]>>();
        foreach (KeyValuePair<long[], byte[]> record in records) {
            int at = sorted.Count;
            while (at > 0 && CompareKeys(sorted[at - 1].Key, record.Key) > 0) {
                at--;
            }
            sorted.Insert(at, record);
        }
        ByteBuilder output = new ByteBuilder(1024);
        output.U16(0);
        output.U16(sorted.Count);
        output.U16(6 + 12 * sorted.Count);
        ByteBuilder texts = new ByteBuilder(1024);
        foreach (KeyValuePair<long[], byte[]> record in sorted) {
            foreach (long v in record.Key) {
                output.U16(v);
            }
            output.U16(record.Value.Length);
            output.U16(texts.Count);
            texts.Add(record.Value, 0, record.Value.Length);
        }
        output.Add(texts.Buffer, 0, texts.Count);
        return output.ToArray();
    }

    private static int CompareKeys(long[] a, long[] b) {
        for (int i = 0; i < 4; i++) {
            if (a[i] != b[i]) {
                return a[i] < b[i] ? -1 : 1;
            }
        }
        return 0;
    }

    // The name of the ID in the name table: of Windows in English, else of
    // the Mac
    private static string NameString(Sfnt name, long nameID) {
        long count = name.U16(2);
        long storage = name.U16(4);
        string mac = "";
        for (long i = 0; i < count; i++) {
            long r = 6 + 12 * i;
            if (name.U16(r + 6) != nameID) {
                continue;
            }
            long platform = name.U16(r);
            long encoding = name.U16(r + 2);
            long language = name.U16(r + 4);
            long length = name.U16(r + 8);
            long offset = name.U16(r + 10);
            if (storage + offset + length > name.length) {
                continue;
            }
            Sfnt text = name.Slice(storage + offset, storage + offset + length);
            if (platform == 3 && (encoding == 1 || encoding == 10) && language == 0x409) {
                return Encoding.BigEndianUnicode.GetString(text.b, (int) text.start, (int) (text.length & ~1L));
            }
            if (platform == 1 && encoding == 0 && language == 0 && mac.Length == 0) {
                mac = Encoding.UTF8.GetString(text.b, (int) text.start, (int) text.length);
            }
        }
        return mac;
    }

    // The PostScript name of the instance, as Adobe's Technical Note #5902
    // makes it: a named instance's own, else the font's prefix (name 25) and
    // the value and tag of each axis not at its default
    private string PostScriptName(Sfnt name) {
        Sfnt fvar = shape.Needed("fvar");
        long axisCount = axes.Count;
        long instances = fvar.U16(12);
        long size = fvar.U16(14);
        long at = fvar.U16(4) + fvar.U16(8) * fvar.U16(10);
        if (size >= 6 + 4 * axisCount) {
            for (long i = 0; i < instances; i++) {
                long record = at + i * size;
                bool match = true;
                for (int a = 0; a < axes.Count; a++) {
                    if (fvar.Fixed(record + 4 + 4 * a) != axes[a].value) {
                        match = false;
                        break;
                    }
                }
                if (match) {
                    string ps = NameString(name, fvar.U16(record + 4 + 4 * axisCount));
                    if (ps.Length > 0) {
                        return ps;
                    }
                }
            }
        }
        StringBuilder suffix = new StringBuilder();
        foreach (Axis axis in axes) {
            if (axis.value == axis.defValue) {
                continue;
            }
            double value = Math.Round(axis.value * 100000, MidpointRounding.AwayFromZero) / 100000;
            suffix.Append('_');
            suffix.Append(value.ToString("0.#####", CultureInfo.InvariantCulture));
            suffix.Append(axis.Name());
        }
        if (suffix.Length == 0) {
            string ps = NameString(name, 6);
            if (ps.Length > 0) {
                return ps;
            }
        }
        string prefix = NameString(name, 25);
        if (prefix.Length == 0) {
            prefix = NameString(name, 6);
            if (prefix.EndsWith("-Regular", StringComparison.Ordinal)) {
                prefix = prefix.Substring(0, prefix.Length - "-Regular".Length);
            }
        }
        if (prefix.Length == 0) {
            prefix = NameString(name, 1);
        }
        StringBuilder result = new StringBuilder();
        foreach (char c in prefix + suffix) {
            if (c > ' ' && c < 0x7F && "[](){}<>/%".IndexOf(c) < 0) {
                result.Append(c);
            }
        }
        return result.ToString();
    }

    // The font file of the tables, in the order of their tags, with their
    // checksums and head's checkSumAdjustment
    private static byte[] WriteSfnt(SortedDictionary<string, byte[]> tables) {
        int n = tables.Count;
        int entrySelector = 0;
        while (1 << (entrySelector + 1) <= n) {
            entrySelector++;
        }
        int searchRange = 16 << entrySelector;
        int size = 12 + 16 * n;
        foreach (byte[] table in tables.Values) {
            size += (table.Length + 3) & ~3;
        }
        ByteBuilder font = new ByteBuilder(size);
        font.U32(tables.ContainsKey("CFF ") ? 0x4F54544F : 0x00010000);  // 'OTTO', of CFF outlines
        font.U16(n);
        font.U16(searchRange);
        font.U16(entrySelector);
        font.U16(16 * n - searchRange);
        long offset = 12 + 16 * n;
        uint fontSum = 0;
        foreach (KeyValuePair<string, byte[]> e in tables) {
            uint sum = Checksum(e.Value, e.Value.Length);
            fontSum += sum;
            foreach (char c in e.Key) {
                font.Add((byte) c);
            }
            font.U32(sum);
            font.U32(offset);
            font.U32(e.Value.Length);
            offset += (e.Value.Length + 3) & ~3;
        }
        fontSum += Checksum(font.Buffer, font.Count);
        int headAt = -1;
        foreach (KeyValuePair<string, byte[]> e in tables) {
            if (e.Key == "head") {
                headAt = font.Count;
            }
            font.Add(e.Value, 0, e.Value.Length);
            while (font.Count % 4 != 0) {
                font.Add(0);
            }
        }
        byte[] result = font.ToArray();
        if (headAt >= 0) {
            uint adjustment = unchecked(0xB1B0AFBA - fontSum);
            result[headAt + 8] = (byte) (adjustment >> 24);
            result[headAt + 9] = (byte) (adjustment >> 16);
            result[headAt + 10] = (byte) (adjustment >> 8);
            result[headAt + 11] = (byte) adjustment;
        }
        return result;
    }

    private static uint Checksum(byte[] b, int length) {
        uint sum = 0;
        int words = length & ~3;
        for (int i = 0; i < words; i += 4) {
            sum += (uint) (b[i] << 24 | b[i + 1] << 16 | b[i + 2] << 8 | b[i + 3]);
        }
        uint last = 0;
        for (int i = words; i < words + 4; i++) {
            last = last << 8 | (i < length ? b[i] : 0u);
        }
        return sum + last;
    }

    // Bytes written in order, as a font's tables are
    private sealed class ByteBuilder {
        internal byte[] Buffer;
        internal int Count;

        internal ByteBuilder(int capacity) {
            Buffer = new byte[Math.Max(capacity, 16)];
        }

        private void Room(int n) {
            if (Count + n > Buffer.Length) {
                Array.Resize(ref Buffer, Math.Max(Buffer.Length * 2, Count + n));
            }
        }

        internal void Clear() {
            Count = 0;
        }

        internal void Add(byte v) {
            Room(1);
            Buffer[Count++] = v;
        }

        internal void Add(byte[] b, int start, int length) {
            Room(length);
            Array.Copy(b, start, Buffer, Count, length);
            Count += length;
        }

        internal void U16(long v) {
            Room(2);
            Buffer[Count++] = (byte) (v >> 8);
            Buffer[Count++] = (byte) v;
        }

        internal void U32(long v) {
            Room(4);
            Buffer[Count++] = (byte) (v >> 24);
            Buffer[Count++] = (byte) (v >> 16);
            Buffer[Count++] = (byte) (v >> 8);
            Buffer[Count++] = (byte) v;
        }

        internal byte[] ToArray() {
            byte[] result = new byte[Count];
            Array.Copy(Buffer, result, Count);
            return result;
        }
    }
}
}   // End of namespace PDFjet.NET

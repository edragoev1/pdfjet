/*
 * VariableFontCFF2Test.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The instances of variable fonts of CFF2 outlines, as Go's varcff2_test.go
/// tests them: the same bytes as Go's; the operators of the charstrings, as
/// read and as written; blend, subroutines, bounds and real numbers; the
/// tables and the name of an instance; a PDF drawn with two; and what is
/// refused.
/// </summary>
public class VariableFontCFF2Test {
    // Source Sans 3 Italic, Adobe's variable .otf, of the axis wght 200..900,
    // with avar, HVAR, MVAR and GPOS variations
    private const string CFF2_FONT = "tests/fonts/SourceSans3VF-Italic.otf";

    private static byte[] Font() {
        return File.ReadAllBytes(TestSupport.RepoPath(CFF2_FONT));
    }

    private static Dictionary<string, float> Axes(string tag, float value) {
        return new Dictionary<string, float> {{tag, value}};
    }

    // The table of the tag of the font, or null
    private static byte[] Table(byte[] font, string tag) {
        int count = font[4] << 8 | font[5];
        for (int i = 0; i < count; i++) {
            int record = 12 + 16 * i;
            if (Encoding.ASCII.GetString(font, record, 4) != tag) {
                continue;
            }
            int offset = font[record + 8] << 24 | font[record + 9] << 16 | font[record + 10] << 8 | font[record + 11];
            int length = font[record + 12] << 24 | font[record + 13] << 16 | font[record + 14] << 8
                    | font[record + 15];
            byte[] table = new byte[length];
            Array.Copy(font, offset, table, 0, length);
            return table;
        }
        return null;
    }

    private static bool Contains(byte[] b, string text) {
        return TestSupport.Latin1(b).Contains(text);
    }

    // The SHA-256 of the instances, those of Go's, whose every outline has
    // the operators of fontTools 4.69's at the same coordinates and points no
    // more than 0.5 from its, and whose every advance width is its
    [Theory]
    [InlineData(200f, "2edbf06af5aeb46ae2ff465b8955be4d4c69175e4e0bea46599b1a16d7f29b40")]
    [InlineData(250f, "9624e0a2c1fd90a300292ed89cddce1a4b6f5ee5dd0838e8307f68c3440bfdbb")]
    [InlineData(650f, "a18aaef67f4fb45aaaebf136aaa9f06f1c38dcc7da46f1dacb0f53fcf1e185e7")]
    [InlineData(900f, "82662e09073b6ebb337eb48d6777cf04bfc2f8af85a1f2501a7f6d6316491d27")]
    public void TheBytesOfGo(float weight, string sha256) {
        byte[] instance = VariableFont.InstanceFont(Font(), Axes("wght", weight));
        using (SHA256 sha = SHA256.Create()) {
            string got = BitConverter.ToString(sha.ComputeHash(instance)).Replace("-", "").ToLowerInvariant();
            Assert.Equal(sha256, got);
        }
    }

    [Fact]
    public void TheTables() {
        byte[] instance = VariableFont.InstanceFont(Font(), Axes("wght", 650));
        Assert.Equal("OTTO", Encoding.ASCII.GetString(instance, 0, 4));
        foreach (string tag in new string[] {"CFF ", "head", "hhea", "hmtx", "maxp", "cmap", "name", "OS/2", "post",
                "GPOS"}) {
            Assert.True(Table(instance, tag) != null, "no " + tag + " table");
        }
        foreach (string tag in new string[] {"CFF2", "fvar", "avar", "HVAR", "MVAR", "STAT", "BASE"}) {
            Assert.True(Table(instance, tag) == null, "a " + tag + " table");
        }
        Assert.True(Contains(instance, "SourceSans3Italic_650wght"), "no PostScript name of the instance");
        // A CID-keyed CFF, the PostScript name in its Name INDEX
        byte[] cff = Table(instance, "CFF ");
        Assert.Equal(new byte[] {1, 0, 4, 4}, cff.Take(4).ToArray());
        Assert.True(Contains(cff.Take(64).ToArray(), "SourceSans3Italic_650wght"));
        byte[] head = Table(instance, "head");
        Assert.Equal(0, head[50] << 8 | head[51]);   // indexToLocFormat
    }

    [Fact]
    public void TwoInstancesDrawTextInAPDF() {
        VariableFont vf = new VariableFont(Font());
        List<FontAxis> axes = vf.GetAxes();
        Assert.Single(axes);
        Assert.Equal(("wght", 200f, 200f, 900f), (axes[0].Tag, axes[0].Min, axes[0].Default, axes[0].Max));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font light = vf.NewFont(pdf, Axes("wght", 300));
        Font bold = vf.NewFont(pdf, Axes("wght", 650));
        Font[] fonts = {light, bold};
        for (int i = 0; i < fonts.Length; i++) {
            fonts[i].SetSize(12f);
            new TextLine(fonts[i], "Hamburgefonstiv").SetLocation(50f, 50f + 20f * i).DrawOn(page);
        }
        pdf.Complete();
        string text = TestSupport.Latin1(stream.ToArray());
        // 300 is the named instance Light, of the name the font gives it
        Assert.Contains("+SourceSans3VF-LightItalic", text);
        Assert.Contains("+SourceSans3Italic_650wght", text);
        Assert.Contains("/FontFile3", text);
        Assert.True(light.StringWidth(12f, "Hamburg") < bold.StringWidth(12f, "Hamburg"),
                "the light instance is not narrower than the bold one");
        Assert.Equal(VariableFont.InstanceFont(Font(), Axes("wght", 650)), vf.Instance(Axes("wght", 650)));
    }

    [Fact]
    public void Refusals() {
        byte[] font = Font();
        ArgumentException axis = Assert.Throws<ArgumentException>(
                () => VariableFont.InstanceFont(font, Axes("wdth", 90)));
        Assert.Contains("no axis wdth: its axes are wght", axis.Message);
        // The table cut short: its tables are where they were, the CFF2
        // table's length in the directory is the bytes it still has
        byte[] cff2 = Table(font, "CFF2");
        byte[] cut = new byte[font.Length - cff2.Length / 2];
        Array.Copy(font, cut, cut.Length);
        InvalidDataException cutShort = Assert.Throws<InvalidDataException>(
                () => VariableFont.InstanceFont(cut, null));
        Assert.Contains("Invalid variable font", cutShort.Message);
    }

    [Fact]
    public void AnyBytesRefusedOrMadeNeverAnotherException() {
        // Bytes of the font changed here and there, as a fuzzer would: each
        // an instance, or the exception of a font that is not valid
        byte[] font = Font();
        Random random = new Random(20261210);
        for (int run = 0; run < 100; run++) {
            byte[] bad = (byte[]) font.Clone();
            for (int k = 0; k < 8; k++) {
                bad[random.Next(bad.Length)] = (byte) random.Next(256);
            }
            try {
                VariableFont.InstanceFont(bad, Axes("wght", 450));
            } catch (InvalidDataException) {
            } catch (NotSupportedException) {
            }
        }
    }

    // Runs a charstring as the glyph of a CFF2 table of no subroutines, with
    // no blends, and returns its outline
    private static FontInstancer.CFF2Glyph Run(byte[] cs) {
        FontInstancer.CFF2Font font = new FontInstancer.CFF2Font();
        font.t = new FontInstancer.Sfnt(cs);
        font.charStrings = new long[][] {new long[] {0, cs.Length}};
        font.fds.Add(new FontInstancer.CFF2FD());
        font.fdOf = new int[] {0};
        return new FontInstancer.CFF2Runner(font, 1 << 20).Outline(0);
    }

    // The operands of a charstring
    private static byte[] Ints(params long[] values) {
        CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
        foreach (long v in values) {
            FontInstancer.AppendCFFInt(b, v);
        }
        return b.ToBytes();
    }

    private static byte[] Cat(params byte[][] parts) {
        return parts.SelectMany(part => part).ToArray();
    }

    private static byte[] Op(params byte[] op) {
        return op;
    }

    private static string Ops(FontInstancer.CFF2Glyph g) {
        return Encoding.ASCII.GetString(g.ops.ToArray());
    }

    // Each operator of the path, its points as the Type 2 charstring format
    // (Technical Note #5177) describes them
    [Fact]
    public void TheOperatorsOfTheCharStrings() {
        object[][] cases = {
            new object[] {"rmoveto rlineto", Cat(Ints(10, 20), Op(21), Ints(5, 0, 0, 5), Op(5)),
                "MLL", new long[] {10, 20, 15, 20, 15, 25}},
            new object[] {"hmoveto hlineto", Cat(Ints(10), Op(22), Ints(5, 6, 7), Op(6)),
                "MLLL", new long[] {10, 0, 15, 0, 15, 6, 22, 6}},
            new object[] {"vmoveto vlineto", Cat(Ints(10), Op(4), Ints(5, 6), Op(7)),
                "MLL", new long[] {0, 10, 0, 15, 6, 15}},
            new object[] {"rrcurveto", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4, 5, 6), Op(8)),
                "MC", new long[] {0, 0, 1, 2, 4, 6, 9, 12}},
            new object[] {"hhcurveto of dy1", Cat(Ints(0, 0), Op(21), Ints(7, 1, 2, 3, 4), Op(27)),
                "MC", new long[] {0, 0, 1, 7, 3, 10, 7, 10}},
            new object[] {"vvcurveto of dx1", Cat(Ints(0, 0), Op(21), Ints(7, 1, 2, 3, 4), Op(26)),
                "MC", new long[] {0, 0, 7, 1, 9, 4, 9, 8}},
            new object[] {"hvcurveto, the last of dyf", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4, 5, 6, 7, 8, 9),
                Op(31)), "MCC", new long[] {0, 0, 1, 0, 3, 3, 3, 7, 3, 12, 9, 19, 17, 28}},
            new object[] {"vhcurveto", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4), Op(30)),
                "MC", new long[] {0, 0, 0, 1, 2, 4, 6, 4}},
            new object[] {"rcurveline", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4, 5, 6, 7, 8), Op(24)),
                "MCL", new long[] {0, 0, 1, 2, 4, 6, 9, 12, 16, 20}},
            new object[] {"rlinecurve", Cat(Ints(0, 0), Op(21), Ints(7, 8, 1, 2, 3, 4, 5, 6), Op(25)),
                "MLC", new long[] {0, 0, 7, 8, 8, 10, 11, 14, 16, 20}},
            new object[] {"flex", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 50),
                Op(12, 35)), "MCC", new long[] {0, 0, 1, 2, 4, 6, 9, 12, 16, 20, 25, 30, 36, 42}},
            new object[] {"hflex", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4, 5, 6, 7), Op(12, 34)),
                "MCC", new long[] {0, 0, 1, 0, 3, 3, 7, 3, 12, 3, 18, 0, 25, 0}},
            new object[] {"hflex1", Cat(Ints(0, 0), Op(21), Ints(1, 2, 3, 4, 5, 6, 7, 8, 9), Op(12, 36)),
                "MCC", new long[] {0, 0, 1, 2, 4, 6, 9, 6, 15, 6, 22, 14, 31, 0}},
            new object[] {"flex1, dx the larger", Cat(Ints(0, 0), Op(21),
                Ints(10, 1, 10, 1, 10, 1, 10, -1, 10, -1, 10), Op(12, 37)),
                "MCC", new long[] {0, 0, 10, 1, 20, 2, 30, 3, 40, 2, 50, 1, 60, 0}},
            new object[] {"flex1, dy the larger", Cat(Ints(0, 0), Op(21),
                Ints(1, 10, 1, 10, 1, 10, -1, 10, -1, 10, 10), Op(12, 37)),
                "MCC", new long[] {0, 0, 1, 10, 2, 20, 3, 30, 2, 40, 1, 50, 0, 60}},
            new object[] {"a line with no moveto starts at 0, 0", Cat(Ints(5, 5), Op(5)),
                "ML", new long[] {0, 0, 5, 5}},
            new object[] {"stems and a hintmask of their bytes", Cat(Ints(1, 2, 3, 4), Op(1), Ints(5, 6),
                Op(19, 0xff), Ints(10, 20), Op(21)), "M", new long[] {10, 20}},
            new object[] {"a fixed number, 16.16", Cat(Op(255, 0, 2, 0x80, 0), Ints(0), Op(21)),
                "M", new long[] {3, 0}},
        };
        foreach (object[] c in cases) {
            FontInstancer.CFF2Glyph g = Run((byte[]) c[1]);
            string want = c[2] + " " + string.Join(",", (long[]) c[3]);
            Assert.True(want == Ops(g) + " " + string.Join(",", g.points), c[0] + ": " + Ops(g) + " "
                    + string.Join(",", g.points) + ", want " + want);
        }
    }

    // The charstring written again: the width, each moveto, and its lines and
    // curves under one operator, at most 48 operands to it
    [Fact]
    public void TheCharStringWritten() {
        FontInstancer.CFF2Glyph g = new FontInstancer.CFF2Glyph(
                "MLLCM", 10, 20, 15, 20, 15, 25, 16, 26, 17, 27, 18, 28, 0, 0);
        byte[] want = Cat(Ints(500, 10, 20), Op(21), Ints(5, 0, 0, 5), Op(5), Ints(1, 1, 1, 1, 1, 1), Op(8),
                Ints(-18, -28), Op(21, 14));
        Assert.Equal(want, CharString(g, 500));
        FontInstancer.CFF2Glyph line = new FontInstancer.CFF2Glyph("M", 0, 0);
        for (int i = 0; i < 30; i++) {
            line.ops.Add((byte) 'L');
            line.points.Add(i + 1);
            line.points.Add(0);
        }
        byte[] cs = CharString(line, 0);
        Assert.True(2 == cs.Count(b => b == 5), "30 lines not in 2 rlinetos (24 and 6)");
    }

    // The charstring of the outline and the advance width alone
    private static byte[] CharString(FontInstancer.CFF2Glyph g, long advance) {
        CFFSubset.ByteBuffer cs = new CFFSubset.ByteBuffer();
        FontInstancer.AppendCharString(cs, g, advance);
        return cs.ToBytes();
    }

    [Fact]
    public void Blend() {
        FontInstancer.CFF2Runner r = new FontInstancer.CFF2Runner(null, 1 << 20);
        r.scalars = new double[] {0.5, 0.25};
        // Two values, 100 and 200, the deltas of 100 (10, 40) and of 200 (-20, 8)
        double[] operands = {7, 100, 200, 10, 40, -20, 8, 2};
        Array.Copy(operands, r.stack, operands.Length);
        r.count = operands.Length;
        r.Blend();
        Assert.Equal(new double[] {7, 115, 192}, r.stack.Take(r.count).ToArray());
    }

    [Fact]
    public void SubroutinesAndTheirLimits() {
        // A global subroutine 0, number -107 with the bias of 107, that moves
        byte[] subr = Cat(Ints(10, 20), Op(21));
        byte[] cs = Cat(Ints(-107), Op(29));
        byte[] data = Cat(cs, subr);
        FontInstancer.CFF2Font font = new FontInstancer.CFF2Font();
        font.t = new FontInstancer.Sfnt(data);
        font.charStrings = new long[][] {new long[] {0, cs.Length}};
        font.globalSubrs = new long[][] {new long[] {cs.Length, data.Length}};
        font.fds.Add(new FontInstancer.CFF2FD());
        font.fdOf = new int[] {0};
        FontInstancer.CFF2Glyph g = new FontInstancer.CFF2Runner(font, 1 << 20).Outline(0);
        Assert.Equal("M 10,20", Ops(g) + " " + string.Join(",", g.points));
        // A subroutine that calls itself
        byte[] loop = Cat(Ints(-107), Op(29));
        font = new FontInstancer.CFF2Font();
        font.t = new FontInstancer.Sfnt(loop);
        font.charStrings = new long[][] {new long[] {0, loop.Length}};
        font.globalSubrs = new long[][] {new long[] {0, loop.Length}};
        font.fds.Add(new FontInstancer.CFF2FD());
        font.fdOf = new int[] {0};
        FontInstancer.CFF2Runner runner = new FontInstancer.CFF2Runner(font, 1 << 20);
        InvalidDataException e = Assert.Throws<InvalidDataException>(() => runner.Outline(0));
        Assert.Contains("too deep", e.Message);
        long[][] biases = {new long[] {0, 107}, new long[] {1239, 107}, new long[] {1240, 1131},
                new long[] {33899, 1131}, new long[] {33900, 32768}};
        foreach (long[] c in biases) {
            Assert.Equal(c[1], FontInstancer.SubrBias(c[0]));
        }
    }

    // The work of a whole font is limited, not only that of each glyph: a
    // glyph of a moveto and 30 lines, 31 operators and 31 points, needs 62
    // units
    [Fact]
    public void WorkOfTheFont() {
        byte[] cs = Cat(Ints(0, 0), Op(21));
        for (int i = 0; i < 30; i++) {
            cs = Cat(cs, Ints(1, 1), Op(5));
        }
        FontInstancer.CFF2Font font = new FontInstancer.CFF2Font();
        font.t = new FontInstancer.Sfnt(cs);
        font.charStrings = new long[][] {new long[] {0, cs.Length}};
        font.fds.Add(new FontInstancer.CFF2FD());
        font.fdOf = new int[] {0};
        FontInstancer.CFF2Glyph g = new FontInstancer.CFF2Runner(font, 63).Outline(0);
        Assert.True(31 == g.ops.Count, "63 units of work: " + g.ops.Count + " operators, want 31");
        FontInstancer.CFF2Runner runner = new FontInstancer.CFF2Runner(font, 50);
        InvalidDataException e = Assert.Throws<InvalidDataException>(() => runner.Outline(0));
        Assert.Contains("more work than its size", e.Message);
    }

    [Fact]
    public void Bounds() {
        // A curve from 0,0 to 100,0 whose control points are at 0,100 and
        // 100,100 reaches 75 at its middle, not 100
        FontInstancer.CFF2Glyph g = new FontInstancer.CFF2Glyph("MC", 0, 0, 0, 100, 100, 100, 100, 0);
        Assert.Equal(new double[] {0, 0, 100, 75}, FontInstancer.CFF2Bounds(g));
    }

    [Fact]
    public void RealNumbers() {
        foreach (double v in new double[] {0.001, -0.5, 1, 0, 1e-5, 123456.75, -2.25e10}) {
            CFFSubset.ByteBuffer b = new CFFSubset.ByteBuffer();
            FontInstancer.AppendCFFReal(b, v);
            byte[] d = b.ToBytes();
            long next;
            double got = FontInstancer.ReadCFFReal(new FontInstancer.Sfnt(d), 1, out next);
            Assert.Equal(v, got);
            Assert.Equal(d.Length, next);
        }
    }

    // The numbers of the FontMatrix written as Go's strconv.FormatFloat(v,
    // 'g', 8, 64) writes them
    [Fact]
    public void RealNumbersAsGoWritesThem() {
        object[][] cases = {
            new object[] {0.001, "0.001"}, new object[] {-0.5, "-0.5"}, new object[] {1.0, "1"},
            new object[] {0.0, "0"}, new object[] {1e-05, "1e-05"}, new object[] {123456.75, "123456.75"},
            new object[] {-2.25e+10, "-2.25e+10"}, new object[] {0.00048828125, "0.00048828125"},
            new object[] {0.0001234567891, "0.00012345679"}, new object[] {1.23456785e+08, "1.2345678e+08"},
            new object[] {1.23456795e+08, "1.234568e+08"}, new object[] {9.99999995e+07, "1e+08"},
            new object[] {1e+08, "1e+08"}, new object[] {1.2345678e+07, "12345678"},
            new object[] {0.000999999949, "0.00099999995"}, new object[] {1e+300, "1e+300"},
            new object[] {5e-324, "4.9406565e-324"}, new object[] {0.1, "0.1"}, new object[] {100.0, "100"},
            new object[] {1.0000000500000001, "1.0000001"},
        };
        foreach (object[] c in cases) {
            Assert.Equal((string) c[1], FontInstancer.FormatG8((double) c[0]));
        }
    }
}
}   // End of namespace PDFjet.NET

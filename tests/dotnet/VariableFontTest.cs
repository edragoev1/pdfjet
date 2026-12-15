/*
 * VariableFontTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading.Tasks;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The instances of variable fonts, VariableFont.InstanceFont and a
/// VariableFont's: the same bytes as Go's, whose instances match fontTools';
/// the metrics, names and tables of an instance; a PDF drawn with two; what
/// is refused; and the instances a VariableFont keeps.
/// </summary>
public class VariableFontTest {
    private const string VARIABLE_FONT = "tests/fonts/IBMPlexSans-Variable.ttf";

    private static byte[] Font() {
        return File.ReadAllBytes(TestSupport.RepoPath(VARIABLE_FONT));
    }

    private static Dictionary<string, float> Axes(params object[] tagsAndValues) {
        Dictionary<string, float> axes = new Dictionary<string, float>();
        for (int i = 0; i < tagsAndValues.Length; i += 2) {
            axes[(string) tagsAndValues[i]] = Convert.ToSingle(tagsAndValues[i + 1]);
        }
        return axes;
    }

    private static byte[] Instance(Dictionary<string, float> axes) {
        return VariableFont.InstanceFont(Font(), axes);
    }

    private static ulong Fnv(byte[] bytes) {
        ulong hash = 0xcbf29ce484222325;
        foreach (byte b in bytes) {
            hash = (hash ^ b) * 0x100000001b3;
        }
        return hash;
    }

    // The table of the tag in a font, as its offset and length
    private static int[] Table(byte[] font, string tag) {
        int count = font[4] << 8 | font[5];
        for (int i = 0; i < count; i++) {
            int r = 12 + 16 * i;
            if (Encoding.ASCII.GetString(font, r, 4) == tag) {
                return new int[] {U32(font, r + 8), U32(font, r + 12)};
            }
        }
        return null;
    }

    private static int U32(byte[] b, int at) {
        return b[at] << 24 | b[at + 1] << 16 | b[at + 2] << 8 | b[at + 3];
    }

    private static int U16(byte[] b, int at) {
        return b[at] << 8 | b[at + 1];
    }

    [Fact]
    public void TheBytesOfGo() {
        // FNV-1a of Go's instances, of the same font and values; at wght 100 the
        // font's rvrn swaps the fraction slash and the naira and won signs
        Assert.Equal((0x2c0b8f855c019283UL, 320492), Hashed(Axes("wght", 350)));
        Assert.Equal((0x2d1d3dec195f5b08UL, 320396), Hashed(Axes("wght", 550, "wdth", 87.5)));
        Assert.Equal((0x109469223de26d02UL, 331780), Hashed(Axes("wght", 100)));
        Assert.Equal((0x6a6f289795f7ae43UL, 320484), Hashed(null));
    }

    private static (ulong, int) Hashed(Dictionary<string, float> axes) {
        byte[] font = Instance(axes);
        return (Fnv(font), font.Length);
    }

    [Fact]
    public void AValueOutsideTheAxisIsItsNearestEnd() {
        Assert.Equal(Instance(Axes("wght", 100)), Instance(Axes("wght", 50)));
    }

    [Fact]
    public void TheMetricsOfMVARAndTheClasses() {
        byte[] light = Instance(Axes("wght", 350));
        int os2 = Table(light, "OS/2")[0];
        Assert.Equal(350, U16(light, os2 + 4));     // usWeightClass
        Assert.Equal(514, U16(light, os2 + 86));    // sxHeight, 516 at the default
        byte[] narrow = Instance(Axes("wdth", 87.5));
        Assert.Equal(4, U16(narrow, Table(narrow, "OS/2")[0] + 6));    // usWidthClass
    }

    [Fact]
    public void TheVariationsAndTheHintingLeftOut() {
        byte[] font = Instance(Axes("wght", 350));
        foreach (string tag in FontInstancer.DROP_FROM_INSTANCE) {
            Assert.True(Table(font, tag) == null, "the instance has a " + tag + " table");
        }
    }

    [Fact]
    public void ThePostScriptName() {
        Assert.Equal("IBMPlexSansRoman_350wght", NameOf(Axes("wght", 350)));
        Assert.Equal("IBMPlexSansRoman_550wght_87.5wdth", NameOf(Axes("wght", 550, "wdth", 87.5)));
        Assert.Equal("IBMPlexSans-Bold", NameOf(Axes("wght", 700)));    // A named instance
        Assert.Equal("IBMPlexSans-Regular", NameOf(null));
    }

    private static string NameOf(Dictionary<string, float> axes) {
        return new Font(TestSupport.NewPDF(), Instance(axes)).GetName();
    }

    [Fact]
    public void AFontOfTheKeptInstanceLeavesItAsItWas() {
        // NewFont gives Font the kept bytes themselves: a PDF drawn with it
        // must not change them for the next
        VariableFont vf = new VariableFont(Font());
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font light = vf.NewFont(pdf, Axes("wght", 350));
        new TextLine(light, "Weight 350, Hamburg").SetLocation(50f, 50f).DrawOn(page);
        pdf.Complete();
        Assert.Equal(Instance(Axes("wght", 350)), vf.Instance(Axes("wght", 350)));
    }

    [Fact]
    public void TwoInstancesDrawTextInAPDF() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font light = new Font(pdf, Instance(Axes("wght", 350)));
        Font regular = new Font(pdf, Instance(null));
        new TextLine(light, "Weight 350, a little lighter").SetLocation(50f, 50f).DrawOn(page);
        new TextLine(regular, "Weight 400, the default").SetLocation(50f, 80f).DrawOn(page);
        pdf.Complete();
        string text = TestSupport.Latin1(stream.ToArray());
        Assert.Contains("+IBMPlexSansRoman_350wght", text);
        Assert.Contains("+IBMPlexSans-Regular", text);
        Assert.True(light.StringWidth(12f, "Hamburg") < regular.StringWidth(12f, "Hamburg"),
                "the light instance is not narrower than the regular one");
    }

    [Fact]
    public void Refusals() {
        byte[] font = Font();
        ArgumentException axis = Assert.Throws<ArgumentException>(
                () => VariableFont.InstanceFont(font, Axes("wdht", 90)));
        Assert.Contains("no axis wdht: its axes are wght, wdth", axis.Message);
        Assert.Throws<ArgumentException>(() => VariableFont.InstanceFont(font, Axes("wght", float.NaN)));
        byte[] staticFont = File.ReadAllBytes(TestSupport.RepoPath("tests/fonts/IBMPlexSans-Regular.ttf"));
        InvalidDataException notVariable = Assert.Throws<InvalidDataException>(
                () => VariableFont.InstanceFont(staticFont, Axes("wght", 350)));
        Assert.Contains("not a variable font: it has no fvar table", notVariable.Message);
        Assert.Throws<InvalidDataException>(
                () => VariableFont.InstanceFont(Encoding.ASCII.GetBytes("not a font"), null));
        byte[] cut = new byte[30000];
        Array.Copy(font, cut, cut.Length);
        InvalidDataException cutShort = Assert.Throws<InvalidDataException>(
                () => VariableFont.InstanceFont(cut, null));
        Assert.Contains("Invalid variable font", cutShort.Message);
    }

    [Fact]
    public void ACompositeGlyphInItselfRefused() {
        byte[] font = Font();
        int loca = Table(font, "loca")[0];
        int glyf = Table(font, "glyf")[0];
        int gid = 0;
        for (; ; gid++) {
            int start = glyf + 2 * U16(font, loca + 2 * gid);
            int end = glyf + 2 * U16(font, loca + 2 * gid + 2);
            if (end > start && (short) U16(font, start) < 0) {
                font[start + 12] = (byte) (gid >> 8);    // Its first component is itself
                font[start + 13] = (byte) gid;
                break;
            }
        }
        InvalidDataException e = Assert.Throws<InvalidDataException>(() => VariableFont.InstanceFont(font, null));
        Assert.Contains("nested too deep, or in a loop", e.Message);
    }

    [Fact]
    public void AnyBytesRefusedOrMadeNeverAnotherException() {
        // Bytes of the font changed here and there, as a fuzzer would: each
        // an instance, or the exception of a font that is not valid
        byte[] font = Font();
        Random random = new Random(20261210);
        for (int run = 0; run < 200; run++) {
            byte[] bad = (byte[]) font.Clone();
            for (int k = 0; k < 8; k++) {
                bad[random.Next(bad.Length)] = (byte) random.Next(256);
            }
            try {
                VariableFont.InstanceFont(bad, Axes("wght", 350));
            } catch (InvalidDataException) {
            } catch (NotSupportedException) {
            }
        }
    }

    [Fact]
    public void AVariableFontMakesTheSameInstances() {
        VariableFont vf = new VariableFont(Font());
        Assert.Equal(Instance(Axes("wght", 350)), vf.Instance(Axes("wght", 350)));
        Assert.Equal(Instance(Axes("wght", 550, "wdth", 87.5)), vf.Instance(Axes("wght", 550, "wdth", 87.5)));
        Assert.Equal(Instance(null), vf.Instance(null));
        Assert.Equal("IBMPlexSansRoman_350wght", vf.NewFont(TestSupport.NewPDF(), Axes("wght", 350)).GetName());
    }

    [Fact]
    public void AnInstanceKeptForRepeatedUse() {
        VariableFont vf = new VariableFont(Font());
        vf.Instance(Axes("wght", 350));
        int kept = vf.CachedBytes();
        vf.Instance(Axes("wght", 350));
        Assert.Equal(kept, vf.CachedBytes());
        // By the value in the axis's range: 50 is 100
        vf.Instance(Axes("wght", 100));
        int two = vf.CachedBytes();
        Assert.True(two > kept);
        vf.Instance(Axes("wght", 50));
        Assert.Equal(two, vf.CachedBytes());
        // A copy: changing it does not change the one kept
        byte[] copy = vf.Instance(Axes("wght", 350));
        copy[0] ^= 0xFF;
        Assert.Equal(Instance(Axes("wght", 350)), vf.Instance(Axes("wght", 350)));
    }

    [Fact]
    public void TheFontsBytesAreCopied() {
        byte[] font = Font();
        VariableFont vf = new VariableFont(font);
        Array.Clear(font, 0, font.Length);
        Assert.Equal(Instance(Axes("wght", 350)), vf.Instance(Axes("wght", 350)));
    }

    // SetCacheSize: 0 keeps none, a smaller size lets go of the ones used
    // least recently, and a size larger than 4 MB keeps more than 4 MB
    [Fact]
    public void TheSizeOfTheCacheSet() {
        VariableFont vf = new VariableFont(Font());
        vf.Instance(Axes("wght", 120));
        vf.Instance(Axes("wght", 140));
        int before = vf.CachedBytes();
        int last = vf.Instance(Axes("wght", 160)).Length;
        Assert.Same(vf, vf.SetCacheSize(last));
        Assert.Equal(1, vf.CachedCount());
        Assert.Equal(last, vf.CachedBytes());
        vf.Instance(Axes("wght", 160));
        Assert.Equal(last, vf.CachedBytes());   // The one used last kept
        vf.SetCacheSize(0);
        vf.Instance(Axes("wght", 200));
        Assert.Equal(0, vf.CachedCount());
        Assert.Equal(0, vf.CachedBytes());
        vf.SetCacheSize(-5);
        vf.Instance(Axes("wght", 200));
        Assert.Equal(0, vf.CachedCount());
        vf.SetCacheSize(64 << 20);
        for (int w = 100; w <= 700; w += 25) {
            vf.Instance(Axes("wght", w));
        }
        Assert.Equal(25, vf.CachedCount());
        Assert.True(vf.CachedBytes() > VariableFont.CACHE_BYTES, "" + vf.CachedBytes());
        Assert.True(before > 0);
    }

    [Fact]
    public void FourMegabytesKeptTheOnesUsedLast() {
        VariableFont vf = new VariableFont(Font());
        vf.Instance(Axes("wght", 100));
        for (int i = 0; i < 20; i++) {
            vf.Instance(Axes("wght", 130 + 30 * i));
            vf.Instance(Axes("wght", 100));     // Used, so kept
        }
        Assert.InRange(vf.CachedBytes(), 10 * 320000, 4 << 20);
    }

    [Fact]
    public void ManyThreadsOneVariableFont() {
        VariableFont vf = new VariableFont(Font());
        byte[][] made = new byte[8][];
        Parallel.For(0, 8, i => made[i] = vf.Instance(Axes("wght", 300 + 50 * (i % 3))));
        for (int i = 0; i < 8; i++) {
            Assert.Equal(Instance(Axes("wght", 300 + 50 * (i % 3))), made[i]);
        }
    }

    [Fact]
    public void TheAxes() {
        List<FontAxis> axes = new VariableFont(Font()).GetAxes();
        Assert.Equal(2, axes.Count);
        Assert.Equal(("wght", 100f, 400f, 700f), (axes[0].Tag, axes[0].Min, axes[0].Default, axes[0].Max));
        Assert.Equal(("wdth", 75f, 100f, 100f), (axes[1].Tag, axes[1].Min, axes[1].Default, axes[1].Max));
        Assert.Throws<InvalidDataException>(() => new VariableFont(Encoding.ASCII.GetBytes("not a font")));
        ArgumentException e = Assert.Throws<ArgumentException>(
                () => new VariableFont(Font()).Instance(Axes("opsz", 12)));
        Assert.Contains("no axis opsz", e.Message);
    }
}
}   // End of namespace PDFjet.NET

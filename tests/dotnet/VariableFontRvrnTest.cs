/*
 * VariableFontRvrnTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The rvrn feature applied to an instance (FontInstancerRvrn.cs): the
/// glyphs Fraunces swaps at each value of its axes, as src/varrvrn_test.go
/// has them, and the same bytes as Go's instances.
/// </summary>
public class VariableFontRvrnTest {
    // Fraunces, Google Fonts' variable .ttf, opsz 9 to 144, wght 100 to 900,
    // SOFT 0 to 100, WONK 0 to 1: its wonky h, m, n, s and & (glyphs 37, 43,
    // 45, 51, 60) become upright ones (38, 44, 46, 52, 61) when WONK is under
    // 0.5, and at its smallest optical sizes whatever WONK is
    private const string FRAUNCES = "tests/fonts/Fraunces-Variable.ttf";
    private const string FRAUNCES_ITALIC = "tests/fonts/Fraunces-Italic-Variable.ttf";

    private static byte[] Instance(string path, params object[] tagsAndValues) {
        Dictionary<string, float> axes = new Dictionary<string, float>();
        for (int i = 0; i < tagsAndValues.Length; i += 2) {
            axes[(string) tagsAndValues[i]] = Convert.ToSingle(tagsAndValues[i + 1]);
        }
        return VariableFont.InstanceFont(File.ReadAllBytes(TestSupport.RepoPath(path)), axes);
    }

    private static int Glyph(byte[] font, char c) {
        return new Font(TestSupport.NewPDF(), font).unicodeToGID.Get(c);
    }

    private static ulong Fnv(byte[] bytes) {
        ulong hash = 0xcbf29ce484222325;
        foreach (byte b in bytes) {
            hash = (hash ^ b) * 0x100000001b3;
        }
        return hash;
    }

    [Fact]
    public void TheGlyphsOfTheAxes() {
        int[] wonky = {37, 43, 45, 51, 60, 29};
        int[] upright = {38, 44, 46, 52, 61, 29};
        object[][] cases = {
            new object[] {new object[] {"opsz", 72, "wght", 400, "WONK", 0}, upright},
            new object[] {new object[] {"opsz", 72, "wght", 400, "WONK", 0.4}, upright},
            new object[] {new object[] {"opsz", 72, "wght", 400, "WONK", 0.6}, wonky},
            new object[] {new object[] {"opsz", 72, "wght", 400, "WONK", 1}, wonky},
            new object[] {new object[] {"opsz", 72, "wght", 400}, wonky},
            new object[] {new object[] {"opsz", 9, "wght", 400}, upright},
            new object[] {new object[] {"opsz", 9, "wght", 900}, upright},
            new object[] {new object[] {"opsz", 144, "wght", 100}, wonky},
            new object[] {new object[] {"opsz", 144, "WONK", 0}, upright},
        };
        const string chars = "hmns&a";
        foreach (object[] c in cases) {
            byte[] font = Instance(FRAUNCES, (object[]) c[0]);
            int[] want = (int[]) c[1];
            for (int i = 0; i < chars.Length; i++) {
                Assert.True(want[i] == Glyph(font, chars[i]),
                        string.Join(", ", (object[]) c[0]) + " " + chars[i]);
            }
        }
        Assert.Equal(583, Glyph(Instance(FRAUNCES, "WONK", 0), 'ñ')); // ñ, 577 when wonky
    }

    [Fact]
    public void TheBytesOfGo() {
        // FNV-1a of Go's instances, of the same fonts and values
        byte[] a = Instance(FRAUNCES, "opsz", 72, "wght", 400, "WONK", 0);
        Assert.Equal((0x1ed1a6718b7a53c6UL, 89668), (Fnv(a), a.Length));
        byte[] b = Instance(FRAUNCES, "opsz", 72, "wght", 400, "WONK", 1);
        Assert.Equal((0x4d971d4beba6dec0UL, 80556), (Fnv(b), b.Length));
        byte[] c = Instance(FRAUNCES_ITALIC, "opsz", 9, "wght", 300);
        Assert.Equal((0xee402c7bf3b3e49dUL, 113844), (Fnv(c), c.Length));
    }

    [Fact]
    public void TheCmapStaysWhereRvrnSwapsNothing() {
        byte[] font = File.ReadAllBytes(TestSupport.RepoPath(FRAUNCES));
        byte[] instance = Instance(FRAUNCES, "opsz", 72, "wght", 400, "WONK", 1);
        Assert.Equal(Table(font, "cmap"), Table(instance, "cmap"));
    }

    // The bytes of the table of the tag in a font
    private static byte[] Table(byte[] font, string tag) {
        int count = font[4] << 8 | font[5];
        for (int i = 0; i < count; i++) {
            int r = 12 + 16 * i;
            if (Encoding.ASCII.GetString(font, r, 4) == tag) {
                int offset = font[r + 8] << 24 | font[r + 9] << 16 | font[r + 10] << 8 | font[r + 11];
                int length = font[r + 12] << 24 | font[r + 13] << 16 | font[r + 14] << 8 | font[r + 15];
                byte[] t = new byte[length];
                Array.Copy(font, offset, t, 0, length);
                return t;
            }
        }
        return null;
    }
}
}

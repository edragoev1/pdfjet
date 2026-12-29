/*
 * TestSupport.cs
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
/// Helpers shared by the unit tests, as in the Java TestSupport. The tests read
/// the PngSuite images and the fonts from the repository root, found by walking
/// up from the test assembly, or from the PDFJET_ROOT environment variable,
/// which is the working directory of the tests too.
/// </summary>
public static class TestSupport {
    /// <summary>The tolerance for coordinates and widths, a hundredth of a point.</summary>
    public const float DELTA = 0.01f;

    private static readonly string Root = FindRoot();

    /// <summary>
    /// The tests run in the repository root, as the examples do, where the
    /// small library reads the fonts PDFjet carries, from resources/fonts.
    /// </summary>
    [System.Runtime.CompilerServices.ModuleInitializer]
    internal static void RunInTheRoot() {
        Directory.SetCurrentDirectory(Root);
    }

    private static string FindRoot() {
        string env = Environment.GetEnvironmentVariable("PDFJET_ROOT");
        if (!string.IsNullOrEmpty(env)) {
            return env;
        }
        DirectoryInfo dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir != null && !Directory.Exists(System.IO.Path.Combine(dir.FullName, "tests/data/PngSuite"))) {
            dir = dir.Parent;
        }
        return dir != null ? dir.FullName : Directory.GetCurrentDirectory();
    }

    public static string RepoPath(string path) {
        return System.IO.Path.Combine(Root, path);
    }

    /// <summary>
    /// Opens a file of the repository, or a font PDFjet carries, as the Font
    /// constructor that takes a path reads it.
    /// </summary>
    public static Stream Open(string path) {
        string file = RepoPath(path);
        if (!File.Exists(file) && path.StartsWith("fonts/", StringComparison.Ordinal)) {
            return Font.Open(path);
        }
        return new FileStream(file, FileMode.Open, FileAccess.Read);
    }

    /// <summary>
    /// The bytes of a file of the repository, or of a font PDFjet carries, as
    /// Open reads them: for the tests that read or patch a font file itself.
    /// </summary>
    public static byte[] FontBytes(string path) {
        using (Stream stream = Open(path)) {
            MemoryStream bytes = new MemoryStream();
            stream.CopyTo(bytes);
            return bytes.ToArray();
        }
    }

    /// <summary>
    /// Returns the font with its character map rewritten so that the second
    /// character of each pair is drawn with the glyph of the first, as Noto
    /// Sans Arabic draws ١ and ۱, and ل and its isolated form ﻝ, with one
    /// glyph, which no font PDFjet carries does in Arabic. The map is a format
    /// 12 subtable of the Windows platform, of every character of the font to
    /// its glyph, put at the end of the font in place of its cmap table, which
    /// PDFjet reads as it reads any font's.
    /// </summary>
    public static byte[] WithSharedGlyphs(byte[] font, int[][] pairs) {
        SortedDictionary<int, int> map = new SortedDictionary<int, int>();
        new OTF(new MemoryStream(font)).unicodeToGID.Each((c, gid) => map[c] = gid);
        foreach (int[] pair in pairs) {
            int gid;
            if (!map.TryGetValue(pair[0], out gid)) {
                throw new ArgumentException(string.Format("the font has no U+{0:X4}", pair[0]));
            }
            map[pair[1]] = gid;
        }
        List<byte> cmap = new List<byte>();
        Action<int> u16 = v => { cmap.Add((byte) (v >> 8)); cmap.Add((byte) v); };
        Action<int> u32 = v => { u16(v >> 16); u16(v & 0xFFFF); };
        u16(0); u16(1);                     // The version, one record
        u16(3); u16(10); u32(12);           // Windows, Unicode full
        u16(12); u16(0); u32(16 + 12 * map.Count); u32(0); u32(map.Count);
        foreach (KeyValuePair<int, int> e in map) {
            u32(e.Key); u32(e.Key); u32(e.Value);
        }
        byte[] patched = new byte[font.Length + cmap.Count];
        Array.Copy(font, patched, font.Length);
        cmap.CopyTo(patched, font.Length);
        int tables = (font[4] & 0xFF) << 8 | (font[5] & 0xFF);
        for (int i = 0; i < tables; i++) {
            int entry = 12 + 16 * i;
            if (Encoding.Latin1.GetString(font, entry, 4) == "cmap") {
                int[] values = {font.Length, cmap.Count};
                for (int k = 0; k < 2; k++) {
                    int at = entry + 8 + 4 * k;
                    patched[at] = (byte) (values[k] >> 24);
                    patched[at + 1] = (byte) (values[k] >> 16);
                    patched[at + 2] = (byte) (values[k] >> 8);
                    patched[at + 3] = (byte) values[k];
                }
                return patched;
            }
        }
        throw new ArgumentException("the font has no cmap table");
    }

    public static PDF NewPDF() {
        return new PDF(new MemoryStream());
    }

    public static Font Helvetica(PDF pdf) {
        return new Font(pdf, CoreFont.HELVETICA);
    }

    /// <summary>
    /// Returns IBM Plex Sans, a font that is embedded, as a document of PDF/A
    /// or PDF/UA needs: a core font is refused in one (review of
    /// 11 October 2026, #6).
    /// </summary>
    public static Font PlexSans(PDF pdf) {
        return new Font(pdf, RepoPath("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
    }

    public static string Latin1(byte[] bytes) {
        return Encoding.Latin1.GetString(bytes);
    }

    /// <summary>Returns the content stream of the page, which is not compressed yet.</summary>
    public static string Content(Page page) {
        return Latin1(page.GetContent());
    }

    /// <summary>
    /// Returns the text as PDF writes a text string: UTF-16 with its byte order
    /// mark, in lower case hexadecimal, as AppendTextString writes it.
    /// </summary>
    public static string TextString(string text) {
        StringBuilder sb = new StringBuilder("<feff");
        foreach (char unit in text) {
            sb.Append(((int) unit).ToString("x4"));
        }
        return sb.Append('>').ToString();
    }

    /// <summary>Returns the bytes of ASCII text in lower case hexadecimal, as an address is written.</summary>
    public static string AsciiHex(string text) {
        return Convert.ToHexString(Encoding.ASCII.GetBytes(text)).ToLowerInvariant();
    }

    /// <summary>
    /// Returns ASCII text as Helvetica, Times or Courier draws it: the numbers of
    /// its glyphs in Arimo, Tinos or Cousine, upper case hexadecimal, which are 29
    /// less than the characters in all but the italics of Arimo.
    /// </summary>
    public static string Hex(string text) {
        StringBuilder sb = new StringBuilder();
        foreach (byte b in Encoding.Latin1.GetBytes(text)) {
            sb.Append((b - 29).ToString("X4"));
        }
        return sb.ToString();
    }

    /// <summary>
    /// Hex for letters and spaces in the italics of Helvetica: the glyphs of the
    /// italics of Arimo are the space, 1, then A to Z and a to z.
    /// </summary>
    public static string HexItalic(string text) {
        StringBuilder sb = new StringBuilder();
        foreach (char c in text) {
            int gid = (c >= 'a') ? c - 'a' + 28 : (c >= 'A') ? c - 'A' + 2 : 1;
            sb.Append(gid.ToString("X4"));
        }
        return sb.ToString();
    }

    /// <summary>
    /// Returns the text of the glyphs that Hex gives, and of the ellipsis, the
    /// glyph 170.
    /// </summary>
    public static string Unhex(string glyphs) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i + 4 <= glyphs.Length; i += 4) {
            int gid = Convert.ToInt32(glyphs.Substring(i, 4), 16);
            sb.Append((gid == 170) ? '\u2026' : (char) (gid + 29));
        }
        return sb.ToString();
    }

    /// <summary>
    /// Returns the x and the y of the Td before the first text, drawn in a core
    /// font, that starts with the text.
    /// </summary>
    public static float[] PositionOf(string content, string text) {
        int i = content.IndexOf("<" + Hex(text), StringComparison.Ordinal);
        if (i == -1) {
            throw new Xunit.Sdk.XunitException("\"" + text + "\" is not drawn:\n" + content);
        }
        int td = content.LastIndexOf(" Td\n", i, StringComparison.Ordinal);
        int start = content.LastIndexOf('\n', td) + 1;
        string[] parts = content.Substring(start, td - start).Split(' ');
        return new float[] {
            float.Parse(parts[0], System.Globalization.CultureInfo.InvariantCulture),
            float.Parse(parts[1], System.Globalization.CultureInfo.InvariantCulture)};
    }

    /// <summary>
    /// Returns the fill color set last before the text, drawn in a core font, as
    /// its operator, for example "1 1 1 rg".
    /// </summary>
    public static string FillColorBefore(string content, string text) {
        int rg = content.LastIndexOf(" rg\n", content.IndexOf("<" + Hex(text) + ">"), System.StringComparison.Ordinal);
        int start = content.LastIndexOf('\n', rg) + 1;
        return content.Substring(start, rg + 3 - start);
    }

    /// <summary>Decodes a PDF text string written as a hexadecimal string with a UTF-16BE byte order mark.</summary>
    public static string Utf16Hex(string value) {
        string digits = value.Replace("<", "").Replace(">", "").Replace(" ", "").Replace("\n", "");
        byte[] bytes = new byte[digits.Length / 2];
        for (int i = 0; i < bytes.Length; i++) {
            bytes[i] = Convert.ToByte(digits.Substring(2 * i, 2), 16);
        }
        string text = Encoding.BigEndianUnicode.GetString(bytes);
        return text.StartsWith("﻿", StringComparison.Ordinal) ? text.Substring(1) : text;
    }

    public static List<PDFobj> Read(byte[] pdf) {
        return new PDF().Read(new MemoryStream(pdf));
    }

    public static List<PDFobj> Read(byte[] pdf, string password) {
        return new PDF().Read(new MemoryStream(pdf), password);
    }

    /// <summary>Returns the first /ID of the trailer.</summary>
    public static string TrailerID(byte[] pdf) {
        string raw = Latin1(pdf);
        int start = raw.LastIndexOf("/ID[<", StringComparison.Ordinal) + 5;
        return raw.Substring(start, raw.IndexOf('>', start) - start);
    }

    /// <summary>Returns the object that holds the key, or null.</summary>
    public static PDFobj FindObject(List<PDFobj> objects, string key) {
        foreach (PDFobj obj in objects) {
            if (obj.GetValue(key).Length > 0) {
                return obj;
            }
        }
        return null;
    }

    public static string Crc32(byte[] data) {
        uint crc = 0xFFFFFFFF;
        foreach (byte b in data) {
            crc ^= b;
            for (int k = 0; k < 8; k++) {
                crc = (crc & 1) != 0 ? (crc >> 1) ^ 0xEDB88320 : crc >> 1;
            }
        }
        return (~crc).ToString("x8", System.Globalization.CultureInfo.InvariantCulture);
    }

    public static void AssertNear(float expected, float actual, float delta, string what = "") {
        Assert.True(Math.Abs(expected - actual) <= delta, what + ": expected " + expected + " but was " + actual);
    }

    public static void AssertXY(float x, float y, float[] xy) {
        AssertNear(x, xy[0], DELTA, "x");
        AssertNear(y, xy[1], DELTA, "y");
    }

    public static void AssertRGB(float r, float g, float b, float[] rgb) {
        Assert.Equal(3, rgb.Length);
        AssertNear(r, rgb[0], 0.0001f, "red");
        AssertNear(g, rgb[1], 0.0001f, "green");
        AssertNear(b, rgb[2], 0.0001f, "blue");
    }

    /// <summary>A directory that is deleted when the test is disposed, like the JUnit TempDir.</summary>
    public sealed class TempDir : IDisposable {
        public string Path { get; } = System.IO.Path.Combine(System.IO.Path.GetTempPath(),
                "pdfjet-test-" + Guid.NewGuid().ToString("N"));

        public TempDir() {
            Directory.CreateDirectory(Path);
        }

        public string Write(string name, byte[] bytes) {
            string file = System.IO.Path.Combine(Path, name);
            File.WriteAllBytes(file, bytes);
            return file;
        }

        public void Dispose() {
            Directory.Delete(Path, true);
        }
    }

    // Returns the milliseconds the work takes, the shortest of up to three
    // runs: a run over the limit is run again, as a machine under load can make
    // a linear run slow once, where a quadratic one is slow every time (review
    // of 12 October 2026, C6).
    public static long ShortestMillis(long limit, Action work) {
        long shortest = long.MaxValue;
        for (int run = 0; run < 3 && shortest >= limit; run++) {
            var watch = System.Diagnostics.Stopwatch.StartNew();
            work();
            shortest = Math.Min(shortest, watch.ElapsedMilliseconds);
        }
        return shortest;
    }

    // Checks that the work of size 8n takes less than 32 times the work of
    // size n, each the shortest of three runs: the time of a linear algorithm
    // grows 8 times, and that of a quadratic one, whose time dominates at n,
    // near 64 times. A ratio holds on a busy computer, where limits in seconds
    // failed (CI, 30 October 2026); the sizes are timed in turns, and all
    // again up to three times, as load can fall on one of them only, where a
    // quadratic algorithm fails every time. It compared 2n with n under 3.8
    // until 16 November 2026, then 4n with n under 8, which GitHub's runners
    // failed on half the pushes of that day (1,600 entries 422 ms against
    // 38 for 400): a larger PDF outgrows the processor's cache, and a linear
    // reader's 4 times became 8 to 12. 32 leaves a linear algorithm four
    // times its ratio, and a quadratic one still fails by twice the limit.
    public static void AssertLinearTime(int n, Action<int> work) {
        long small = 0L;
        long large = 0L;
        for (int attempt = 0; attempt < 3; attempt++) {
            small = long.MaxValue;
            large = long.MaxValue;
            for (int run = 0; run < 3; run++) {
                var watch = System.Diagnostics.Stopwatch.StartNew();
                work(n);
                small = Math.Min(small, watch.ElapsedTicks);
                watch.Restart();
                work(8*n);
                large = Math.Min(large, watch.ElapsedTicks);
            }
            if (large < 32L*small) {
                return;
            }
        }
        long perMillisecond = System.Diagnostics.Stopwatch.Frequency/1000L;
        Assert.Fail("size " + 8*n + " took " + large/perMillisecond + " ms, and size " + n + " " + small/perMillisecond
                + " ms");
    }
}

/// <summary>The classes whose tests compare the time of a small and a large
/// piece of work (AssertLinearTime, and the shortest of several runs): xUnit
/// runs the classes of the tests at the same time, and on a GitHub runner one
/// class slowed another's larger piece, failing a different such test on
/// most pushes of 16 November 2026 (86 ms against 9).
/// This collection runs alone, after the others.</summary>
[CollectionDefinition("Timing", DisableParallelization = true)]
public class TimingCollection {
}
}

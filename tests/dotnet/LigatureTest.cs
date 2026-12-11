/*
 * LigatureTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The ligatures of TrueType and OpenType fonts, as in the Go
/// ligature_test.go: the liga feature of the GSUB table, drawn as HarfBuzz
/// draws it, measured as it is drawn and copied as its letters.
/// </summary>
public class LigatureTest {
    private const string SerifFont = "tests/fonts/SourceSerif4-Regular.ttf";
    private const string PlexFont = "tests/fonts/IBMPlexSans-Regular.otf";

    private static Font OpenFont(PDF pdf, string path) {
        return new Font(pdf, TestSupport.RepoPath(path));
    }

    // Returns the glyphs the text is drawn with, its ligatures drawn, or the
    // glyphs of its characters when it has none.
    private static int[] LigatedGIDs(Font font, string text) {
        List<int> gids = new List<int>();
        if (font.LigatedText(text, out LigatedGlyph[] glyphs)) {
            foreach (LigatedGlyph g in glyphs) {
                gids.Add(g.gid);
            }
            return gids.ToArray();
        }
        for (int i = 0; i < text.Length; i += Util.CharCount(text, i)) {
            if (font.DrawnGlyph(Util.CodePointAt(text, i), out int gid)) {
                gids.Add(gid);
            }
        }
        return gids.ToArray();
    }

    // The glyphs of hb-shape --features=-kern,-calt,-clig,-ccmp,-locl,-mark,
    // -mkmk,-rlig,-dlig,-rclt: HarfBuzz with the liga feature alone
    [Fact]
    public void LigaturesAsHarfBuzzDrawsThem() {
        PDF pdf = TestSupport.NewPDF();
        Font serif = OpenFont(pdf, SerifFont).SetLigatures(true);
        Font plex = OpenFont(pdf, PlexFont).SetLigatures(true);
        (Font font, string text, int[] want)[] cases = {
            (serif, "office affluent fjord",
                    new int[] {42, 422, 30, 32, 1, 28, 424, 48, 32, 41, 47, 1, 418, 42, 45, 31}),
            (serif, "fifty-fifth flight", new int[] {417, 420, 52, 502, 417, 420, 35, 1, 419, 36, 34, 35, 47}),
            (serif, "Afterward", new int[] {2, 420, 32, 45, 50, 28, 45, 31}),
            (serif, "ffl ffi ff fi fl ft fj", new int[] {424, 1, 422, 1, 421, 1, 417, 1, 419, 1, 420, 1, 418}),
            (plex, "office fifty", new int[] {18, 7, 194, 4, 6, 993, 194, 7, 23, 28}),
        };
        foreach (var c in cases) {
            Assert.Equal(c.want, LigatedGIDs(c.font, c.text));
        }
    }

    // Off unless turned on, and off again: the text drawn with the glyphs of
    // its characters
    [Fact]
    public void LigaturesOffByDefault() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, SerifFont);
        Assert.False(font.LigatedText("office", out _), "ligatures drawn without SetLigatures(true)");
        font.SetLigatures(true);
        Assert.True(font.LigatedText("office", out _), "no ligature with SetLigatures(true)");
        font.SetLigatures(false);
        Assert.False(font.LigatedText("office", out _), "ligatures drawn after SetLigatures(false)");
    }

    // A character not drawn, as a soft hyphen, ends the run of a ligature, and
    // so do the letters of other scripts; marks are drawn as shaping places
    // them
    [Fact]
    public void LigaturesWhereTheyAreNot() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, SerifFont).SetLigatures(true);
        foreach (string text in new string[] {"of\u00ADfice", "f\u200Ci", "fi\u0301", "abc", ""}) {
            if (font.LigatedText(text, out LigatedGlyph[] glyphs)) {
                foreach (LigatedGlyph g in glyphs) {
                    string run = text.Substring(g.start, g.end - g.start);
                    Assert.False(g.ligature && run.IndexOfAny(new char[] {'\u00AD', '\u200C', '\u0301'}) >= 0,
                            text + ": a ligature over " + run);
                }
            }
        }
        // The soft hyphen: f, then fi
        Assert.Equal(new int[] {42, 33, 417, 30, 32}, LigatedGIDs(font, "of\u00ADfice"));
    }

    // StringWidth and GetFitChars measure the text as it is drawn: the
    // ligature's advance, not its letters'
    [Fact]
    public void LigaturesMeasured() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, SerifFont);
        font.SetSize(10f);
        float without = font.StringWidth(10f, "office");
        font.SetLigatures(true);
        float with = font.StringWidth(10f, "office");
        Assert.True(font.LigatedText("office", out LigatedGlyph[] glyphs));
        int units = 0;
        foreach (LigatedGlyph g in glyphs) {
            units += font.GlyphAdvance(g.gid);
        }
        Assert.Equal((float) units*10f/font.unitsPerEm, with);
        Assert.NotEqual(without, with);
        // "office" fits whole in its width; in the room of "o" and part of
        // the ffi, only "o"
        Assert.Equal(6, font.GetFitChars("office", with));
        float o = font.StringWidth(10f, "o");
        Assert.Equal(1, font.GetFitChars("office", o + 0.5f));
        float ffi = font.StringWidth(10f, "offi");
        Assert.Equal(4, font.GetFitChars("office", ffi));
    }

    // Kerned with the letters around it as the font kerns its glyph
    [Fact]
    public void LigaturesKerned() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, SerifFont).SetLigatures(true).SetKernPairs(true);
        font.SetSize(10f);
        Assert.True(font.LigatedText("Toffi", out LigatedGlyph[] glyphs));
        float want = (float) font.LigatedAdvance(glyphs)*10f/font.unitsPerEm;
        Assert.Equal(want, font.StringWidth(10f, "Toffi"));
        Kerning k = font.kernTables.Read(font);
        Assert.Equal(k.Pair(glyphs[0].gid, glyphs[1].gid), font.GlyphKerning(glyphs[0].gid, glyphs[1].gid));
    }

    // The glyph of a ligature is copied as its letters, through the ToUnicode
    // map, and one drawn for other text than its first is in a span of its
    // own text
    [Fact]
    public void LigaturesCopiedAsTheirLetters() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, SerifFont).SetLigatures(true);
        font.SetSize(12f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextLine line = new TextLine(font, "office affluent ﬁ fifty");
        line.SetLocation(50f, 50f);
        line.DrawOn(page);
        string map = FontWriter.ToUnicodeCMap(font, null).ToLowerInvariant();
        foreach (string want in new string[] {"<01a6> <006600660069>", "<01a8> <00660066006c>", "<01a1> <fb01>"}) {
            Assert.Contains(want, map);
        }
        // U+FB01 was drawn first with the glyph of fi, which is copied as it:
        // the fi of fifty is in a span of its own text
        Assert.Contains("/actualtext <feff00660069>", TestSupport.Content(page).ToLowerInvariant());
    }

    // The glyph of a ligature past the glyphs of the character map, where
    // fonts often put them, is copied as its letters too
    [Fact]
    public void LigaturesPastTheCharacterMap() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, SerifFont).SetLigatures(true);
        font.SetSize(12f);
        System.Array.Resize(ref font.unicodeOf, 400); // The ligatures are glyphs 417 to 425
        TextLine line = new TextLine(font, "office");
        line.SetLocation(50f, 50f);
        line.DrawOn(new Page(pdf, Letter.PORTRAIT));
        Assert.Contains("<01a6> <006600660069>", FontWriter.ToUnicodeCMap(font, null).ToLowerInvariant());
    }

    // With ligatures on, TextBlock and BigTable measure a line a word at a
    // time, by runs, when no ligature takes in the space: the same lines, to
    // the bit, as the line measured whole again for each word, which the space
    // taken in makes them do. Random paragraphs of words with and without
    // ligatures, kerned and not, at widths where a word decides by a hair.
    [Fact]
    public void LigaturesMeasuredByRunsAsWhole() {
        string[] pieces = {"office", "ff", "fi", "fl", "ffi", "ffl", "ft", "fj", "AV", "To", "Wa", "y.", "f", "i",
            "word", "Ünïcödé", "Ж", "€12.50", "a", "W", "—", "\u00ADfi", "f\u00ADf", "supercalifragilistic", "",
            "e\u0301", "f\u200Ci", "f\u200Bi"};
        Random rng = new Random(925);
        foreach (string file in new string[] {SerifFont, PlexFont}) {
            foreach (bool kern in new bool[] {true, false}) {
                PDF pdf = TestSupport.NewPDF();
                Font font = OpenFont(pdf, file).SetKernPairs(kern).SetLigatures(true);
                font.SetSize(9.5f);
                Assert.True(font.MeasuresByRuns(), file + ": not measured by runs with ligatures");
                List<(string text, float width)> samples = new List<(string, float)>();
                for (int i = 0; i < 1500; i++) {
                    string[] words = new string[1 + rng.Next(30)];
                    for (int j = 0; j < words.Length; j++) {
                        words[j] = pieces[rng.Next(pieces.Length)] + pieces[rng.Next(pieces.Length)];
                    }
                    string text = string.Join(" ", words);
                    float width = 0f;
                    int count = Util.CodePointCount(text);
                    if (count > 0) {
                        // The first 1 to count characters of the text
                        int end = 0;
                        for (int n = 1 + rng.Next(count); n > 0; n--) {
                            end += Util.CharCount(text, end);
                        }
                        width = font.StringWidth(9.5f, text.Substring(0, end));
                    }
                    if (rng.Next(3) == 0) {
                        width = 20 + rng.Next(300);
                    }
                    samples.Add((text, width));
                }
                List<string> Lines() {
                    List<string> all = new List<string>();
                    foreach (var sample in samples) {
                        TextBlock block = new TextBlock(font, sample.text).SetFontSize(9.5f).SetWidth(sample.width);
                        foreach (TextLine line in block.GetTextLines()) {
                            all.Add(line.GetText());
                        }
                        all.Add("|");
                        BigTable.TextMeasure measure = new BigTable.TextMeasure(font, null);
                        all.Add(string.Join("\n", BigTable.Wrap(sample.text, measure, sample.width)));
                    }
                    return all;
                }
                List<string> byRuns = Lines();
                // The space taken in by a ligature, though none is drawn of it
                font.DrawnGlyph(' ', out int space);
                Ligatures l = font.ligatureTables.Read();
                l.Mark(ref l.parts, space);
                Assert.False(font.MeasuresByRuns(), "measured by runs with the space taken in");
                List<string> whole = Lines();
                Assert.Equal(whole.Count, byRuns.Count);
                for (int i = 0; i < whole.Count; i++) {
                    Assert.True(byRuns[i] == whole[i], file + " kern " + kern + " line " + i +
                            ":\n by runs " + byRuns[i] + "\n whole   " + whole[i]);
                }
            }
        }
    }

    // U+FB01 drawn after "fi" was drawn as the ligature's glyph is drawn in a
    // span of its own: the glyph copies as the letters it was first drawn for,
    // and every "fi" before is not copied as U+FB01 (review of 11 December 2026)
    [Fact]
    public void LigaturesTheirFormDrawnAfterThem() {
        PDF pdf = TestSupport.NewPDF();
        Font font = OpenFont(pdf, PlexFont).SetLigatures(true);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "final figure").SetLocation(50f, 100f).DrawOn(page);
        new TextLine(font, "\uFB01").SetLocation(50f, 200f).DrawOn(page);
        Assert.True(FontWriter.ToUnicodeCMap(font, null).ToLowerInvariant().Contains("<00c2> <00660069>"),
                "the glyph of fi not copied as f, i");
        Assert.True(TestSupport.Content(page).Contains("/Span <</ActualText <FEFFFB01>>> BDC"),
                "U+FB01 not drawn in a span of its own");
    }
}
}   // End of namespace PDFjet.NET

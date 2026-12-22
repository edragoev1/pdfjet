/*
 * TextColumnTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System.Globalization;
using System;
using System.Collections.Generic;
using Xunit;

namespace PDFjet.NET {
public class TextColumnTest {
    private const string EIGHT_WORDS = "alpha beta gamma delta epsilon zeta eta theta";

    private static TextColumn Column(Font font, string text, Alignment alignment) {
        TextColumn column = new TextColumn();
        column.SetWidth(200f);
        column.SetTextAlignment(alignment);
        column.AddParagraph(new Paragraph(new TextLine(font, text)));
        column.SetLocation(100f, 100f);
        return column;
    }

    // The x of every Td of the content, in the order they are written, with the y.
    private static List<float[]> Positions(string content) {
        List<float[]> list = new List<float[]>();
        foreach (string line in content.Split('\n')) {
            if (line.EndsWith(" Td")) {
                string[] parts = line.Split(' ');
                list.Add(new float[] {
                        float.Parse(parts[0], CultureInfo.InvariantCulture), float.Parse(parts[1],
                                CultureInfo.InvariantCulture)});
            }
        }
        return list;
    }

    private static float LastXOfFirstLine(List<float[]> positions) {
        float y = positions[0][1];
        float lastX = 0f;
        foreach (float[] position in positions) {
            if (position[1] == y) {
                lastX = position[0];
            }
        }
        return lastX;
    }

    [Fact]
    public void AParagraphIsAsTallAsItsTextAndNoTaller() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        // The ascent and the descent of one line, not a whole line of spacing.
        TextColumn column = Column(font, "one short line", Alignment.LEFT);
        Assert.Equal(font.GetBodyHeight(font.GetSize()), column.GetSize().GetHeight(),
                TestSupport.DELTA);
        // A cell measures the column as it measures its own text.
        Cell withColumn = new Cell(font);
        TextColumn inCell = new TextColumn();
        inCell.SetWidth(200f);
        inCell.AddParagraph(new Paragraph(new TextLine(font, "one short line")));
        withColumn.SetTextColumn(inCell);
        Assert.Equal(new Cell(font, "one short line").GetHeight(200f),
                withColumn.GetHeight(200f), TestSupport.DELTA);
    }

    [Fact]
    public void RightAlignedTextReachesTheRightEdge() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Column(font, EIGHT_WORDS, Alignment.RIGHT).DrawOn(page);
        // "zeta" is the last token of the first line; its space is not text.
        float lastX = LastXOfFirstLine(Positions(TestSupport.Content(page)));
        Assert.Equal(300f, lastX + font.StringWidth(font.GetSize(), "zeta"), TestSupport.DELTA);
    }

    [Fact]
    public void AJustifiedLineReachesBothEdges() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Column(font, EIGHT_WORDS + " iota kappa", Alignment.JUSTIFY).DrawOn(page);
        List<float[]> positions = Positions(TestSupport.Content(page));
        Assert.Equal(100f, positions[0][0], TestSupport.DELTA);
        Assert.Equal(300f, LastXOfFirstLine(positions) + font.StringWidth(font.GetSize(), "zeta"),
                TestSupport.DELTA);
    }

    [Fact]
    public void AWordWiderThanTheColumnLeavesNoBlankLineAboveIt() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        TextColumn wide = new TextColumn();
        wide.SetWidth(120f);
        wide.AddParagraph(new Paragraph(
                new TextLine(font, "Supercalifragilisticexpialidocious bbb ccc")));
        wide.SetLocation(0f, 0f);
        // The long word on a line of its own and the two short words on the next.
        Assert.Equal(2f * font.GetBodyHeight(font.GetSize()), wide.GetSize().GetHeight(),
                TestSupport.DELTA);
        Page page = new Page(pdf, Letter.PORTRAIT);
        wide.SetLocation(100f, 100f);
        wide.DrawOn(page);
        List<float[]> positions = Positions(TestSupport.Content(page));
        // The first token is drawn on the first line, at the ascent of the font.
        Assert.Equal(100f + font.GetAscent(font.GetSize()), 792f - positions[0][1],
                TestSupport.DELTA);
    }

    [Fact]
    public void TheUnderlineOfALineStopsAtItsTextAndRunsThroughIt() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextLine underlined = new TextLine(font, EIGHT_WORDS);
        underlined.SetUnderline(true);
        TextColumn column = new TextColumn();
        column.SetWidth(200f);
        column.AddParagraph(new Paragraph(underlined));
        column.SetLocation(100f, 100f);
        column.DrawOn(page);
        // The segments of a line follow each other without a gap, and the last
        // one stops at the text rather than after the space that follows it.
        List<float[]> segments = new List<float[]>();
        string[] rows = TestSupport.Content(page).Split('\n');
        for (int i = 0; i < rows.Length - 1; i++) {
            if (rows[i].EndsWith(" m") && rows[i + 1].EndsWith(" l")) {
                segments.Add(new float[] {
                        float.Parse(rows[i].Split(' ')[0], CultureInfo.InvariantCulture),
                        float.Parse(rows[i + 1].Split(' ')[0], CultureInfo.InvariantCulture),
                        float.Parse(rows[i].Split(' ')[1], CultureInfo.InvariantCulture)});
            }
        }
        Assert.True(segments.Count > 2);
        for (int i = 1; i < segments.Count; i++) {
            if (segments[i][2] == segments[i - 1][2]) {      // the same line
                Assert.Equal(segments[i - 1][1], segments[i][0], TestSupport.DELTA);
            }
        }
        // The first line ends with "zeta", underlined up to its last character
        // and no further: the space after it is not text.
        float endOfFirstLine = 0f;
        foreach (float[] segment in segments) {
            if (segment[2] == segments[0][2]) {
                endOfFirstLine = segment[1];
            }
        }
        float lastTokenX = LastXOfFirstLine(Positions(TestSupport.Content(page)));
        Assert.Equal(lastTokenX + font.StringWidth(font.GetSize(), "zeta"), endOfFirstLine,
                TestSupport.DELTA);
    }
    // The number of times the text is in the string.
    private static int Count(string str, string text) {
        return str.Split(new string[] {text}, StringSplitOptions.None).Length - 1;
    }

    [Fact]
    public void AParagraphIsOneStructureElementOfTheTypeItIsGiven() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        // The words of a paragraph are drawn one at a time, and each was an
        // element of its own, so a reader read every word as a paragraph.
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = TestSupport.Helvetica(pdf);
        TextColumn column = new TextColumn();
        column.SetWidth(200f);
        column.SetLocation(100f, 100f);
        column.AddParagraph(new Paragraph()
                .SetStructureType(StructElem.H1).Add(new TextLine(font, EIGHT_WORDS)));
        column.AddParagraph(new Paragraph().Add(new TextLine(font, EIGHT_WORDS)));
        Page page = new Page(pdf, Letter.PORTRAIT);
        column.DrawOn(page);
        string content = TestSupport.Latin1(page.GetContent());
        // The eight words of each paragraph are its marked contents.
        Assert.Equal(8, Count(content, "/H1 <</MCID"));
        Assert.Equal(8, Count(content, "/P <</MCID"));
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, Count(raw, "/S /H1\n"));
        Assert.Equal(1, Count(raw, "/S /P\n"));
        Assert.Contains("/K [0 1 2 3 4 5 6 7]", raw);
    }

    [Fact]
    public void TheLanguageOfATextLineIsKeptInItsWords() {
        // The paragraph is one element for its words, which dropped the
        // language of the text line they came from, so the Greek of a table cell was
        // read as English (the viewer pass, 7 October 2026). Each word keeps
        // it in its marked content; a text line of no language adds none.
        PDF pdf = new PDF(new System.IO.MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
        Font font = TestSupport.Helvetica(pdf);
        TextColumn column = new TextColumn();
        column.SetWidth(200f);
        column.SetLocation(100f, 100f);
        column.AddParagraph(new Paragraph().Add(new TextLine(font, EIGHT_WORDS).SetLanguage("el")));
        column.AddParagraph(new Paragraph().Add(new TextLine(font, EIGHT_WORDS)));
        Page page = new Page(pdf, Letter.PORTRAIT);
        column.DrawOn(page);
        string content = TestSupport.Latin1(page.GetContent());
        Assert.Equal(8, Count(content.ToLowerInvariant(), "/lang <656c>"));
        Assert.Equal(8, Count(content, "/Lang"));
    }

    [Fact]
    public void ACJKParagraphHasTheLanguageGiven() {
        // Example_13's Chinese was read as English, as AddCJKParagraph took no
        // language (the NVDA pass, 7 October 2026). Every line it makes has
        // the language given; with none, it gives none.
        foreach (string language in new string[] {"zh-Hans", null}) {
            PDF pdf = new PDF(new System.IO.MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
            Font font = TestSupport.Helvetica(pdf);
            TextColumn column = new TextColumn();
            column.SetWidth(100f);
            column.SetLocation(100f, 100f);
            if (language == null) {
                column.AddCJKParagraph(font, "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
            } else {
                column.AddCJKParagraph(font, "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", language);
            }
            Page page = new Page(pdf, Letter.PORTRAIT);
            column.DrawOn(page);
            string content = TestSupport.Latin1(page.GetContent());
            int lines = Count(content, "/P <</MCID");
            int want = language == null ? 0 : lines;
            Assert.True(lines >= 2, content);
            Assert.Equal(want, Count(content.ToLowerInvariant(), "/lang <7a682d48616e73>"));
            Assert.Equal(want, Count(content, "/Lang"));
        }
    }

    private static string DrawJoinedColumn(float width, Alignment alignment, params string[] texts) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        TextColumn column = new TextColumn();
        column.SetWidth(width);
        column.SetTextAlignment(alignment);
        column.AddParagraph(TextFrameTest.JoinedParagraph(font, texts));
        column.SetLocation(10f, 10f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        column.DrawOn(page);
        return TestSupport.Content(page);
    }

    [Fact]
    public void AJoinedTextLineHasNoSpaceBeforeIt() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoinedColumn(300f, Alignment.LEFT, "one", "+,", "two");
        float[] one = TestSupport.PositionOf(content, "one");
        float[] comma = TestSupport.PositionOf(content, ",");
        float[] two = TestSupport.PositionOf(content, "two");
        TestSupport.AssertNear(one[0] + font.StringWidth("one"), comma[0], TestSupport.DELTA, "comma x");
        TestSupport.AssertNear(comma[0] + font.StringWidth(", "), two[0], TestSupport.DELTA, "two x");
    }

    [Fact]
    public void ALineDoesNotBreakInsideAJoinedWord() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        float width = font.StringWidth("aaa bbb") + 1f;
        string content = DrawJoinedColumn(width, Alignment.LEFT, "aaa bbb", "+ccc");
        float[] aaa = TestSupport.PositionOf(content, "aaa");
        float[] bbb = TestSupport.PositionOf(content, "bbb");
        float[] ccc = TestSupport.PositionOf(content, "ccc");
        Assert.True(bbb[1] < aaa[1], "bbb is on the second line");
        TestSupport.AssertNear(10f, bbb[0], TestSupport.DELTA, "bbb x");
        TestSupport.AssertNear(bbb[1], ccc[1], TestSupport.DELTA, "ccc y");
        TestSupport.AssertNear(bbb[0] + font.StringWidth("bbb"), ccc[0], TestSupport.DELTA, "ccc x");
    }

    [Fact]
    public void AJoinedWordWiderThanTheColumnBreaksWhereItIsJoined() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoinedColumn(font.StringWidth("abc") + 1f, Alignment.LEFT, "abc", "+def");
        float[] abc = TestSupport.PositionOf(content, "abc");
        float[] def = TestSupport.PositionOf(content, "def");
        Assert.True(def[1] < abc[1], "def is on the second line");
        TestSupport.AssertNear(10f, def[0], TestSupport.DELTA, "def x");
    }

    [Fact]
    public void ASpaceWhereTheyMeetKeepsJoinedTextLinesApart() {
        Assert.Equal(DrawJoinedColumn(300f, Alignment.LEFT, "one", "two"),
                DrawJoinedColumn(300f, Alignment.LEFT, "one", "+ two"));
    }

    // A U+3000 IDEOGRAPHIC SPACE where two joined text lines of Korean, or of
    // Latin, meet keeps them apart, as a space does: the text splits into words there.
    [Fact]
    public void AnIdeographicSpaceWhereTheyMeetKeepsJoinedTextLinesApart() {
        foreach (string[] words in new string[][] {new[] {"안녕", "세계"}, new[] {"one", "two"}}) {
            string apart = DrawJoinedColumn(300f, Alignment.LEFT, words[0], words[1]);
            Assert.Equal(apart, DrawJoinedColumn(300f, Alignment.LEFT, words[0] + "\u3000", "+" + words[1]));
            Assert.Equal(apart, DrawJoinedColumn(300f, Alignment.LEFT, words[0], "+\u3000" + words[1]));
        }
    }

    [Fact]
    public void AJustifiedLineDoesNotWidenAJoin() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoinedColumn(200f, Alignment.JUSTIFY,
                "one two three", "+,", "four five six seven eight nine ten eleven twelve");
        float[] three = TestSupport.PositionOf(content, "three");
        float[] comma = TestSupport.PositionOf(content, ",");
        float[] four = TestSupport.PositionOf(content, "four");
        TestSupport.AssertNear(three[1], four[1], TestSupport.DELTA, "four y");
        TestSupport.AssertNear(three[0] + font.StringWidth("three"), comma[0], TestSupport.DELTA, "comma x");
        Assert.True(four[0] > comma[0] + font.StringWidth(", ") + 1f, "the line is justified");
    }

    [Fact]
    public void TheSpaceBetweenTwoTextLinesIsTheNarrowerOfTheirSpaces() {
        TextFrameTest.CheckTheNarrowerSpaceIsUsed(true);
    }

    [Fact]
    public void AMovedSpaceDoesNotStartALine() {
        TextFrameTest.CheckAMovedSpaceDoesNotStartARow(true);
    }

    [Fact]
    public void AJustifiedLineWidensAMovedSpace() {
        TextFrameTest.CheckAJustifiedRowWidensAMovedSpace(true);
    }

    [Fact]
    public void ALinkEndsBeforeTheSpaceAfterIt() {
        TextFrameTest.CheckALinkEndsBeforeTheSpaceAfterIt(true);
    }
}
}   // End of namespace PDFjet.NET

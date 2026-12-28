/*
 * TextFrameTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Text.RegularExpressions;
using Xunit;

namespace PDFjet.NET {
[Collection("Timing")]
public class TextFrameTest {
    // Draws two paragraphs of one line and returns how far below the first the second starts.
    private static float ParagraphDistance() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        TextFrame frame = new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f);
        frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
        return second.GetY1() - first.GetY1();
    }

    [Fact]
    public void GetTextBottomIsTheBottomOfTheTextInAFrameWithAHeight() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        TextFrame frame = new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f)
                .SetHeight(500f);
        TestSupport.AssertNear(0f, frame.GetTextBottom(), TestSupport.DELTA);  // before DrawOn
        float[] xy = frame.DrawOn(page);
        TestSupport.AssertNear(510f, xy[1], TestSupport.DELTA);                // the frame's bottom
        TestSupport.AssertNear(second.GetY2(), frame.GetTextBottom(), TestSupport.DELTA);
        Assert.True(frame.GetTextBottom() < 100f);

        // With no height, DrawOn returns the bottom of the text too.
        Paragraph third = new Paragraph(new TextLine(font, "three"));
        frame = new TextFrame(new List<Paragraph> {third}).SetLocation(10f, 200f).SetWidth(300f);
        xy = frame.DrawOn(page);
        TestSupport.AssertNear(xy[1], frame.GetTextBottom(), TestSupport.DELTA);
        TestSupport.AssertNear(third.GetY2(), frame.GetTextBottom(), TestSupport.DELTA);
    }

    // One empty line, one line of the grid, separates two paragraphs.
    [Fact]
    public void TheGapBetweenParagraphsIsOneLine() {
        float line = TestSupport.Helvetica(TestSupport.NewPDF()).GetBodyHeight();
        TestSupport.AssertNear(2f * line, ParagraphDistance(), TestSupport.DELTA);
    }

    // Asserts that the baseline is on the grid of the text of the font at its
    // size in a frame at the top.
    private static void AssertOnGrid(string name, Font font, float top, float baseline) {
        double step = font.GetBodyHeight(font.GetSize()) + font.GetLineGap(font.GetSize());
        double lines = ((double) baseline - (double) (top + font.GetAscent(font.GetSize()))) / step;
        Assert.True(Math.Abs(lines - Math.Round(lines)) <= 0.001 && lines >= -0.001,
                name + ": baseline " + baseline + " is " + lines + " lines of the grid below the first");
    }

    // Draws the frame and returns the baselines of its rows, and the deepest
    // descent of the text drawn on each.
    private static List<float[]> RowsOf(TextFrame frame, Page page) {
        List<float[]> rows = new List<float[]>();
        frame.SetListener((line, x, y, source) => {
            float descent = line.font.GetDescent(line.fontSize);
            if (rows.Count == 0 || rows[rows.Count - 1][0] != y) {
                rows.Add(new float[] {y, descent});
            }
            float[] row = rows[rows.Count - 1];
            row[1] = Math.Max(row[1], descent);
        });
        frame.DrawOn(page);
        return rows;
    }

    // The rows of a paragraph of mostly inline code are one line of its text
    // apart: the code, at 0.9 of the size, counts for the text, which sets the
    // grid. With the grid of the code every row of the larger text took two
    // lines (the review of 11 December 2026).
    [Fact]
    public void TheRowsOfMostlyCodeAreOneLineApart() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Font code = new Font(pdf, CoreFont.COURIER);
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(code, "TextFrame.setLineSpacing(float) and TextFrame.setLocation(float, float)")
                        .SetFontSize(10.8f))
                .Add(new TextLine(font, " are two of the setters"));
        TextFrame frame = new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(120f);
        List<float[]> rows = RowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        Assert.True(rows.Count >= 4, rows.Count + " rows");
        for (int i = 1; i < rows.Count; i++) {
            TestSupport.AssertNear(step, rows[i][0] - rows[i - 1][0], TestSupport.DELTA, "rows " + i);
        }
        TestSupport.AssertNear(10f + font.GetAscent(12f), rows[0][0], TestSupport.DELTA);
    }

    // A paragraph that starts with a long code span, longer than the text after
    // it, is one empty line below the one before (the review of 11 December
    // 2026: two).
    [Fact]
    public void AParagraphThatStartsWithLongCodeIsOneLineBelow() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Font code = new Font(pdf, CoreFont.COURIER);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph().Add(new TextLine(code, "someLongFunctionName()").SetFontSize(10.8f))
                .Add(new TextLine(font, " is it"));
        new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f)
                .DrawOn(new Page(pdf, Letter.PORTRAIT));
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        TestSupport.AssertNear(2f * step, second.GetTextY() - first.GetTextY(), TestSupport.DELTA);
        // The top of the paragraph is the top of its text, not of the code
        TestSupport.AssertNear(second.GetTextY() - font.GetAscent(12f), second.GetY1(), TestSupport.DELTA);
    }

    // At a line spacing below 1 one empty line of that spacing separates two
    // paragraphs: two lines of the grid, not three (the review of 11 December
    // 2026).
    [Fact]
    public void ALineSpacingBelowOneKeepsOneEmptyLine() {
        foreach (float spacing in new float[] {0.8f, 0.9f, 0.99f, 1f, 1.5f}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            TextFrame frame = new TextFrame(new List<Paragraph> {new Paragraph(new TextLine(font, "one")),
                    new Paragraph(new TextLine(font, "two"))}).SetLocation(10f, 10f).SetWidth(300f)
                    .SetLineSpacing(spacing);
            List<float[]> rows = RowsOf(frame, new Page(pdf, Letter.PORTRAIT));
            float step = (float) ((font.GetBodyHeight(12f) + font.GetLineGap(12f)) * spacing);
            TestSupport.AssertNear(2f * step, rows[1][0] - rows[0][0], TestSupport.DELTA, "spacing " + spacing);
        }
    }

    // A larger text that wraps takes the lines it needs on each row once: 20
    // point rows in a frame of 10 point text are two lines apart, not three
    // (the fuzz of 11 December 2026: the row was put on the grid twice).
    [Fact]
    public void ALargerTextThatWrapsTakesItsLinesOnce() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(font, Repeat("one two three four five ", 6)).SetFontSize(10f))
                .Add(new TextLine(font, "Big words wrap onto several rows here").SetFontSize(20f));
        TextFrame frame = new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(200f);
        List<float[]> rows = RowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        float step = font.GetBodyHeight(10f) + font.GetLineGap(10f);
        int last = rows.Count - 1;
        TestSupport.AssertNear(2f * step, rows[last][0] - rows[last - 1][0], TestSupport.DELTA);
    }

    // No row is drawn past the bottom of a frame of a height, also a row that a
    // larger text wraps onto, or that a joined word of a deeper descent goes
    // on (the fuzz of 11 December 2026: up to 172 points past it).
    [Fact]
    public void NoRowIsDrawnPastTheBottom() {
        for (float height = 40f; height <= 160f; height += 7f) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            Paragraph paragraph = new Paragraph()
                    .Add(new TextLine(font, Repeat("one two three four five ", 6)).SetFontSize(10f))
                    .Add(new TextLine(font, "Big words wrap onto several rows here and more").SetFontSize(20f));
            TextFrame frame = new TextFrame(new List<Paragraph> {paragraph}).SetWidth(200f).SetHeight(height);
            Page page = new Page(pdf, Letter.PORTRAIT);
            for (int i = 0; frame.HasMoreText() && i < 20; i++) {
                frame.SetLocation(10f, 10f);
                List<float[]> rows = RowsOf(frame, page);
                for (int r = 1; r < rows.Count; r++) {
                    float bottom = rows[r][0] + rows[r][1];
                    Assert.True(bottom <= 10f + height, "height " + height + ", row " + r + " ends at " + bottom);
                }
            }
        }
    }

    // The baselines of a long text in a frame of no height are on the grid to
    // the last: found from the number of the line, not added up row by row.
    [Fact]
    public void TheLinesOfALongTextAreOnTheGrid() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph(new TextLine(font, Repeat("word ", 20000)));
        TextFrame frame = new TextFrame(new List<Paragraph> {paragraph}).SetLocation(0f, 0f).SetWidth(30f);
        List<float[]> rows = RowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        for (int i = 0; i < rows.Count; i++) {
            float want = font.GetAscent(12f) + (float) ((float) i * step);
            Assert.True(want == rows[i][0], "row " + i + " at " + rows[i][0] + ", want " + want);
        }
    }

    // Text in Japanese that ends in spaces is drawn as it is without them: no
    // row of spaces after it (the fuzz of 11 December 2026).
    [Fact]
    public void JapaneseTextEndingInSpaces() {
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, TestSupport.Open("resources/fonts/world/IBMPlexSansJP/IBMPlexSansJP-Regular.otf"));
        List<string> drawn = new List<string>();
        foreach (string text in new string[] {"日本語のテキスト", "日本語のテキスト  ", "日本語の  テキスト"}) {
            TextFrame frame = new TextFrame(new List<Paragraph> {
                    new Paragraph(new TextLine(font, text).SetFontSize(10f))}).SetLocation(10f, 10f).SetWidth(22.5f);
            System.Text.StringBuilder pieces = new System.Text.StringBuilder();
            frame.SetListener((line, x, y, source) => pieces.Append(line.text).Append('|'));
            frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
            drawn.Add(pieces.ToString());
        }
        Assert.Equal(drawn[0], drawn[1]);
        Assert.Equal(drawn[0], drawn[2]);
    }

    private static string Repeat(string text, int count) {
        System.Text.StringBuilder buf = new System.Text.StringBuilder();
        for (int i = 0; i < count; i++) {
            buf.Append(text);
        }
        return buf.ToString();
    }

    // A paragraph that starts with smaller inline code is one empty line below
    // the one before, as any other: its row was placed for the code and
    // lowered a whole line of the grid for the text after it (11 December
    // 2026, Example_18's list).
    [Fact]
    public void AParagraphThatStartsWithCodeIsOneLineBelow() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Font code = new Font(pdf, CoreFont.COURIER);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph().Add(new TextLine(code, "code").SetFontSize(font.GetSize() * 0.9f))
                .Add(new TextLine(font, " and text"));
        new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f)
                .DrawOn(new Page(pdf, Letter.PORTRAIT));
        float line = font.GetBodyHeight(font.GetSize()) + font.GetLineGap(font.GetSize());
        TestSupport.AssertNear(2f * line, second.GetTextY() - first.GetTextY(), TestSupport.DELTA);
        AssertOnGrid("the second", font, 10f, second.GetTextY());
    }

    // A heading in a larger size takes whole lines of the grid of the main text,
    // and so the rows of two frames side by side line up, the first starting
    // with the heading, the second going on with the text (11 December 2026:
    // the columns of Example_17 did not line up).
    [Fact]
    public void TheLinesOfFramesSideBySideLineUp() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string text = "The rows of the text are on the grid of its lines, so that the columns line up. ";
        List<Paragraph> paragraphs = new List<Paragraph>();
        paragraphs.Add(new Paragraph(new TextLine(font, "Heading").SetFontSize(24f)));
        for (int i = 0; i < 6; i++) {
            System.Text.StringBuilder repeated = new System.Text.StringBuilder();
            for (int j = 0; j < i % 3 + 1; j++) {
                repeated.Append(text);
            }
            paragraphs.Add(new Paragraph(new TextLine(font, repeated.ToString())));
        }
        List<float> baselines = new List<float>();
        TextFrame frame = new TextFrame(paragraphs).SetWidth(150f).SetHeight(200f);
        frame.SetListener((line, x, y, source) => {
            if (baselines.Count == 0 || baselines[baselines.Count - 1] != y) {
                baselines.Add(y);
            }
        });
        Page page = new Page(pdf, Letter.PORTRAIT);
        foreach (float x in new float[] {10f, 200f}) {
            frame.SetLocation(x, 50f);
            frame.DrawOn(page);
        }
        Assert.True(baselines.Count >= 20 && frame.HasMoreText(), baselines.Count + " rows");
        for (int i = 0; i < baselines.Count; i++) {
            AssertOnGrid("row " + i, font, 50f, baselines[i]);
        }
        // The heading lower than the first line of the grid, as it is taller
        TestSupport.AssertNear(50f + font.GetAscent(font.GetSize()) + font.GetBodyHeight(font.GetSize())
                + font.GetLineGap(font.GetSize()), paragraphs[0].GetTextY(), TestSupport.DELTA);
    }

    // Draws one paragraph with the alignment in a frame 200 wide at x 10, and returns it.
    private static Paragraph DrawAligned(Alignment alignment, string text, float width = 200f) {
        PDF pdf = TestSupport.NewPDF();
        Paragraph paragraph = new Paragraph(new TextLine(TestSupport.Helvetica(pdf), text));
        paragraph.SetTextAlignment(alignment);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(width)
                .DrawOn(new Page(pdf, Letter.PORTRAIT));
        return paragraph;
    }

    // Draws one paragraph in a frame of the width at x 0, and returns how far down its text reaches.
    private static float TextHeight(string text, float width) {
        PDF pdf = TestSupport.NewPDF();
        Paragraph paragraph = new Paragraph(new TextLine(TestSupport.Helvetica(pdf), text));
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(0f, 10f).SetWidth(width)
                .DrawOn(new Page(pdf, Letter.PORTRAIT));
        return paragraph.GetY2() - paragraph.GetY1();
    }

    [Fact]
    public void ARowTakesTheWordsThatFitWithoutTheSpaceAfterThem() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        float oneRow = TextHeight("one two", 300f);
        float width = font.StringWidth("one ") + font.StringWidth("two");
        TestSupport.AssertNear(oneRow, TextHeight("one two", width), TestSupport.DELTA);
        Assert.True(TextHeight("one two", width - 0.1f) > oneRow, "two rows");
        // A word as wide as the frame is not broken.
        TestSupport.AssertNear(oneRow, TextHeight("Hello", font.StringWidth("Hello")), TestSupport.DELTA);
    }

    [Fact]
    public void ARightAlignedParagraphEndsAtTheRightEdge() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        Paragraph paragraph = DrawAligned(Alignment.RIGHT, "Hello");
        // The text ends at the right edge; the space after it is past the edge.
        TestSupport.AssertNear(210f - font.StringWidth("Hello"), paragraph.GetTextX(), TestSupport.DELTA);
        TestSupport.AssertNear(210f + font.StringWidth(" "), paragraph.GetX2(), TestSupport.DELTA);
    }

    [Fact]
    public void ACenteredParagraphHasTheSameSpaceOnBothSides() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        Paragraph paragraph = DrawAligned(Alignment.CENTER, "Hello");
        TestSupport.AssertNear(10f + (200f - font.StringWidth("Hello")) / 2f, paragraph.GetTextX(), TestSupport.DELTA);
    }

    [Fact]
    public void ALetterWiderThanTheFrameStartsAtItsLeftWhateverItsAlignment() {
        // Centered or right-aligned, it ran out to the left of the frame
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        // WW, a W a row in a frame 10 wide: each W wider than the frame
        Assert.True(font.StringWidth("W") > 10f, "the letter is wider than the frame");
        TestSupport.AssertNear(10f, DrawAligned(Alignment.CENTER, "WW", 10f).GetTextX(), TestSupport.DELTA);
        TestSupport.AssertNear(10f, DrawAligned(Alignment.RIGHT, "WW", 10f).GetTextX(), TestSupport.DELTA);
        // A lone W in a frame 5 wide: its row ended at once, and the end of
        // its text line went in an empty row after it, centered at 12.5
        TestSupport.AssertNear(10f, DrawAligned(Alignment.CENTER, "W", 5f).GetTextX(), TestSupport.DELTA);
        TestSupport.AssertNear(10f, DrawAligned(Alignment.RIGHT, "W", 5f).GetTextX(), TestSupport.DELTA);
    }

    [Fact]
    public void AJustifiedParagraphLeavesItsLastRowAsItIs() {
        string text = "one two three four five six seven eight nine ten eleven twelve thirteen";
        Paragraph left = DrawAligned(Alignment.LEFT, text);
        Paragraph justified = DrawAligned(Alignment.JUSTIFY, text);
        Assert.True(left.GetY2() - left.GetY1() > 20f, "more than one row");
        TestSupport.AssertNear(left.GetY2(), justified.GetY2(), TestSupport.DELTA);
        TestSupport.AssertNear(left.GetX2(), justified.GetX2(), TestSupport.DELTA);
    }
    [Fact]
    public void ParagraphsWithALabelAreAList() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        // The label of an item is drawn where the item begins, so that it
        // reads before the text of the item and not after all of the text.
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = TestSupport.Helvetica(pdf);
        List<Paragraph> paragraphs = new List<Paragraph>();
        string[] texts = {"alpha beta", "gamma delta"};
        for (int i = 0; i < texts.Length; i++) {
            paragraphs.Add(new Paragraph().Add(new TextLine(font, texts[i]))
                    .SetListLabel(new TextLine(font, (i + 1) + "."), 15f));
        }
        // A paragraph with no label ends the list.
        paragraphs.Add(new Paragraph().Add(new TextLine(font, "epsilon")));
        TextFrame frame = new TextFrame(paragraphs);
        frame.SetLocation(70f, 50f);
        frame.SetWidth(300f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        frame.DrawOn(page);
        string content = TestSupport.Latin1(page.GetContent());
        // The label of an item is drawn before the text of the item.
        Assert.True(content.IndexOf(TestSupport.Hex("1.")) < content.IndexOf(TestSupport.Hex("alpha")));
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, raw.Split(new string[] {"/S /L\n"}, StringSplitOptions.None).Length - 1);
        Assert.Equal(2, raw.Split(new string[] {"/S /LI\n"}, StringSplitOptions.None).Length - 1);
        Assert.Equal(2, raw.Split(new string[] {"/S /Lbl\n"}, StringSplitOptions.None).Length - 1);
        Assert.Equal(2, raw.Split(new string[] {"/S /LBody\n"}, StringSplitOptions.None).Length - 1);
    }

    // 200 paragraphs of a few lines each, the first word of each its number,
    // p000 to p199, which no other word begins with.
    private static TextFrame Novel(Font font) {
        List<String> paragraphs = new List<String>();
        for (int i = 0; i < 200; i++) {
            System.Text.StringBuilder text = new System.Text.StringBuilder("p" + i.ToString("000"));
            for (int j = 0; j < 30 + i % 17; j++) {
                text.Append(" word").Append(j);
            }
            paragraphs.Add(text.ToString());
        }
        return new TextFrame(font, paragraphs).SetLocation(72f, 72f).SetWidth(468f);
    }

    // The page each paragraph starts on, by its number.
    private static int[] PagesOf(List<Page> pages) {
        int[] pageOf = new int[200];
        Array.Fill(pageOf, -1);
        for (int p = 0; p < pages.Count; p++) {
            string content = TestSupport.Content(pages[p]);
            for (int i = 0; i < 200; i++) {
                if (content.Contains(TestSupport.Hex("p" + i.ToString("000")))) {
                    Assert.True(pageOf[i] == -1, "paragraph " + i + " starts on two pages");
                    pageOf[i] = p;
                }
            }
        }
        return pageOf;
    }

    [Fact]
    public void AFrameFlowsOntoAsManyPagesAsTheTextNeeds() {
        PDF pdf = TestSupport.NewPDF();
        TextFrame frame = Novel(TestSupport.Helvetica(pdf));
        List<Page> pages = new List<Page>();
        frame.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.True(pages.Count > 5, pages.Count + " pages");
        Assert.False(frame.HasMoreText());
        // Every paragraph is drawn once, in order, and every page has text.
        int[] pageOf = PagesOf(pages);
        for (int i = 0; i < 200; i++) {
            Assert.True(pageOf[i] >= 0, "paragraph " + i + " is not drawn");
            Assert.True(i == 0 || pageOf[i] >= pageOf[i - 1], "paragraph " + i + " is out of order");
        }
        Assert.Equal(pages.Count - 1, pageOf[199]);
        // The text keeps the margin of its location at the bottom too: no
        // baseline under 72 points from the bottom of the page.
        System.Text.RegularExpressions.Regex td = new System.Text.RegularExpressions.Regex("[-0-9.]+ ([-0-9.]+) Td\n");
        int baselines = 0;
        foreach (Page page in pages) {
            foreach (System.Text.RegularExpressions.Match m in td.Matches(TestSupport.Content(page))) {
                float y = float.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture);
                Assert.True(y >= 72f, "a baseline at y = " + m.Groups[1].Value);
                baselines++;
            }
        }
        Assert.True(baselines > 100, baselines + " baselines");
        // The frame has no height of its own, as before.
        Assert.Equal(0f, frame.GetHeight());
    }

    [Fact]
    public void AFrameWithAHeightHasItOnEveryPage() {
        PDF pdf = TestSupport.NewPDF();
        List<Page> tall = new List<Page>();
        Novel(TestSupport.Helvetica(pdf)).DrawOn(pdf, tall, Letter.PORTRAIT);
        TextFrame frame = Novel(TestSupport.Helvetica(pdf)).SetHeight(300f);
        List<Page> pages = new List<Page>();
        float[] xy = frame.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.True(pages.Count > tall.Count, pages.Count + " pages, not more than " + tall.Count);
        Assert.Equal(300f, frame.GetHeight());
        TestSupport.AssertXY(540f, 372f, xy);
        // An empty frame needs no page.
        List<Page> none = new List<Page>();
        TestSupport.AssertXY(10f, 20f, new TextFrame(new List<Paragraph>()).SetLocation(10f, 20f)
                .DrawOn(pdf, none, Letter.PORTRAIT));
        Assert.Empty(none);
    }

    // A paragraph of text lines in the font, each added with Add, or with
    // AddJoined when it starts with "+", which is not part of its text.
    internal static Paragraph JoinedParagraph(Font font, params string[] texts) {
        Paragraph paragraph = new Paragraph();
        foreach (string text in texts) {
            if (text.StartsWith("+", StringComparison.Ordinal)) {
                paragraph.AddJoined(new TextLine(font, text.Substring(1)));
            } else {
                paragraph.Add(new TextLine(font, text));
            }
        }
        return paragraph;
    }

    private static string DrawJoined(float width, Alignment? alignment, params string[] texts) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = JoinedParagraph(font, texts);
        if (alignment != null) {
            paragraph.SetTextAlignment(alignment.Value);
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(width).DrawOn(page);
        return TestSupport.Content(page);
    }

    [Fact]
    public void AJoinedTextLineHasNoSpaceBeforeIt() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoined(300f, null, "one", "+,", "two");
        float[] one = TestSupport.PositionOf(content, "one");
        float[] comma = TestSupport.PositionOf(content, ",");
        float[] two = TestSupport.PositionOf(content, "two");
        TestSupport.AssertNear(one[0] + font.StringWidth("one"), comma[0], TestSupport.DELTA, "comma x");
        TestSupport.AssertNear(comma[0] + font.StringWidth(", "), two[0], TestSupport.DELTA, "two x");
        TestSupport.AssertNear(one[1], two[1], TestSupport.DELTA, "two y");
    }

    [Fact]
    public void ARowDoesNotBreakInsideAJoinedWord() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        // "aaa bbb" fits in the row, and "aaa bbbccc" does not, so bbb goes on
        // the next row with the ccc joined to it.
        float width = font.StringWidth("aaa bbb") + 1f;
        string content = DrawJoined(width, null, "aaa bbb", "+ccc");
        float[] aaa = TestSupport.PositionOf(content, "aaa");
        float[] bbb = TestSupport.PositionOf(content, "bbb");
        float[] ccc = TestSupport.PositionOf(content, "ccc");
        Assert.True(bbb[1] < aaa[1], "bbb is on the second row");
        TestSupport.AssertNear(10f, bbb[0], TestSupport.DELTA, "bbb x");
        TestSupport.AssertNear(bbb[1], ccc[1], TestSupport.DELTA, "ccc y");
        TestSupport.AssertNear(bbb[0] + font.StringWidth("bbb"), ccc[0], TestSupport.DELTA, "ccc x");
    }

    [Fact]
    public void AJoinedWordWiderThanTheFrameBreaksWhereItIsJoined() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoined(font.StringWidth("abc") + 1f, null, "abc", "+def");
        float[] abc = TestSupport.PositionOf(content, "abc");
        float[] def = TestSupport.PositionOf(content, "def");
        Assert.True(def[1] < abc[1], "def is on the second row");
        TestSupport.AssertNear(10f, def[0], TestSupport.DELTA, "def x");
    }

    [Fact]
    public void ASpaceWhereTheyMeetKeepsJoinedTextLinesApart() {
        Assert.Equal(DrawJoined(300f, null, "one", "two"), DrawJoined(300f, null, "one", "+ two"));
        Assert.Equal(DrawJoined(300f, null, "one ", "two"), DrawJoined(300f, null, "one ", "+two"));
    }

    // A U+3000 IDEOGRAPHIC SPACE where two joined text lines of Korean, or of
    // Latin, meet keeps them apart, as a space does; and a joined text line of
    // only U+3000, which has no word, does not stop the frame.
    [Fact]
    public void AnIdeographicSpaceWhereTheyMeetKeepsJoinedTextLinesApart() {
        foreach (string[] words in new string[][] {new[] {"안녕", "세계"}, new[] {"one", "two"}}) {
            string apart = DrawJoined(300f, null, words[0], words[1]);
            Assert.Equal(apart, DrawJoined(300f, null, words[0] + "\u3000", "+" + words[1]));
            Assert.Equal(apart, DrawJoined(300f, null, words[0], "+\u3000" + words[1]));
        }
        DrawJoined(300f, null, "안녕", "+\u3000", "+세계");
    }

    [Fact]
    public void AJustifiedRowDrawsEachWordWithTheSpaceAfterIt() {
        string content = DrawJoined(200f, Alignment.JUSTIFY,
                "one two three four five six seven eight nine ten eleven twelve thirteen");
        // So that a screen reader and a text extractor see the word breaks;
        // the stretch of the row still places each word.
        Assert.Contains("<" + TestSupport.Hex("one ") + ">", content);
        Assert.Contains("<" + TestSupport.Hex("two ") + ">", content);
        // The last row is not justified, and is drawn whole, as before
        Assert.Contains("<" + TestSupport.Hex("eight nine ten eleven twelve thirteen"), content);
    }

    // A paragraph whose link keeps no space after it: Paragraph.SpaceMovesToNext
    // moves the space to the start of the text line after the link.
    private static string DrawLinked(float width, Alignment alignment) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph();
        paragraph.Add(new TextLine(font, "Please see"));
        paragraph.Add(new TextLine(font, "our website").SetURIAction("https://pdfjet.com"));
        paragraph.Add(new TextLine(font, "for more details about the library and what it does."));
        paragraph.SetTextAlignment(alignment);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(width).DrawOn(page);
        return TestSupport.Content(page);
    }

    [Fact]
    public void TheSpaceAfterALinkIsDrawn() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        // In a justified row the space moved to the next text line is drawn
        // after the link; and when the word after the link starts the next row,
        // the row ends with it, justified or not.
        float onOneRow = font.StringWidth("Please see our website for more details") + 5f;
        float rowEndsAtLink = font.StringWidth("Please see our website") + 5f;
        Assert.Contains(TestSupport.Hex("website "), DrawLinked(onOneRow, Alignment.JUSTIFY));
        Assert.Contains(TestSupport.Hex("website "), DrawLinked(rowEndsAtLink, Alignment.JUSTIFY));
        Assert.Contains(TestSupport.Hex("website "), DrawLinked(rowEndsAtLink, Alignment.LEFT));
        // A row not justified draws the space at the start of the next text line
        Assert.Contains("<" + TestSupport.Hex(" for"), DrawLinked(onOneRow, Alignment.LEFT));
    }

    [Fact]
    public void AJustifiedRowDoesNotWidenAJoin() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoined(200f, Alignment.JUSTIFY,
                "one two three", "+,", "four five six seven eight nine ten eleven twelve");
        float[] three = TestSupport.PositionOf(content, "three");
        float[] comma = TestSupport.PositionOf(content, ",");
        float[] four = TestSupport.PositionOf(content, "four");
        TestSupport.AssertNear(three[1], four[1], TestSupport.DELTA, "four y");
        TestSupport.AssertNear(three[0] + font.StringWidth("three"), comma[0], TestSupport.DELTA, "comma x");
        // The spaces are widened: four is further than one space after the comma.
        Assert.True(four[0] > comma[0] + font.StringWidth(", ") + 1f, "the row is justified");
    }

    // Two text lines, the first in Courier, whose space is wide, and the second
    // in Helvetica, or the other way round when courierFirst is false.
    private static string DrawMixed(float width, Alignment? alignment, bool courierFirst,
            string first, string second, bool column) {
        PDF pdf = TestSupport.NewPDF();
        Font courier = new Font(pdf, CoreFont.COURIER);
        Font helvetica = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(courierFirst ? courier : helvetica, first))
                .Add(new TextLine(courierFirst ? helvetica : courier, second));
        if (alignment != null) {
            paragraph.SetTextAlignment(alignment.Value);
        }
        Page page = new Page(pdf, Letter.PORTRAIT);
        if (column) {
            TextColumn textColumn = new TextColumn();
            textColumn.SetWidth(width);
            textColumn.SetTextAlignment(alignment ?? Alignment.LEFT);
            textColumn.AddParagraph(paragraph);
            textColumn.SetLocation(10f, 10f);
            textColumn.DrawOn(page);
        } else {
            new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(width).DrawOn(page);
        }
        return TestSupport.Content(page);
    }

    internal static void CheckTheNarrowerSpaceIsUsed(bool column) {
        Font courier = new Font(TestSupport.NewPDF(), CoreFont.COURIER);
        Font helvetica = TestSupport.Helvetica(TestSupport.NewPDF());
        // Code, then text: the space is Helvetica's, at the start of the text.
        string content = DrawMixed(300f, null, true, "x", "and more", column);
        float[] x = TestSupport.PositionOf(content, "x");
        Assert.True(content.Contains("<" + TestSupport.Hex("x") + ">"), "x has no space after it");
        TestSupport.AssertNear(x[0] + courier.StringWidth("x"), TestSupport.PositionOf(content, " and")[0],
                TestSupport.DELTA, "and x");
        // Text, then code: the space is still Helvetica's, after the text.
        content = DrawMixed(300f, null, false, "use", "x", column);
        TestSupport.AssertNear(TestSupport.PositionOf(content, "use")[0] + helvetica.StringWidth("use "),
                TestSupport.PositionOf(content, "x")[0], TestSupport.DELTA, "x x");
    }

    internal static void CheckAMovedSpaceDoesNotStartARow(bool column) {
        Font courier = new Font(TestSupport.NewPDF(), CoreFont.COURIER);
        string content = DrawMixed(courier.StringWidth("aaa") + 5f, null, true, "aaa", "bbb", column);
        float[] aaa = TestSupport.PositionOf(content, "aaa");
        float[] bbb = TestSupport.PositionOf(content, "bbb");
        Assert.True(bbb[1] < aaa[1], "bbb is on the second row");
        TestSupport.AssertNear(10f, bbb[0], TestSupport.DELTA, "bbb x");
        Assert.True(!content.Contains("<" + TestSupport.Hex(" bbb")), "bbb has no space before it");
    }

    internal static void CheckAJustifiedRowWidensAMovedSpace(bool column) {
        Font courier = new Font(TestSupport.NewPDF(), CoreFont.COURIER);
        Font helvetica = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawMixed(150f, Alignment.JUSTIFY, true, "x",
                "one two three four five six seven eight nine ten eleven twelve", column);
        float[] x = TestSupport.PositionOf(content, "x");
        float[] one = TestSupport.PositionOf(content, column ? " one" : "one");
        float[] two = TestSupport.PositionOf(content, "two");
        // Where one and two start; a text column draws the space before one with it.
        float oneStart = column ? one[0] + helvetica.StringWidth(" ") : one[0];
        TestSupport.AssertNear(x[1], one[1], TestSupport.DELTA, "one y");
        // The space before one, which Courier's text line left to it, is as
        // wide as the space after it: both are widened alike.
        float before = oneStart - (x[0] + courier.StringWidth("x"));
        float after = two[0] - (oneStart + helvetica.StringWidth("one"));
        Assert.True(before > helvetica.StringWidth(" ") + 0.1f, "the row is justified");
        TestSupport.AssertNear(after, before, TestSupport.DELTA, "space before one");
    }

    [Fact]
    public void TheSpaceBetweenTwoTextLinesIsTheNarrowerOfTheirSpaces() {
        CheckTheNarrowerSpaceIsUsed(false);
    }

    [Fact]
    public void AMovedSpaceDoesNotStartARow() {
        CheckAMovedSpaceDoesNotStartARow(false);
    }

    [Fact]
    public void AJustifiedRowWidensAMovedSpace() {
        CheckAJustifiedRowWidensAMovedSpace(false);
    }

    internal static void CheckALinkEndsBeforeTheSpaceAfterIt(bool column) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(font, "see the link").SetURIAction("https://pdfjet.com").SetUnderline(true))
                .Add(new TextLine(font, "after it"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        if (column) {
            TextColumn textColumn = new TextColumn();
            textColumn.SetWidth(300f);
            textColumn.AddParagraph(paragraph);
            textColumn.SetLocation(10f, 10f);
            textColumn.DrawOn(page);
        } else {
            new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(300f).DrawOn(page);
        }
        string content = TestSupport.Content(page);
        // The underlined text ends at the word, and the space is the text's after it.
        Assert.True(content.Contains(TestSupport.Hex("link") + ">"), content);
        Assert.True(content.Contains("<" + TestSupport.Hex(" after")), content);
    }

    [Fact]
    public void ALinkEndsBeforeTheSpaceAfterIt() {
        CheckALinkEndsBeforeTheSpaceAfterIt(false);
    }

    // A link that ends a paragraph has the space that every word has after it:
    // its underline stopped one space after the word (14 October 2026).
    [Fact]
    public void TheUnderlineOfTheLastWordStopsAtTheWord() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(font, "Tell the"))
                .Add(new TextLine(font, "users").SetURIAction("https://pdfjet.com").SetUnderline(true));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(300f).DrawOn(page);
        String content = TestSupport.Content(page);
        Match line = Regex.Match(content, "([0-9.]+) [0-9.]+ m\n([0-9.]+) [0-9.]+ l");
        Assert.True(line.Success, "no underline:\n" + content);
        float x1 = float.Parse(line.Groups[1].Value, CultureInfo.InvariantCulture);
        float x2 = float.Parse(line.Groups[2].Value, CultureInfo.InvariantCulture);
        TestSupport.AssertNear(font.StringWidth("users"), x2 - x1, TestSupport.DELTA, "the underline");
    }

    // Every text line is one word joined to the word before it, so the width
    // of the words joined to a word was measured over and over. Four times as
    // many lines take about four times the time, not sixteen; the two times
    // are measured in the same run, the shortest of three each, so that a
    // busy computer slows both (a limit of 3 s failed under a fuzzer's load,
    // 9 October 2026). At most twelve times: a limit of ten failed at 10.4 on
    // a slow runner of the CI (29 October 2026), and measuring over and over
    // again would take sixteen.
    [Fact]
    public void ManyJoinedTextLinesAreMeasuredInLinearTime() {
        TimeSpan small = JoinedLinesTime(5000);
        TimeSpan large = JoinedLinesTime(20000);
        Assert.True(large.Ticks <= 12 * small.Ticks, "20000 joined lines took "
                + large.TotalMilliseconds + " ms, and 5000 " + small.TotalMilliseconds + " ms");
    }

    private static TimeSpan JoinedLinesTime(int count) {
        TimeSpan shortest = TimeSpan.MaxValue;
        for (int run = 0; run < 3; run++) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            Paragraph paragraph = new Paragraph(new TextLine(font, "word"));
            for (int i = 0; i < count; i++) {
                paragraph.AddJoined(new TextLine(font, "x"));
            }
            Page page = new Page(pdf, Letter.PORTRAIT);
            Stopwatch watch = Stopwatch.StartNew();
            new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(300f).DrawOn(page);
            if (watch.Elapsed < shortest) {
                shortest = watch.Elapsed;
            }
        }
        return shortest;
    }

    // A word wider than the frame is cut between its characters as TextBlock
    // cuts one: never before a Thai vowel that stays with the letter before
    // it, nor after one written before its letter. TextFrame cut after any
    // code point and drew a row "าษาไ" (review of 11 October 2026, #14).
    [Fact]
    public void CutsAWordWhereTextBlockDoes() {
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, TestSupport.RepoPath("fonts/IBMPlexSansThai/IBMPlexSansThai-Regular.otf"));
        font.SetSize(12f);
        String word = "ภาษาไทยภาษาไทยภาษาไทย";
        TextLine textLine = new TextLine(font, word);
        for (float w = 1f; w <= 120f; w++) {
            TextFrame tf = new TextFrame(new List<Paragraph>()).SetWidth(w);
            String rest = word;
            while (rest.Length > 0) {
                String head = tf.HeadThatFits(textLine, rest);
                int last = char.ConvertToUtf32(head, head.Length - (char.IsLowSurrogate(head[head.Length - 1])
                        ? 2 : 1));
                Assert.False(TextBlock.IsLeadingVowel(last) && head.Length < rest.Length,
                        "width " + w + ": \"" + head + "\" ends on a vowel written before its letter");
                rest = rest.Substring(head.Length);
                Assert.False(rest.Length > 0 && TextBlock.StaysWithPrevious(char.ConvertToUtf32(rest, 0)),
                        "width " + w + ": \"" + rest
                        + "\" starts a row on a vowel that stays with the letter before it");
            }
        }
    }

    // A word too wide for the frame breaks at a soft hyphen, the row ending
    // with a hyphen, and no soft hyphen is drawn (review of 11 October 2026,
    // #21).
    [Fact]
    public void BreaksAWordAtASoftHyphen() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        string content = DrawJoined(TextBlockTest.SoftHyphenWidth(font), null, TextBlockTest.SoftHyphenWord);
        Assert.True(content.Contains(TestSupport.Hex("Donaudampf-"), StringComparison.Ordinal),
                "no row of Donaudampf-: " + content);
        foreach (System.Text.RegularExpressions.Match match in
                System.Text.RegularExpressions.Regex.Matches(content, "<([0-9A-F]+)>")) {
            string hex = match.Groups[1].Value;
            for (int i = 0; i + 2 <= hex.Length; i += 2) {
                Assert.False(hex.Substring(i, 2) == "AD", "a soft hyphen is drawn: " + content);
            }
        }
    }

    // Returns the rows of text that a core font drew on the page, one text line
    // each, in the order they were drawn: the baseline of each, from the top
    // of the page, and its text.
    private static List<(float y, string text)> RowsOf(Page page) {
        List<(float y, string text)> rows = new List<(float y, string text)>();
        foreach (Match m in Regex.Matches(TestSupport.Content(page),
                "([0-9.]+) ([0-9.]+) Td\n\\[<([0-9A-F]*)>\\] TJ")) {
            System.Text.StringBuilder text = new System.Text.StringBuilder();
            string hex = m.Groups[3].Value;
            for (int i = 0; i + 2 <= hex.Length; i += 2) {
                text.Append((char) Convert.ToInt32(hex.Substring(i, 2), 16));
            }
            rows.Add((page.GetHeight() - float.Parse(m.Groups[2].Value, CultureInfo.InvariantCulture),
                    text.ToString()));
        }
        return rows;
    }

    // A frame that breaks inside a text line ends below the last row it drew
    // of it: GetTextBottom gave the bottom of the last whole text line, here
    // the top of the frame, as if nothing were drawn (the review of 28 October
    // 2026).
    [Fact]
    public void GetTextBottomIsTheBottomOfTheLastRowWhenTheFrameBreaksInsideATextLine() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<string> words = new List<string>();
        for (int i = 1; i <= 400; i++) {
            words.Add(i.ToString(CultureInfo.InvariantCulture));
        }
        TextFrame frame = new TextFrame(font, new List<string> {string.Join(" ", words)}).SetWidth(200f).SetHeight(
                100f);
        float descent = font.GetDescent(font.GetSize());
        int next = 1;   // The number of the word the frame draws next
        foreach (float y in new float[] {100f, 300f}) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            frame.SetLocation(10f, y).DrawOn(page);
            List<(float y, string text)> rows = RowsOf(page);
            Assert.True(rows.Count >= 2, "at " + y + ": " + rows.Count + " rows");
            // The frame goes on with the word after the last one it drew.
            Assert.Equal(next.ToString(CultureInfo.InvariantCulture), rows[0].text.Trim().Split(' ')[0]);
            (float y, string text) last = rows[rows.Count - 1];
            TestSupport.AssertNear(last.y + descent, frame.GetTextBottom(), TestSupport.DELTA,
                    "the bottom of the last row");
            Assert.True(frame.GetTextBottom() > y + 90f && frame.GetTextBottom() <= y + 100f,
                    "at " + y + ": the text of the frame ends at " + frame.GetTextBottom());
            string[] lastWords = last.text.Trim().Split(' ');
            next = int.Parse(lastWords[lastWords.Length - 1], CultureInfo.InvariantCulture) + 1;
        }
    }

    // A font that kerns a space with the letters beside it, as Source Serif 4
    // does T, V, W and Y, made a justified row too wide: it was measured whole,
    // with the kerning, and its words placed one by one, without it, so the
    // rows ended past the right edge (the review of 28 October 2026).
    [Fact]
    public void AJustifiedRowInAKernedFontEndsAtTheRightEdge() {
        PDF pdf = TestSupport.NewPDF();
        Font font = KerningTest.KernedFont(pdf, "tests/fonts/SourceSerif4-Regular.ttf", true);
        font.SetSize(14f);
        string text = "A Vote Was Taken Yesterday To Vary The Way We Work, and To Try It Today: "
                + "We Vote, You Wait, They Vary It, We Try Again, Today, Tomorrow, Yesterday.";
        Paragraph paragraph = new Paragraph().Add(new TextLine(font, text)).SetTextAlignment(Alignment.JUSTIFY);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(40f, 40f).SetWidth(300f).DrawOn(page);
        // Each word of a justified row is drawn at a location of its own, and
        // the last row whole, at one: the last location of a row is its last
        // word's.
        string[] words = text.Split(' ');
        MatchCollection locations = Regex.Matches(TestSupport.Content(page), "([0-9.]+) ([0-9.]+) Td");
        int rows = 0;
        for (int i = 0; i < locations.Count - 1; i++) {
            if (locations[i + 1].Groups[2].Value != locations[i].Groups[2].Value) {
                float x = float.Parse(locations[i].Groups[1].Value, CultureInfo.InvariantCulture);
                TestSupport.AssertNear(340f, x + font.StringWidth(14f, words[i]), TestSupport.DELTA,
                        "the end of the row of " + words[i]);
                rows++;
            }
        }
        Assert.True(rows >= 2, rows + " justified rows");
    }

    // A text line wrapped into rows keeps its destination, in a TextFrame and
    // a TextColumn, and the destination is where the text line starts: a link
    // to it failed the document (the review of 30 October 2026).
    [Fact]
    public void AWrappedTextLineKeepsItsDestination() {
        foreach (bool column in new bool[] {false, true}) {
            System.IO.MemoryStream stream = new System.IO.MemoryStream();
            PDF pdf = new PDF(stream);
            Font font = TestSupport.Helvetica(pdf);
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextLine(font, "Go").SetGoToAction("there").SetLocation(50f, 50f).DrawOn(page);
            TextLine line = new TextLine(font, "one two three four five six seven").SetDestination("there");
            Paragraph paragraph = new Paragraph().Add(line);
            if (column) {
                TextColumn textColumn = new TextColumn();
                textColumn.SetWidth(60f);
                textColumn.SetLocation(100f, 200f);
                textColumn.AddParagraph(paragraph);
                textColumn.DrawOn(page);
            } else {
                new TextFrame(new List<Paragraph> {paragraph}).SetLocation(100f, 200f).SetWidth(60f).DrawOn(page);
            }
            pdf.Complete();
            string file = TestSupport.Latin1(stream.ToArray());
            Assert.Equal(1, file.Split("/Dest [").Length - 1);
            // The first row, a font size above its baseline, and not the last
            float y = page.GetHeight() - (paragraph.GetTextY() - font.GetSize());
            Match match = Regex.Match(file, "/XYZ 0 ([0-9.]+) 0\\]");
            Assert.True(match.Success);
            TestSupport.AssertNear(y, float.Parse(match.Groups[1].Value, CultureInfo.InvariantCulture), 0.1f);
        }
    }

    [Fact]
    public void ADestinationNameUsedTwiceGoesToTheFirst() {
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Go").SetGoToAction("x").SetLocation(50f, 50f).DrawOn(page);
        new TextLine(font, "first").SetDestination("x").SetLocation(50f, 100f + font.GetSize()).DrawOn(page);
        new TextLine(font, "second").SetDestination("x").SetLocation(50f, 200f + font.GetSize()).DrawOn(page);
        pdf.Complete();
        Assert.Contains("/XYZ 0 692 0]", TestSupport.Latin1(stream.ToArray()));
    }

    // A word broken into thousands of rows, with a text line joined to it,
    // looked through the whole word for each row: quadratic time.
    [Fact]
    public void ALongWordJoinedToTheNextIsDrawnInLinearTime() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        const int letters = 80000;
        Markup markup = new Markup(font, font, font, font, font);
        var paragraphs = new Dictionary<int, Paragraph> {
            {letters, markup.Paragraph("**" + new String('x', letters) + "**y")},
            {8*letters, markup.Paragraph("**" + new String('x', 8*letters) + "**y")},
        };
        TestSupport.AssertLinearTime(letters, n => {
            new TextFrame(new List<Paragraph> {paragraphs[n]}).SetLocation(10f, 10f).SetWidth(300f).DrawOn(null);
        });
    }

    // Each frame drawn copied the words left of the text line.
    [Fact]
    public void ManyFramesOfOneTextLineAreDrawnInLinearTime() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        const int words = 100000;
        String text = new System.Text.StringBuilder().Insert(0, "word ", 8*words).ToString();
        TestSupport.AssertLinearTime(words, n => {
            TextLine line = new TextLine(font, text.Substring(0, 5*n));
            TextFrame frame = new TextFrame(new List<Paragraph> {new Paragraph().Add(line)})
                    .SetLocation(10f, 10f).SetWidth(300f).SetHeight(60f);
            while (frame.HasMoreText()) {
                frame.DrawOn(new Page(pdf, Letter.PORTRAIT, false));
            }
        });
    }

    // Measured, the text is kept for the frame that draws it.
    [Fact]
    public void MeasuringInsideATextLineKeepsItsWords() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        String text = new System.Text.StringBuilder().Insert(0, "alpha ", 40).ToString().Trim();
        TextFrame frame = new TextFrame(new List<Paragraph> {new Paragraph().Add(new TextLine(font, text))})
                .SetLocation(10f, 10f).SetWidth(100f).SetHeight(40f);
        frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
        frame.DrawOn(null);
        Page second = new Page(pdf, Letter.PORTRAIT);
        frame.DrawOn(second);
        Assert.Contains(TestSupport.Hex("alpha"), TestSupport.Content(second));
    }

    // A row is below the row before it, or the top of the frame, by its tallest
    // text: a 48 point word after 12 point text rose out of the frame. It is
    // lowered to the line of the grid that leaves it room.
    [Fact]
    public void ALargerWordLowersItsRow() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph().Add(new TextLine(font, "a").SetFontSize(12f))
                .Add(new TextLine(font, "B").SetFontSize(48f));
        TextFrame frame = new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 100f).SetWidth(300f);
        frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        float lines = (float) Math.Ceiling((font.GetAscent(48f) - font.GetAscent(12f)) / step);
        float want = 100f + font.GetAscent(12f) + lines * step;
        Assert.True(paragraph.GetTextY() >= 100f + font.GetAscent(48f));
        TestSupport.AssertNear(want, paragraph.GetTextY(), 0.01f);
        TestSupport.AssertNear(want + font.GetDescent(48f), paragraph.GetY2(), 0.01f);
        TestSupport.AssertNear(want + font.GetDescent(48f), frame.GetTextBottom(), 0.01f);
        // Words of one size in two fonts stay on the baseline of the first
        Font mono = new Font(pdf, CoreFont.COURIER);
        Paragraph even = new Paragraph().Add(new TextLine(font, "a")).Add(new TextLine(mono, "b"));
        new TextFrame(new List<Paragraph> {even}).SetLocation(10f, 100f).SetWidth(300f).DrawOn(new Page(pdf,
                Letter.PORTRAIT));
        Assert.Equal(100f + font.GetAscent(font.GetSize()), even.GetTextY());
    }

    // Rows of text with smaller code in it are evenly apart wherever the code
    // falls: a row that started with code was lowered for the text after it,
    // and one after a row that ended in code was closer, spaced by the code's
    // height (the CHANGELOG through md2pdf, 4 November 2026). A row is spaced
    // by the tallest text of the row before it.
    [Fact]
    public void RowsWithSmallerCodeAreEvenlyApart() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Font code = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph();
        for (int i = 0; i < 8; i++) {
            paragraph.Add(new TextLine(font, "words of text here").SetFontSize(12f));
            paragraph.Add(new TextLine(code, "code").SetFontSize(10.8f));
        }
        Regex td = new Regex("[-0-9.]+ ([-0-9.]+) Td\n");
        foreach (float width in new float[] {60f, 75f, 90f, 120f}) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 100f).SetWidth(width).DrawOn(page);
            List<double> rows = new List<double>();
            foreach (Match m in td.Matches(TestSupport.Content(page))) {
                double y = double.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture);
                if (rows.Count == 0 || rows[rows.Count - 1] != y) {
                    rows.Add(y);
                }
            }
            Assert.True(rows.Count >= 4, "width " + width + ": " + rows.Count + " rows");
            double want = font.GetBodyHeight(12f) + font.GetLineGap(12f);
            for (int i = 1; i < rows.Count; i++) {
                double gap = rows[i - 1] - rows[i];
                Assert.True(Math.Abs(gap - want) <= 0.02,
                        "width " + width + ": rows " + (i - 1) + " and " + i + " " + gap + " apart, want " + want);
            }
        }
    }

    // A larger word makes its own row taller, not the rows after it: its row
    // and the row after it are whole lines of the grid apart, the rows after
    // that one line (6 December 2026: a 24 pt word in 11 pt text left an empty
    // line's room under its row).
    [Fact]
    public void ALargerWordMakesOnlyItsOwnRowTaller() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Font big = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph();
        paragraph.Add(new TextLine(font, "Some words of text before the ").SetFontSize(11f));
        paragraph.Add(new TextLine(big, "BIG").SetFontSize(24f));
        paragraph.Add(new TextLine(font, " word, and many more words after it, so that the paragraph wraps"
                + " into several rows of text in a narrow frame.").SetFontSize(11f));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 100f).SetWidth(160f).DrawOn(page);
        List<double> rows = new List<double>();
        foreach (Match m in new Regex("[-0-9.]+ ([-0-9.]+) Td\n").Matches(TestSupport.Content(page))) {
            double y = double.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture);
            if (rows.Count == 0 || rows[rows.Count - 1] != y) {
                rows.Add(y);
            }
        }
        Assert.True(rows.Count >= 5, rows.Count + " rows");
        double advance = font.GetBodyHeight(11f) + font.GetLineGap(11f);
        // The word on the second row: that row lowered for it by whole lines of
        // the grid, the third under it by whole lines, the rest one line apart
        double lowered = (rows[0] - rows[1]) / advance;
        Assert.True(lowered > 1.99 && Math.Abs(lowered - Math.Round(lowered)) < 0.002, "lowered " + lowered);
        double under = (rows[1] - rows[2]) / advance;
        Assert.True(under > 0.99 && Math.Abs(under - Math.Round(under)) < 0.002, "under " + under);
        for (int i = 3; i < rows.Count; i++) {
            double gap = rows[i - 1] - rows[i];
            Assert.True(Math.Abs(gap - advance) <= 0.02, "rows " + (i - 1) + " and " + i + " " + gap + " apart");
        }
    }

    // A word a little taller than the main text, in a font of less descent
    // (Times 11 among Courier 11): the rows after it no closer than the main
    // text's advance (6 December 2026, a word in Gentium among Domitian).
    [Fact]
    public void AWordALittleTallerDoesNotBringTheNextRowCloser() {
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, CoreFont.COURIER);
        Font word = new Font(pdf, CoreFont.TIMES_ROMAN);
        Assert.True(word.GetAscent(11f) > font.GetAscent(11f)
                && word.GetBodyHeight(11f) + word.GetLineGap(11f) > font.GetBodyHeight(11f) + font.GetLineGap(11f)
                && word.GetBodyHeight(11f) + word.GetLineGap(11f) - word.GetAscent(11f)
                        < font.GetBodyHeight(11f) + font.GetLineGap(11f) - font.GetAscent(11f),
                "the fonts no longer make the case");
        Paragraph paragraph = new Paragraph();
        paragraph.Add(new TextLine(word, "Word").SetFontSize(11f));
        paragraph.Add(new TextLine(font, " and many more words after it, so that the paragraph wraps into"
                + " several rows.").SetFontSize(11f));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 100f).SetWidth(200f).DrawOn(page);
        List<double> rows = new List<double>();
        foreach (Match m in new Regex("[-0-9.]+ ([-0-9.]+) Td\n").Matches(TestSupport.Content(page))) {
            double y = double.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture);
            if (rows.Count == 0 || rows[rows.Count - 1] != y) {
                rows.Add(y);
            }
        }
        Assert.True(rows.Count >= 3, rows.Count + " rows");
        double advance = font.GetBodyHeight(11f) + font.GetLineGap(11f);
        for (int i = 1; i < rows.Count; i++) {
            double gap = rows[i - 1] - rows[i];
            Assert.True(Math.Abs(gap - advance) <= 0.02, "rows " + (i - 1) + " and " + i + " " + gap
                    + " apart, want " + advance);
        }
    }

    // The alternate description of a text line in a paragraph, of a tagged
    // document, is of one Span among the words, however many rows it wraps into.
    [Fact]
    public void ATextLineInATaggedParagraphKeepsItsDescription() {
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        Font font = TestSupport.PlexSans(pdf);
        Paragraph paragraph = new Paragraph().Add(new TextLine(font, "Before"))
                .Add(new TextLine(font, "H2O is a very long formula").SetAltDescription("Water"))
                .Add(new TextLine(font, "after"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {paragraph}).SetLocation(10f, 10f).SetWidth(60f).DrawOn(page);
        Assert.True(TestSupport.Content(page).Split("/Span <</MCID").Length - 1 >= 2);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, raw.Split("/S /Span").Length - 1);
        Assert.Equal(1, raw.Split("/Alt ").Length - 1);
    }

    // Spaces in code are as they are written: `a  b` was a b.
    [Fact]
    public void CodeKeepsItsSpaces() {
        Assert.Equal(new List<String> {"a ", "b"}, TextFrame.SplitKeepingSpaces("a  b"));
        Assert.Equal(new List<String> {"a  ", "b"}, TextFrame.SplitKeepingSpaces("a   b"));
        Assert.Equal(new List<String> {" a", "b "}, TextFrame.SplitKeepingSpaces(" a b  "));
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextFrame(new List<Paragraph> {new Markup(font, font, font, font, font).Paragraph("x `a  b` y z  w")})
                .SetLocation(10f, 10f).SetWidth(300f).DrawOn(page);
        String content = TestSupport.Content(page);
        Assert.Contains(TestSupport.Hex("a  b "), content);
        Assert.Contains(TestSupport.Hex("y z w"), content);
    }

    [Fact]
    public void AnEmptyParagraphStartsWithNothing() {
        Assert.False(new Paragraph().StartsWith("a"));
        Assert.False(new Paragraph().StartsWith(""));
    }

    // A larger word lowers its row: when that takes the row past the height of
    // the frame, the word stays for the next frame, and the row is drawn without it.
    [Fact]
    public void ALargerWordThatLowersARowOutOfTheFrameStaysForTheNextFrame() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        font.SetSize(10f);
        Font big = TestSupport.Helvetica(pdf);
        big.SetSize(40f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<Paragraph> Paragraphs(params TextLine[] words) {
            Paragraph second = new Paragraph();
            foreach (TextLine word in words) {
                second.Add(word);
            }
            return new List<Paragraph> {new Paragraph().Add(new TextLine(font, "one")), second};
        }
        List<Paragraph> sized = Paragraphs(new TextLine(font, "two"));
        TextFrame measured = new TextFrame(sized);
        measured.SetWidth(300f);
        measured.SetLocation(10f, 10f);
        measured.DrawOn(page);
        float height = sized[1].GetY2() - 10f + 1f;

        TextFrame frame = new TextFrame(Paragraphs(new TextLine(font, "two"), new TextLine(big, "BIG")));
        frame.SetWidth(300f);
        frame.SetLocation(10f, 10f);
        frame.SetHeight(height);
        frame.DrawOn(page);
        Assert.True(frame.GetTextBottom() <= 10f + height, "the text ends at " + frame.GetTextBottom());
        Assert.True(frame.HasMoreText());
        frame.SetLocation(10f, 100f);
        frame.SetHeight(100f);
        frame.DrawOn(page);
        Assert.False(frame.HasMoreText());
    }

    // The matrix of SVG text keeps a small scale: hundredths made 0.075 come out
    // as 0.08, and 0.004 as nothing.
    [Fact]
    public void SVGTextKeepsTheScaleOfItsMatrix() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.DrawSVGText(TestSupport.Helvetica(pdf), 10f, new List<SVGTextPiece> {
            new SVGTextPiece("a", new float[] {0.075f, 0f, 0f, 0.004f, 1.5f, 2f})}, 0);
        Assert.Contains("0.075 0 0 0.004 1.5 2 Tm", System.Text.Encoding.Latin1.GetString(page.GetContent()));
    }

    // The size of SVG text keeps a small value: 0.125 came out as 0.13, and 0.004 as nothing.
    [Fact]
    public void SVGTextKeepsItsFontSize() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.DrawSVGText(TestSupport.Helvetica(pdf), 0.125f, new List<SVGTextPiece> {
            new SVGTextPiece("a", new float[] {1f, 0f, 0f, 1f, 0f, 0f})}, 0);
        Assert.Contains(" 0.125 Tf", System.Text.Encoding.Latin1.GetString(page.GetContent()));
    }

    // The baselines of the rows a frame draws, as its listener is told them
    private static List<float> Baselines(float? lineSpacing) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph text = new Paragraph(new TextLine(font, "one two three four five six seven eight nine ten"));
        TextFrame frame = new TextFrame(new List<Paragraph> {text}).SetLocation(10f, 10f).SetWidth(60f);
        if (lineSpacing != null) {
            frame.SetLineSpacing(lineSpacing.Value);
        }
        List<float> ys = new List<float>();
        frame.SetListener((line, x, y, source) => {
            if (ys.Count == 0 || ys[ys.Count - 1] != y) {
                ys.Add(y);
            }
        });
        frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
        return ys;
    }

    [Fact]
    public void LineSpacingOfOneIsTheLayoutAsItWas() {
        List<float> before = Baselines(null);
        Assert.True(before.Count >= 3, "rows: " + before.Count);
        Assert.Equal(before, Baselines(1f));
        Assert.Equal(before, Baselines(float.NaN));
    }

    // The line spacing spaces the rows, and the empty line between two
    // paragraphs is one line of the same spacing.
    [Fact]
    public void LineSpacingSpacesTheRowsAndTheEmptyLine() {
        List<float> one = Baselines(null);
        List<float> two = Baselines(2f);
        TestSupport.AssertNear(2f * (one[1] - one[0]), two[1] - two[0], TestSupport.DELTA);
        List<float> most = Baselines(10f);
        TestSupport.AssertNear(3f * (one[1] - one[0]), most[1] - most[0], TestSupport.DELTA);  // at most 3
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f).SetLineSpacing(2f)
                .DrawOn(new Page(pdf, Letter.PORTRAIT));
        TestSupport.AssertNear(2f * (two[1] - two[0]), second.GetY1() - first.GetY1(), TestSupport.DELTA);
    }

    [Fact]
    public void TheListenerIsToldOfEachPieceDrawnWithItsSourceAndNotOfMeasuring() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        TextLine plain = new TextLine(font, "Some words, ");
        TextLine bold = new TextLine(font, "then more words");
        Paragraph text = new Paragraph(plain);
        text.Add(bold);
        TextFrame frame = new TextFrame(new List<Paragraph> {text}).SetLocation(10f, 10f).SetWidth(70f);
        Dictionary<TextLine, string> drawn = new Dictionary<TextLine, string>();
        List<float> xs = new List<float>();
        frame.SetListener((line, x, y, source) => {
            drawn[source] = (drawn.ContainsKey(source) ? drawn[source] : "") + line.GetText();
            xs.Add(x);
        });
        frame.DrawOn(null);
        Assert.Empty(drawn);
        frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
        Assert.Equal("Somewords,", drawn[plain].Replace(" ", ""));
        Assert.Equal("thenmorewords", drawn[bold].Replace(" ", ""));
        TestSupport.AssertNear(10f, xs[0], TestSupport.DELTA);
    }

    // The pieces a frame of the width at x 10 tells its listener of, and
    // their baselines
    private static List<string> Pieces(PDF pdf, List<Paragraph> paragraphs, float width, float lineSpacing,
            List<float> ys) {
        TextFrame frame = new TextFrame(paragraphs).SetLocation(10f, 10f).SetWidth(width)
                .SetLineSpacing(lineSpacing);
        List<string> texts = new List<string>();
        frame.SetListener((line, x, y, source) => {
            texts.Add(line.GetText());
            ys.Add(y);
        });
        frame.DrawOn(new Page(pdf, Letter.PORTRAIT));
        return texts;
    }

    // The empty rows of <br><br> are as far apart as the rows of text, with
    // the line spacing too.
    [Fact]
    public void LineSpacingSpacesTheEmptyRowsOfLineBreaks() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Markup markup = new Markup(font, font, font, font, font);
        foreach (float spacing in new float[] {1f, 2f}) {
            List<float> ys = new List<float>();
            List<string> texts = Pieces(pdf, new List<Paragraph> {markup.Paragraph("one<br><br>two<br>three")},
                    300f, spacing, ys);
            Assert.True(ys.Count == 3, string.Join("|", texts));
            TestSupport.AssertNear(2f * (ys[2] - ys[1]), ys[1] - ys[0], TestSupport.DELTA,
                    "one to two at spacing " + spacing);
        }
    }

    // A word joined to a letter wider than the frame was drawn whole on the
    // letter's row, far past the right edge: room was kept for it, though it
    // was never measured. It goes on the next row, broken as it needs.
    [Fact]
    public void AWordJoinedToALetterWiderThanTheFrameIsBrokenOnTheNextRows() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        foreach (string first in new string[] {"W", "i"}) {
            Paragraph paragraph = new Paragraph(new TextLine(font, first)).AddJoined(new TextLine(font, "ords next"));
            List<string> texts = Pieces(pdf, new List<Paragraph> {paragraph}, 5f, 1f, new List<float>());
            foreach (string text in texts) {
                Assert.True(new StringInfo(text.Trim()).LengthInTextElements <= 1,
                        first + ": a piece of more than one letter in a frame 5 wide: " + string.Join("|", texts));
            }
        }
    }

    // A text line whose first word goes on the next row leaves an empty part
    // at the end of the row, which draws nothing, and the listener is not
    // told of it.
    [Fact]
    public void TheListenerIsNotToldOfAnEmptyPiece() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph paragraph = new Paragraph(new TextLine(font, "Some words "));
        paragraph.Add(new TextLine(font, "boldly here"));
        List<string> texts = Pieces(pdf, new List<Paragraph> {paragraph},
                font.StringWidth(font.GetSize(), "Some words") + 1f, 1f, new List<float>());
        Assert.DoesNotContain("", texts);
        Assert.Equal("Somewordsboldlyhere", string.Join("", texts).Replace(" ", ""));
    }

    // A letter with more combining marks than a row is measured in at once,
    // and wider than the frame, is drawn whole, with every mark, on a row of
    // its own.
    [Fact]
    public void ALetterWithManyMarksWiderThanTheFrameKeepsThemAll() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string letter = "W" + new string('\u0301', 300);
        List<string> texts = Pieces(pdf, new List<Paragraph> {new Paragraph(new TextLine(font, letter + " end"))},
                5f, 1f, new List<float>());
        Assert.Equal(letter + " ", texts[0]);
        Assert.Equal(letter + " end ", string.Join("", texts));
    }

    // Skip goes past what fits as DrawOn(page) does, drawing nothing: the
    // next DrawOn goes on from the same place (5 December 2026, for columns
    // balanced).
    [Fact]
    public void SkipGoesOnAsDrawOnDoes() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string words = string.Concat(System.Linq.Enumerable.Repeat(
                "Words of a column, a line of them, and more words after. ", 12));
        TextFrame Of(string text, float width, float height) {
            TextFrame frame = new TextFrame(new List<Paragraph> {
                new Paragraph(new TextLine(font, text)), new Paragraph(new TextLine(font, text))});
            frame.SetLocation(10f, 10f);
            frame.SetWidth(width);
            frame.SetHeight(height);
            return frame;
        }
        TextFrame drawn = Of(words, 150f, 80f);
        TextFrame skipped = Of(words, 150f, 80f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        int columns = 0;
        while (drawn.HasMoreText()) {
            float[] a = drawn.DrawOn(page);
            float[] b = skipped.Skip();
            Assert.Equal(a[1], b[1], 3);
            Assert.Equal(drawn.GetTextBottom(), skipped.GetTextBottom(), 3);
            Assert.Equal(drawn.HasMoreText(), skipped.HasMoreText());
            columns++;
        }
        Assert.True(columns > 3, "the text in " + columns + " columns");
        // Measuring keeps the place; skipping does not
        TextFrame measured = Of("one two three", 300f, 100f);
        measured.DrawOn(null);
        Assert.True(measured.HasMoreText());
        measured.Skip();
        Assert.False(measured.HasMoreText());
    }

    // Draws a paragraph of 10 pt text, one of the size, and one of 10 pt text
    // again, each one line, and returns their baselines.
    private static float[] ThreeRows(float size, float? gap) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string text = "The text of the paragraph, longer than the name";
        Paragraph name = new Paragraph(new TextLine(font, "Name").SetFontSize(size));
        TextFrame frame = new TextFrame(new List<Paragraph> {
                new Paragraph(new TextLine(font, text).SetFontSize(10f)), name,
                new Paragraph(new TextLine(font, text).SetFontSize(10f))}).SetLocation(10f, 10f).SetWidth(400f);
        if (gap.HasValue) {
            frame.SetParagraphGap(gap.Value);
        }
        List<float[]> rows = RowsOf(frame, new Page(pdf, Letter.PORTRAIT));
        Assert.Equal(3, rows.Count);
        return new float[] {rows[0][0], rows[1][0], rows[2][0]};
    }

    // A paragraph a little larger than the text, a name of 13 points among
    // paragraphs of 10, is on the next line but one, as a paragraph of the
    // text is: the empty lines above and below it take what it rises above the
    // text and reaches below it. Each such paragraph took two lines more, so a
    // notice of eight names ran past the bottom of the page (the benchmark of
    // 12 December 2026).
    [Fact]
    public void ASlightlyLargerParagraphTakesNoMoreLines() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        float step = font.GetBodyHeight(10f) + font.GetLineGap(10f);
        float[] rows = ThreeRows(13f, null);
        TestSupport.AssertNear(2f * step, rows[1] - rows[0], TestSupport.DELTA);
        TestSupport.AssertNear(2f * step, rows[2] - rows[1], TestSupport.DELTA);
    }

    // A heading much larger than the text still goes lower by whole lines, for
    // what it rises above the text past half the empty line, the rows on the
    // grid; the text after it is on the next line but one, the empty line
    // taking the little it reaches below the text.
    [Fact]
    public void AMuchLargerParagraphTakesWholeLines() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        float step = font.GetBodyHeight(10f) + font.GetLineGap(10f);
        float[] rows = ThreeRows(30f, null);
        TestSupport.AssertNear(4f * step, rows[1] - rows[0], TestSupport.DELTA);
        TestSupport.AssertNear(2f * step, rows[2] - rows[1], TestSupport.DELTA);
    }

    // SetParagraphGap sets the space from the bottom of the text of a
    // paragraph to the top of the text of the next, off the grid.
    [Fact]
    public void SetParagraphGapIsTheSpaceBetweenTheParagraphs() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph first = new Paragraph(new TextLine(font, "one"));
        Paragraph second = new Paragraph(new TextLine(font, "two"));
        new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f)
                .SetParagraphGap(6f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        TestSupport.AssertNear(6f, second.GetY1() - first.GetY2(), TestSupport.DELTA);

        // A larger paragraph goes lower by as much as it rises above the
        // text, not by whole lines
        float[] rows = ThreeRows(13f, 6f);
        float rise = font.GetAscent(13f) - font.GetAscent(10f);
        float deeper = font.GetDescent(13f) - font.GetDescent(10f);
        float apart = font.GetDescent(10f) + 6f + font.GetAscent(10f);
        TestSupport.AssertNear(apart + rise, rows[1] - rows[0], TestSupport.DELTA);
        TestSupport.AssertNear(apart + deeper, rows[2] - rows[1], TestSupport.DELTA);

        // A negative gap is taken as 0
        new TextFrame(new List<Paragraph> {first, second}).SetLocation(10f, 10f).SetWidth(300f)
                .SetParagraphGap(-5f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        TestSupport.AssertNear(0f, second.GetY1() - first.GetY2(), TestSupport.DELTA);
    }

    // With SetParagraphGap, the gap is from the text of the paragraphs, in
    // any font and size: a paragraph in a font taller or deeper than the main
    // text's, or smaller, is as far from its neighbors as the gap. It was
    // measured from the main text's ascent and descent, so a deeper font
    // overlapped the next paragraph at a gap of 0, and smaller text was
    // further away (the review of 12 December 2026).
    [Fact]
    public void SetParagraphGapIsFromTheTextInAnyFontAndSize() {
        PDF pdf = TestSupport.NewPDF();
        Font helvetica = TestSupport.Helvetica(pdf);
        Font plex = new Font(pdf, TestSupport.Open("resources/fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Font mono = new Font(pdf, TestSupport.Open("resources/fonts/CascadiaMono/CascadiaMono-Regular.otf"));
        String text = "The main text of the frame, in Helvetica at 10 points, the most of its characters. ";
        foreach (float gap in new float[] {0f, 6f}) {
            List<Paragraph> paragraphs = new List<Paragraph> {
                GapParagraph(helvetica, 10f, text + text + text), GapParagraph(plex, 10f, "Plex at 10"),
                GapParagraph(helvetica, 8f, "Helvetica at 8"), GapParagraph(mono, 10f, "Cascadia Mono at 10"),
                GapParagraph(plex, 7f, "Plex at 7"), GapParagraph(helvetica, 10f, text)};
            new TextFrame(paragraphs).SetLocation(10f, 10f).SetWidth(300f).SetParagraphGap(gap)
                    .DrawOn(new Page(pdf, Letter.PORTRAIT));
            for (int i = 1; i < paragraphs.Count; i++) {
                TestSupport.AssertNear(gap, paragraphs[i].GetY1() - paragraphs[i - 1].GetY2(), TestSupport.DELTA);
            }
        }
    }

    private static Paragraph GapParagraph(Font font, float size, String text) {
        TextLine line = new TextLine(font, text);
        line.SetFontSize(size);
        return new Paragraph(line);
    }
}
}

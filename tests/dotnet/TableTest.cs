/*
 * TableTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;
using Xunit;

namespace PDFjet.NET {
public sealed class TableTest : IDisposable {
    private readonly TestSupport.TempDir tempDir = new TestSupport.TempDir();

    public void Dispose() {
        tempDir.Dispose();
    }

    private static List<List<Cell>> Rows(Font font, int count, int columns) {
        List<List<Cell>> data = new List<List<Cell>>();
        for (int r = 0; r < count; r++) {
            List<Cell> row = new List<Cell>();
            for (int c = 0; c < columns; c++) {
                row.Add(new Cell(font, columns == 1 ? "row" + r : "r" + r + "c" + c));
            }
            data.Add(row);
        }
        return data;
    }

    [Fact]
    public void SetTextAlignmentIsBigTablesNameForSetTextAlignmentInColumn() {
        PDF pdf = TestSupport.NewPDF();
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 4, 3), 1);
        table.SetTextAlignment(1, Alignment.RIGHT);
        for (int r = 0; r < 4; r++) {
            Assert.Equal(Alignment.LEFT, table.GetRow(r)[0].GetTextAlignment());
            Assert.Equal(Alignment.RIGHT, table.GetRow(r)[1].GetTextAlignment());
        }
    }

    [Fact]
    public void MeasuringAndDrawingReturnTheSameCorner() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Table table = new Table().SetTableData(Rows(font, 5, 3), 1).SetLocation(20f, 20f);
        TestSupport.AssertXY(245f, 109.36f, table.DrawOn((Page) null));
        TestSupport.AssertXY(245f, 109.36f, table.DrawOn(new Page(pdf, Letter.PORTRAIT)));
    }

    [Fact]
    public void MeasuringFirstStillDrawsEveryRowOnThePage() {
        PDF pdf = TestSupport.NewPDF();
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 60, 1), 1).SetLocation(20f, 20f);
        table.DrawOn((Page) null);
        Page page = new Page(pdf, Letter.PORTRAIT);
        table.DrawOn(page);
        string content = TestSupport.Content(page);
        Assert.Contains(TestSupport.Hex("row0"), content);
        Assert.Contains(TestSupport.Hex("row1"), content);
        Assert.Equal(42, table.GetRowsRendered());
    }

    [Fact]
    public void HeaderRowsRepeatOnEveryPage() {
        PDF pdf = TestSupport.NewPDF();
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 60, 1), 1).SetLocation(20f, 20f);
        List<Page> pages = new List<Page>();
        TestSupport.AssertXY(95f, 341.696f, table.DrawOn(pdf, pages, Letter.PORTRAIT));
        Assert.Equal(2, pages.Count);
        string first = TestSupport.Content(pages[0]);
        string second = TestSupport.Content(pages[1]);
        Assert.True(first.Contains(TestSupport.Hex("row0")) && second.Contains(TestSupport.Hex("row0")), "header");
        Assert.True(first.Contains(TestSupport.Hex("row1")) && !second.Contains(TestSupport.Hex("row1")), "row1");
        Assert.True(!first.Contains(TestSupport.Hex("row59")) && second.Contains(TestSupport.Hex("row59")), "row59");
    }

    [Fact]
    public void TheFileConstructorReadsQuotedFields() {
        string file = tempDir.Write("quoted.csv", Encoding.UTF8.GetBytes(
                "\"Name\",\"Note\",\"Amount\"\n"
                + "\"Smith, John\",\"said \"\"hi\"\"\",\"1,200\"\n"
                + "Plain,,7\n"));
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        Table table = new Table(font, font, file);
        Assert.Equal(3, table.GetRow(0).Count);
        Assert.Equal("Name", table.GetCellAt(0, 0).GetText());
        Assert.Equal("Smith, John", table.GetCellAt(1, 0).GetText());
        Assert.Equal("said \"hi\"", table.GetCellAt(1, 1).GetText());
        Assert.Equal("1,200", table.GetCellAt(1, 2).GetText());
        Assert.Equal(3, table.GetRow(2).Count);
        Assert.Equal("Plain", table.GetCellAt(2, 0).GetText());
        Assert.Equal("", table.GetCellAt(2, 1).GetText());
        Assert.Equal("7", table.GetCellAt(2, 2).GetText());
    }

    // A row taller than the page is refused, rather than asked a new page for
    // forever, and no longer drawn off the page (issue #4).
    [Fact]
    public void ARowTallerThanThePageIsRefusedRatherThanAskedForForever() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            text.Append("word").Append(i).Append(' ');
        }
        List<List<Cell>> data = new List<List<Cell>>();
        data.Add(new List<Cell> { new Cell(font, "header") });
        Cell tall = new Cell(font);
        tall.SetTextBlock(new TextBlock(font, text.ToString())).SetWidth(70f);
        data.Add(new List<Cell> { tall });
        Table table = new Table().SetTableData(data, 1).SetLocation(50f, 50f).SetBottomMargin(20f);
        Assert.True(tall.GetHeight(66f) > 792f);      // taller than a Letter page
        List<Page> pages = new List<Page>();
        // Asked for pages forever before.
        Assert.Throws<InvalidOperationException>(() => table.DrawOn(pdf, pages, Letter.PORTRAIT));
        Assert.Single(pages);
        Assert.Equal(-1, table.GetRowsRendered());
        Assert.Contains("cannot be split across pages",
                Assert.Throws<InvalidOperationException>(() => pdf.Complete()).Message);
    }

    // A cell drawn whole, as a TextBlock is, that is taller than a page ran off
    // the page with no error, and what did not fit was lost (issue #4, 15 October
    // 2026): it fails, and the same text in a text cell goes on over the pages.
    private static void DrawThreeRows(PDF pdf, float y, float bodySize) {
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> {new Cell(font, "header")},
            new List<Cell> {new Cell(font, "x").SetFontSize(bodySize)},
            new List<Cell> {new Cell(font, "footer")}
        };
        Table table = new Table().SetTableData(data, 1).SetNumberOfFooterRows(1);
        table.SetLocation(50f, y);
        table.SetBottomMargin(20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        pdf.AddPages(pages);
    }

    // Header and footer rows that run off the page were lost with no error: a
    // page total was drawn at 781.9 to 799.7 of 792 (the review of 30 October
    // 2026, E3). They fail as a row of the body does, and rows that only reach
    // into the bottom margin are drawn, as those of the body are.
    [Fact]
    public void HeaderAndFooterRowsThatRunOffThePageFail() {
        InvalidOperationException e = Assert.Throws<InvalidOperationException>(
                () => DrawThreeRows(TestSupport.NewPDF(), 780f, 12f));
        Assert.Contains("The header rows of the table", e.Message);
        e = Assert.Throws<InvalidOperationException>(() => DrawThreeRows(TestSupport.NewPDF(), 50f, 610f));
        Assert.Contains("The footer rows of the table", e.Message);
        PDF pdf = TestSupport.NewPDF();
        DrawThreeRows(pdf, 30f, 610f);
        pdf.Complete();
    }

    [Fact]
    public void ACellTallerThanAPageThatCannotBeSplitFails() {
        StringBuilder words = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            words.Append("word").Append(i).Append(' ');
        }

        PDF pdf = TestSupport.NewPDF();
        List<Page> pages = new List<Page>();
        Table table = TallCellTable(pdf, words.ToString(), true);
        InvalidOperationException e = Assert.Throws<InvalidOperationException>(
                () => table.DrawOn(pdf, pages, Letter.PORTRAIT));
        Assert.Contains("The row at index 1 of the table", e.Message);
        pdf.AddPages(pages);
        Assert.Single(pages);    // the one the row would have been drawn on
        string message = Assert.Throws<InvalidOperationException>(() => pdf.Complete()).Message;
        Assert.Contains("cannot be split across pages", message);
        Assert.Contains("The row at index 1 of the table", message);

        pdf = TestSupport.NewPDF();
        pages = new List<Page>();
        TallCellTable(pdf, words.ToString(), false).DrawOn(pdf, pages, Letter.PORTRAIT);
        pdf.AddPages(pages);
        Assert.Equal(6, pages.Count);    // the text cell is split across pages
        pdf.Complete();
    }

    private static Table TallCellTable(PDF pdf, string words, bool textBlock) {
        Font font = TestSupport.PlexSans(pdf);
        Cell cell = new Cell(font, words);
        if (textBlock) {
            cell = new Cell(font, "");
            cell.SetTextBlock(new TextBlock(font, words));
        }
        cell.SetWidth(70f);
        List<List<Cell>> data = new List<List<Cell>>();
        data.Add(new List<Cell> { new Cell(font, "header") });
        data.Add(new List<Cell> { cell });
        return new Table().SetTableData(data, 1).SetLocation(50f, 50f).SetBottomMargin(20f);
    }

    [Fact]
    public void AHeaderTallerThanHalfThePageIsDrawnOnTheFirstPageAlone() {
        // Repeated, a header that fills most of a page leaves a line or two of
        // the body to each page: a Markdown table of 20 rows ran to 553 pages
        // (found by fuzzing, 8 October 2026). It is drawn once, as TH cells,
        // and the body has the whole of the next pages.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 30; i++) {
            text.Append("word").Append(i).Append(' ');
        }
        Cell header = new Cell(font);
        header.SetTextBlock(new TextBlock(font, text.ToString())).SetWidth(70f);
        List<List<Cell>> data = new List<List<Cell>>();
        data.Add(new List<Cell> { header });
        data.AddRange(Rows(font, 60, 1));
        Table table = new Table().SetTableData(data, 1).SetLocation(50f, 50f).SetBottomMargin(20f);
        float h = header.GetHeight(66f);
        Assert.True(h > (792f - 20f - 50f) / 2f && h < 792f - 20f - 50f, "header height " + h);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Equal(-1, table.GetRowsRendered());
        // About 17 rows under the header, 42 on the next page and the last one
        // on the third; repeated, the header left 17 to every page, 4 pages.
        Assert.Equal(3, pages.Count);
        for (int i = 0; i < pages.Count; i++) {
            Assert.Equal(i == 0, TestSupport.Content(pages[i]).Contains(TestSupport.Hex("word0")));
        }
        Assert.Contains(TestSupport.Hex("row59"), TestSupport.Content(pages[pages.Count - 1]));
    }

    [Fact]
    public void TheFileConstructorDropsAByteOrderMarkAndPadsShortRows() {
        string file = tempDir.Write("table.txt", Encoding.UTF8.GetBytes("﻿a|b|c\n1||\n2\n"));
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        Table table = new Table(font, font, file);
        Assert.Equal("a", table.GetCellAt(0, 0).GetText());
        Assert.Equal("c", table.GetCellAt(0, 2).GetText());
        Assert.Equal(3, table.GetRow(1).Count);
        Assert.Equal("1", table.GetCellAt(1, 0).GetText());
        Assert.Equal("", table.GetCellAt(1, 2).GetText());
        Assert.Equal(3, table.GetRow(2).Count);
        Assert.Equal("", table.GetCellAt(2, 2).GetText());
        Assert.Equal(3, table.GetColumn(0).Count);
    }

    [Fact]
    public void TheFileConstructorReadsLineBreaksInQuotedFieldsAsSpaces() {
        string file = tempDir.Write("breaks.csv", Encoding.UTF8.GetBytes(
                "Name,Address\r\n"
                + "\"Smith, John\",\"12 Main St\r\nApt 4\"\r\n"
                + "Plain,\"one\n\ntwo\"\n"));
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        Table table = new Table(font, font, file);
        Assert.Equal("12 Main St Apt 4", table.GetCellAt(1, 1).GetText());
        Assert.Equal("Plain", table.GetCellAt(2, 0).GetText());
        Assert.Equal("one  two", table.GetCellAt(2, 1).GetText());
        Assert.Equal(3, table.GetColumn(0).Count);
    }

    [Fact]
    public void GetCellAtGetRowAndGetColumnAgree() {
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(TestSupport.NewPDF()), 4, 3), 1);
        Assert.Same(table.GetCellAt(2, 1), table.GetRow(2)[1]);
        Assert.Same(table.GetCellAt(2, 1), table.GetColumn(1)[2]);
        Assert.Equal("r2c1", table.GetCellAt(2, 1).GetText());
    }

    [Fact]
    public void RightAlignNumbersRightAlignsOnlyNumbers() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        List<List<Cell>> data = new List<List<Cell>>();
        foreach (string text in new[] {"header", "-1.5e3", "12a", "+7", "3."}) {
            data.Add(new List<Cell> {new Cell(font, text)});
        }
        Table table = new Table().SetTableData(data, 1).RightAlignNumbers();
        Assert.Equal(Alignment.RIGHT, table.GetCellAt(1, 0).GetTextAlignment());
        Assert.Equal(Alignment.LEFT, table.GetCellAt(2, 0).GetTextAlignment());
        Assert.Equal(Alignment.RIGHT, table.GetCellAt(3, 0).GetTextAlignment());
        Assert.Equal(Alignment.RIGHT, table.GetCellAt(4, 0).GetTextAlignment());
        Assert.NotEqual(Alignment.RIGHT, table.GetCellAt(0, 0).GetTextAlignment());
    }

    [Fact]
    public void AnEmptyTableHasNoWidth() {
        Assert.Equal(0f, new Table().GetWidth());
    }

    [Fact]
    public void AnEmptyTableDrawsNothing() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        TestSupport.AssertXY(20f, 30f, new Table().SetLocation(20f, 30f).DrawOn(page));
        TestSupport.AssertXY(20f, 30f, new Table().SetLocation(20f, 30f).DrawOn((Page) null));
        List<Page> pages = new List<Page>();
        TestSupport.AssertXY(20f, 30f, new Table().SetLocation(20f, 30f).DrawOn(pdf, pages, Letter.PORTRAIT));
        Assert.Empty(pages);
        Table empty = new Table().SetTableData(new List<List<Cell>>(), 1);
        empty.AutoAdjustColumnWidths().RightAlignNumbers();
        TestSupport.AssertXY(0f, 0f, empty.DrawOn(page));
        Assert.Equal("", TestSupport.Content(page));
    }

    [Fact]
    public void MoreHeaderRowsThanRowsDrawsTheRows() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        float[] expected = new Table().SetTableData(Rows(font, 2, 1), 1).SetLocation(20f, 20f).DrawOn((Page) null);
        float[] xy = new Table().SetTableData(Rows(font, 2, 1), 5).SetLocation(20f, 20f).DrawOn(new Page(pdf,
                Letter.PORTRAIT));
        TestSupport.AssertXY(expected[0], expected[1], xy);
    }

    // The number of times the text is in the string.
    private static int Count(string str, string text) {
        return str.Split(new string[] {text}, StringSplitOptions.None).Length - 1;
    }

    [Fact]
    public void ATableInAPDFUADocumentIsTaggedAsATable() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = new List<List<Cell>>();
        data.Add(new List<Cell> {new Cell(font, "Name"), new Cell(font, "Notes")});
        data.Add(new List<Cell> {new Cell(font, "a"),
                new Cell(font, "a note long enough to wrap to four lines")});
        Cell spanned = new Cell(font, "spanned").SetColSpan(2);
        data.Add(new List<Cell> {spanned, new Cell(font, "")});
        Cell underlined = new Cell(font, "b");
        underlined.SetUnderline(true);
        data.Add(new List<Cell> {underlined, new Cell(font, "c")});
        new Table().SetTableData(data, 1).SetLocation(20f, 20f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, Count(raw, "/S /Table\n"));
        // The lines of the wrapped note are one row and one cell.
        Assert.Equal(4, Count(raw, "/S /TR\n"));
        Assert.Equal(2, Count(raw, "/S /TH\n"));
        Assert.Equal(5, Count(raw, "/S /TD\n"));
        Assert.Equal(2, Count(raw, "/A <</O /Table /Scope /Column>>"));
        Assert.Equal(1, Count(raw, "/A <</O /Table /ColSpan 2>>"));
        // The note is one cell of four lines, as a screen reader reads it,
        // not four paragraphs (the review of PDFjet Forms, 5 October 2026)
        Assert.Single(System.Text.RegularExpressions.Regex.Matches(raw,
                "/S /TD\n[^\n]*\n/K \\[\\d+ \\d+ \\d+ \\d+\\]"));
        // The text of a cell, and not the underline, is the marked content of the
        // cell itself, as in a BigTable: no P in a cell (7 December 2026).
        Assert.Equal(0, Count(raw, "/S /P\n"));
    }

    [Fact]
    public void TheLinkedMarkerOfAWrappedCellIsAFigure() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        // The lines of a wrapped cell are one paragraph, and a figure drawn in
        // it, as its linked marker, was made part of the paragraph, losing its
        // element and its description (the review of 9 October 2026).
        foreach (string text in new string[] {"short", "a note long enough to wrap to four lines"}) {
            System.IO.MemoryStream stream = new System.IO.MemoryStream();
            PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
            pdf.objectStreamsOff = true; // Its elements read in its bytes
            Font font = TestSupport.Helvetica(pdf);
            Cell marked = new Cell(font, text);
            marked.SetMarker(new Point(0f, 0f).SetURIAction("https://pdfjet.com").SetAltDescription("PDFjet"),
                    Alignment.LEFT);
            List<List<Cell>> data = new List<List<Cell>>();
            data.Add(new List<Cell> {new Cell(font, "Name"), new Cell(font, "Notes")});
            data.Add(new List<Cell> {new Cell(font, "a"), marked});
            data.Add(new List<Cell> {new Cell(font, "b"),
                    new Cell(font, "a note long enough to wrap to four lines")});
            new Table().SetTableData(data, 1).SetLocation(20f, 20f).DrawOn(new Page(pdf, Letter.PORTRAIT));
            pdf.Complete();
            string raw = TestSupport.Latin1(stream.ToArray());
            Assert.True(Count(raw, "/S /Figure\n") == 1, text + ": /S /Figure");
            Assert.True(Count(raw, "/S /Link\n") == 1, text + ": /S /Link");
        }
    }

    [Fact]
    public void TheHeaderRowsOnTheNextPagesAreArtifacts() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 60, 2), 1).SetLocation(20f, 20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Equal(2, pages.Count);
        string content = TestSupport.Content(pages[1]);
        Assert.StartsWith("/Artifact BMC\n", content);
        int end = content.IndexOf("EMC\n", StringComparison.Ordinal);
        Assert.True(content.IndexOf(TestSupport.Hex("r0c1"), StringComparison.Ordinal) < end);
        Assert.True(content.IndexOf("BDC", StringComparison.Ordinal) > end);
        foreach (Page page in pages) {
            pdf.AddPage(page);
        }
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, Count(raw, "/S /Table\n"));
        Assert.Equal(60, Count(raw, "/S /TR\n"));
        Assert.Equal(2, Count(raw, "/S /TH\n"));
        Assert.Equal(118, Count(raw, "/S /TD\n"));
    }

    [Fact]
    public void ATableIsNotTaggedInADocumentThatIsNotPDFUA() {
        PDF pdf = new PDF(new System.IO.MemoryStream());
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 60, 2), 1).SetLocation(20f, 20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        string content = TestSupport.Content(pages[1]);
        Assert.False(content.Contains("BMC") || content.Contains("BDC") || content.Contains("EMC"), content);
    }

    [Fact]
    public void ATableWithAPageLeftOutOfTheDocumentStillHasAStructureTree() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.SetTitle("Title");
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 60, 2), 1).SetLocation(20f, 20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        pdf.AddPage(pages[1]);  // The page with the Table element is left out.
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.DoesNotContain("/P 0 0 R", raw);
        Assert.False(raw.Contains("/K [0 0 R") || raw.Contains(" 0 0 R ]"));
    }
    // The y coordinates of the horizontal rules the page draws, top to bottom.
    private static List<float> Rules(Page page) {
        SortedSet<float> ys = new SortedSet<float>();
        foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(TestSupport.Content(page),
                        "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")) {
            float y1 = float.Parse(m.Groups[2].Value, System.Globalization.CultureInfo.InvariantCulture);
            float y2 = float.Parse(m.Groups[4].Value, System.Globalization.CultureInfo.InvariantCulture);
            if (Math.Abs(y1 - y2) < 0.01f) {
                ys.Add(y1);
            }
        }
        List<float> list = new List<float>(ys);
        list.Reverse();
        return list;
    }

    // The lines of the page at the rule at y, each as "x1 x2".
    private static List<string> LinesAt(Page page, float y) {
        List<string> lines = new List<string>();
        foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(TestSupport.Content(page),
                        "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")) {
            float y1 = float.Parse(m.Groups[2].Value, System.Globalization.CultureInfo.InvariantCulture);
            float y2 = float.Parse(m.Groups[4].Value, System.Globalization.CultureInfo.InvariantCulture);
            if (y1 == y && y2 == y) {
                lines.Add(m.Groups[1].Value + " " + m.Groups[3].Value);
            }
        }
        return lines;
    }

    // A table that goes on to the next page left the rows of each page but
    // the last open at the bottom, as the line under a row is the top border
    // of the row under it, which is on the next page: each page is closed
    // with that line now, as the end of the table is.
    [Fact]
    public void EachPageOfATableThatGoesOnIsClosedWithALine() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Table table = new Table().SetTableData(Rows(font, 200, 2), 1);
        table.SetLocation(50f, 50f);
        table.SetBottomMargin(50f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.True(pages.Count > 2, "pages " + pages.Count);
        for (int i = 0; i < pages.Count; i++) {
            Page page = pages[i];
            string content = TestSupport.Content(page);
            int rowsOnPage = 0;
            for (int r = 0; r < 200; r++) {
                if (content.Contains(TestSupport.Hex("r" + r + "c0"))) {
                    rowsOnPage++;
                }
            }
            // A rule over each row, and one under the last.
            List<float> ys = Rules(page);
            Assert.True(rowsOnPage + 1 == ys.Count, "page " + (i + 1) + ": " + ys.Count + " rules");
            // The line under the last row is the line the top of a row draws.
            float bottom = ys[ys.Count - 1];
            float above = ys[ys.Count - 2];
            Assert.Equal(LinesAt(page, above), LinesAt(page, bottom));
        }
        // The cells keep their borders: the line was drawn for the page alone.
        // The header row has a line under it, and the last row of the table.
        for (int r = 1; r < 199; r++) {
            Assert.False(table.GetCellAt(r, 0).GetBorder(Border.BOTTOM), "row " + r);
        }
    }

    // A table without lines is not closed with one.
    [Fact]
    public void ATableWithoutLinesIsNotClosedWithALine() {
        PDF pdf = TestSupport.NewPDF();
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 200, 2), 1);
        table.SetCellBorders(false);
        table.SetLocation(50f, 50f);
        table.SetBottomMargin(50f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.True(pages.Count > 2, "pages " + pages.Count);
        foreach (Page page in pages) {
            Assert.Empty(Rules(page));
        }
    }

    // A table that fits on its page has the lines it had: a rule over each
    // row, and the one under the last, the bottoms of its two cells joined
    // into one line across the table.
    [Fact]
    public void ATableOnOnePageHasTheLinesItHad() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 10, 2), 1);
        table.SetLocation(50f, 50f);
        table.DrawOn(page);
        Assert.Equal(11, Rules(page).Count);
        List<string> under = LinesAt(page, Rules(page)[10]);
        Assert.Single(under);
        string[] ends = under[0].Split(' ');
        Assert.True(float.Parse(ends[0], System.Globalization.CultureInfo.InvariantCulture) <= 50f, under[0]);
        Assert.True(Math.Abs(50f + table.GetWidth() - float.Parse(ends[1],
                System.Globalization.CultureInfo.InvariantCulture)) < 0.01f, under[0]);
    }

    // With SetJoinedBorders(false) each cell strokes its own borders, as
    // before the table joined them: two lines under a row of two cells.
    [Fact]
    public void SeparateBordersAreEachCellsOwn() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 10, 2), 1);
        table.SetJoinedBorders(false).SetLocation(50f, 50f);
        table.DrawOn(page);
        Assert.Equal(11, Rules(page).Count);
        Assert.Equal(2, LinesAt(page, Rules(page)[10]).Count);
    }

    // A table of rows by columns of cells with every border, the cell at 0,0
    // spanning the rows.
    private static List<List<Cell>> Spanning(Font font, int rows, int columns, int rowspan) {
        List<List<Cell>> data = new List<List<Cell>>();
        for (int r = 0; r < rows; r++) {
            List<Cell> row = new List<Cell>();
            for (int c = 0; c < columns; c++) {
                Cell cell = new Cell(font, (r == 0 && c == 0) ? "spans" : (r < rowspan && c == 0) ? "" : "r" + r
                        + "c" + c);
                cell.SetWidth(60f);
                cell.SetBorder(Border.TOP, true);
                cell.SetBorder(Border.BOTTOM, true);
                cell.SetBorder(Border.LEFT, true);
                cell.SetBorder(Border.RIGHT, true);
                row.Add(cell);
            }
            data.Add(row);
        }
        data[0][0].SetRowSpan(rowspan);
        return data;
    }

    [Fact]
    public void ACellThatSpansRowsIsDrawnOnceOverAllOfThem() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // At a border width of 0, so that a border is the edge of its cell
        // exactly; a wider one runs half its width past each end, to close the
        // corners
        new Table().SetTableData(Spanning(font, 3, 2, 2)).SetCellBorderWidth(0f).SetLocation(50f, 50f).DrawOn(page);
        string content = TestSupport.Content(page);
        // The spanning cell is drawn once, and the cell it covers not at all.
        Assert.Equal(1, Count(content, TestSupport.Hex("spans")));
        Assert.Equal(0, Count(content, TestSupport.Hex("r1c0")));
        Assert.Equal(1, Count(content, TestSupport.Hex("r1c1")));
        // It runs from the top of its row to the bottom of the row under it:
        // of the four rules the table draws, the one between its two rows
        // does not cross it, and the one under them does.
        List<float> ys = Rules(page);
        Assert.Equal(4, ys.Count);
        List<float> across = RulesAcrossTheFirstColumn(page);
        Assert.DoesNotContain(ys[1], across);
        Assert.Contains(ys[0], across);
        Assert.Contains(ys[2], across);
        Assert.Contains(ys[3], across);
    }

    [Fact]
    public void APageBreakKeepsTheRowsOfASpanTogether() {
        // The rows a cell spans go to the next page with it, so that a span is
        // never cut in two.
        foreach (int rowspan in new int[] {1, 2, 3, 4}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            List<List<Cell>> data = Spanning(font, 60, 2, rowspan);
            // The span sits where the first page ends.
            data[0][0].SetRowSpan(1);
            data[48][0].SetRowSpan(rowspan).SetText("spans");
            for (int r = 49; r < 48 + rowspan; r++) {
                data[r][0].SetText("");
            }
            Table table = new Table().SetTableData(data).SetLocation(50f, 50f);
            table.SetBottomMargin(20f);
            List<Page> pages = new List<Page>();
            table.DrawOn(pdf, pages, Letter.PORTRAIT);
            List<string> contents = new List<string>();
            foreach (Page page in pages) {
                contents.Add(TestSupport.Content(page));
            }
            int spanPage = -1;
            for (int i = 0; i < contents.Count; i++) {
                if (Count(contents[i], TestSupport.Hex("spans")) > 0) {
                    spanPage = i;
                }
            }
            Assert.True(spanPage >= 0, "the spanning cell was not drawn");
            for (int r = 48; r < 48 + rowspan; r++) {
                Assert.True(Count(contents[spanPage], TestSupport.Hex("r" + r + "c1")) == 1,
                        "row " + r + " is not on the page of the span it belongs to");
            }
        }
    }

    [Fact]
    public void ACellThatSpansRowsSaysSoInAPDFUADocument() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = Spanning(font, 3, 2, 2);
        data[0][0].SetColSpan(2);
        data[0][1].SetText("");
        data[1][1].SetText("");     // The second row is covered whole.
        new Table().SetTableData(data, 1).SetLocation(50f, 50f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        // The span covers the second row whole, which is then no row of the
        // table, so it spans one row of the table: it has no RowSpan.
        Assert.Equal(1, Count(raw, "/A <</O /Table /Scope /Column /ColSpan 2>>"));
        // A row that a span covers whole holds no cell of its own.
        Assert.Equal(2, Count(raw, "/S /TR\n"));
        Assert.Equal(1, Count(raw, "/S /TH\n"));
        Assert.Equal(2, Count(raw, "/S /TD\n"));
    }
    private const string LONG_TEXT =
            "one two three four five six seven eight nine ten eleven twelve";

    // A one row table of a cell that wraps and a cell that does not, each with
    // every border.
    private static List<List<Cell>> Wrapping(Font font) {
        List<Cell> row = new List<Cell>();
        foreach (string text in new string[] {LONG_TEXT, "one"}) {
            Cell cell = new Cell(font, text);
            cell.SetWidth(60f);
            cell.SetBorders(true);
            row.Add(cell);
        }
        List<List<Cell>> data = new List<List<Cell>>();
        data.Add(row);
        return data;
    }

    [Fact]
    public void ACellWhoseTextWrapsDrawsOneBorderUnderIt() {
        // The rows a table wraps the text of a cell into are one cell, so the
        // border under it is drawn once, under the last of its lines. Each of
        // those rows kept the borders of the cell, so a cell of seven lines
        // drew seven rules across itself.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().SetTableData(Wrapping(font)).SetLocation(50f, 50f);
        float[] xy = table.DrawOn(page);
        Assert.NotEqual(LONG_TEXT, table.GetRow(0)[0].GetText());
        // The table draws two rules: the one over the row and the one under it.
        List<float> ys = Rules(page);
        Assert.Equal(2, ys.Count);
        Assert.True(Math.Abs(page.height - 50f - ys[0]) < 0.01f, "the rule over the row");
        Assert.True(Math.Abs(page.height - xy[1] - ys[1]) < 0.01f, "the rule under the row");
    }

    [Fact]
    public void TheRowsACellWrapsIntoAreOneCellOfEveryBorderButTheirOwn() {
        // The left and the right borders are drawn down every row of the wrap,
        // which is what makes the rows one cell; only the top and the bottom
        // of the cell are drawn once.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // The borders the cells' edges exactly, as above
        Table table = new Table().SetTableData(Wrapping(font)).SetCellBorderWidth(0f).SetLocation(50f, 50f);
        float[] xy = table.DrawOn(page);
        // A vertical rule of each row of the wrap, down each of the three
        // edges the two cells have between and beside them.
        SortedDictionary<string, float> down = new SortedDictionary<string, float>(StringComparer.Ordinal);
        foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(TestSupport.Content(page),
                        "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")) {
            if (m.Groups[1].Value == m.Groups[3].Value) {
                float y1 = float.Parse(m.Groups[2].Value, System.Globalization.CultureInfo.InvariantCulture);
                float y2 = float.Parse(m.Groups[4].Value, System.Globalization.CultureInfo.InvariantCulture);
                float sum;
                down.TryGetValue(m.Groups[1].Value, out sum);
                down[m.Groups[1].Value] = sum + Math.Abs(y1 - y2);
            }
        }
        Assert.Equal(new List<string> {"110", "170", "50"}, new List<string>(down.Keys));
        float height = xy[1] - 50f;
        // The edge between the two cells is the right border of the one and
        // the left border of the other, so it is drawn twice.
        Assert.True(Math.Abs(height - down["50"]) < 0.01f, "the left edge of the row");
        Assert.True(Math.Abs(2 * height - down["110"]) < 0.01f, "the edge between the cells");
        Assert.True(Math.Abs(height - down["170"]) < 0.01f, "the right edge of the row");
    }
    // The y of every rule the page draws across the first column, from x = 50
    // to x = 110 or past it, top to bottom and with none of them left out: a
    // line drawn twice is there twice.
    private static List<float> RulesAcrossTheFirstColumn(Page page) {
        List<float> ys = new List<float>();
        foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(TestSupport.Content(page),
                        "([-0-9.]+) ([-0-9.]+) m\n([-0-9.]+) ([-0-9.]+) l")) {
            if (m.Groups[2].Value == m.Groups[4].Value &&
                    float.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture) <= 50f &&
                    float.Parse(m.Groups[3].Value, System.Globalization.CultureInfo.InvariantCulture) >= 110f) {
                ys.Add(float.Parse(m.Groups[2].Value, System.Globalization.CultureInfo.InvariantCulture));
            }
        }
        ys.Sort();
        ys.Reverse();
        return ys;
    }

    // The lines the page strokes, each as x1, y1, x2, y2 and the pen it is
    // stroked with, red, green, blue and width.
    private static List<float[]> Strokes(Page page) {
        List<float[]> strokes = new List<float[]>();
        float[] pen = {0f, 0f, 0f, 1f};
        float[] from = null;
        foreach (string line in TestSupport.Content(page).Split('\n')) {
            string[] t = line.Split(' ');
            if (line.EndsWith(" RG") && t.Length == 4) {
                pen = new float[] {P(t[0]), P(t[1]), P(t[2]), pen[3]};
            } else if (line.EndsWith(" w") && t.Length == 2) {
                pen = new float[] {pen[0], pen[1], pen[2], P(t[0])};
            } else if (line.EndsWith(" m") && t.Length == 3) {
                from = new float[] {P(t[0]), P(t[1])};
            } else if (line.EndsWith(" l") && t.Length == 3 && from != null) {
                strokes.Add(new float[] {from[0], from[1], P(t[0]), P(t[1]), pen[0], pen[1], pen[2], pen[3]});
                from = null;
            }
        }
        return strokes;
    }

    private static float P(string s) {
        return float.Parse(s, System.Globalization.CultureInfo.InvariantCulture);
    }

    // The borders of the cells next to each other are joined: a rule across
    // the table is one line from its left edge to its right, not a line for
    // each cell, and a line down the table one line from its top to its
    // bottom.
    [Fact]
    public void TheBordersOfTheCellsAreJoinedIntoLines() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 10, 4), 1);
        table.SetLocation(50f, 50f);
        float[] xy = table.DrawOn(page);
        float left = 50f;
        float right = 50f + table.GetWidth();
        float top = page.height - 50f;
        float bottom = page.height - xy[1];
        int across = 0;
        int down = 0;
        foreach (float[] s in Strokes(page)) {
            if (s[1] == s[3]) {
                across++;
                Assert.True(s[0] <= left && s[2] >= right - 0.01f, string.Join(" ", s));
            } else {
                down++;
                Assert.True(Math.Max(s[1], s[3]) >= top - 0.01f && Math.Min(s[1], s[3]) <= bottom + 0.01f,
                        string.Join(" ", s));
            }
        }
        Assert.True(across >= Rules(page).Count && across <= 2 * Rules(page).Count, "" + across);
        Assert.True(down >= 5 && down <= 10, "" + down);
    }

    // Each cell keeps its own borders: a cell of another color and width
    // draws its own four lines with its pen, which the lines of the cells
    // beside it do not join, and a side that a cell leaves out is left out.
    [Fact]
    public void EachCellKeepsItsOwnBorders() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = Rows(TestSupport.Helvetica(pdf), 3, 3);
        foreach (List<Cell> row in data) {
            foreach (Cell cell in row) {
                cell.SetWidth(60f);
            }
        }
        data[1][1].SetBorders(true).SetBorderColor(Color.red).SetBorderWidth(2f);
        data[2][0].SetBorder(Border.LEFT, false);
        new Table().SetTableData(data, 0).SetLocation(50f, 50f).DrawOn(page);
        List<float> ys = Rules(page);
        float middle = (ys[2] + ys[3]) / 2;
        int red = 0;
        foreach (float[] s in Strokes(page)) {
            if (s[4] == 1f && s[5] == 0f && s[6] == 0f) {
                red++;
                Assert.Equal(2f, s[7]);
                float x0 = Math.Min(s[0], s[2]);
                float x1 = Math.Max(s[0], s[2]);
                float y0 = Math.Min(s[1], s[3]);
                float y1 = Math.Max(s[1], s[3]);
                Assert.True(x0 >= 109f && x1 <= 171f && y0 >= ys[2] - 1f && y1 <= ys[1] + 1f,
                        "a red line outside the red cell: " + string.Join(" ", s));
            } else {
                Assert.Equal(0.5f, s[7]);
            }
            // The middle of the left side of the last row is not drawn.
            Assert.False(s[0] == 50f && s[2] == 50f && Math.Min(s[1], s[3]) < middle && Math.Max(s[1], s[3]) > middle,
                    "the left border the last row leaves out: " + string.Join(" ", s));
        }
        Assert.Equal(4, red);
    }

    // Drawing the table leaves the page with the pen of the last cell's
    // borders, as when each cell stroked its own.
    [Fact]
    public void ThePageIsLeftWithThePenOfTheLastCell() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = Rows(TestSupport.Helvetica(pdf), 3, 2);
        data[2][1].SetBorderColor(Color.blue).SetBorderWidth(1.5f);
        new Table().SetTableData(data, 0).SetLocation(50f, 50f).DrawOn(page);
        Assert.Equal(new float[] {0f, 0f, 1f}, page.GetPenColor());
        Assert.Equal(1.5f, page.GetPenWidth());
    }

    [Fact]
    public void ACellThatWrapsAndSpansRowsDrawsItsBorderUnderTheWholeSpan() {
        // A cell that spans rows is drawn over all of them at once, so its
        // bottom border is drawn under the whole span and not at the end of
        // the rows its own text wraps into, which is where a cell that spans
        // no rows draws it.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = Spanning(font, 3, 2, 2);
        data[0][0].SetText(LONG_TEXT);
        Page page = new Page(pdf, Letter.PORTRAIT);
        // The borders the cells' edges exactly, as above
        Table table = new Table().SetTableData(data).SetCellBorderWidth(0f).SetLocation(50f, 50f);
        float[] xy = table.DrawOn(page);
        Assert.NotEqual(LONG_TEXT, table.GetRow(0)[0].GetText());
        // The rule over the span, the one under it, the one over the row below
        // it, which is the same line drawn by that row, and the one under the
        // table. The rows the text wrapped into draw none of their own.
        List<float> ys = RulesAcrossTheFirstColumn(page);
        Assert.Equal(4, ys.Count);
        Assert.True(Math.Abs(page.height - 50f - ys[0]) < 0.01f, "the rule over the span");
        Assert.True(Math.Abs(ys[1] - ys[2]) < 0.01f, "the span and the row under it do not meet");
        Assert.True(ys[1] < ys[0] && ys[1] > ys[3],
                "the rule under the span is not between the top and the bottom of the table");
        Assert.True(Math.Abs(page.height - xy[1] - ys[3]) < 0.01f, "the rule under the table");
    }

    [Fact]
    public void APageBreakKeepsTheWrappedLinesOfARowTogether() {
        // The lines a cell's text wraps into are rows of their own, which a
        // page break moves to the next page together, with the other cells of
        // the row. The row is put at each place near the end of the first page.
        bool moved = false;
        for (int at = 30; at < 50; at++) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            List<List<Cell>> data = new List<List<Cell>>();
            for (int r = 0; r < 60; r++) {
                List<Cell> row = new List<Cell>();
                foreach (string text in (r == at) ? new string[] {LONG_TEXT, "beside"} : new string[] {"r" + r, "x"}) {
                    Cell cell = new Cell(font, text);
                    cell.SetWidth(60f);
                    row.Add(cell);
                }
                data.Add(row);
            }
            Table table = new Table().SetTableData(data, 1).SetLocation(50f, 50f);
            table.SetBottomMargin(20f);
            List<Page> pages = new List<Page>();
            table.DrawOn(pdf, pages, Letter.PORTRAIT);
            Assert.NotEqual(LONG_TEXT, table.GetRow(at)[0].GetText());
            int first = -1;
            int last = -1;
            int beside = -1;
            for (int i = 0; i < pages.Count; i++) {
                string content = TestSupport.Content(pages[i]);
                if (content.Contains(TestSupport.Hex("one"))) {
                    first = i;
                }
                if (content.Contains(TestSupport.Hex("twelve"))) {
                    last = i;
                }
                if (content.Contains(TestSupport.Hex("beside"))) {
                    beside = i;
                }
            }
            Assert.True(first >= 0, "the wrapped text was not drawn");
            Assert.True(first == last, "row " + at + ": the page break cut the wrapped text");
            Assert.True(first == beside, "row " + at + ": the other cell of the row is not with its lines");
            moved |= (first == 1 && TestSupport.Content(pages[0]).Contains(TestSupport.Hex("r" + (at - 1))));
        }
        Assert.True(moved, "no row was moved to the next page whole");
    }

    [Fact]
    public void TheWrappedLinesOfARowThatFitNoPageAreCutWhereThePageEnds() {
        // Moved to the next page, lines taller than a page would go past its
        // end there too, so they are drawn from where the row starts and go
        // on over the next pages.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            text.Append("word").Append(i).Append(' ');
        }
        List<List<Cell>> data = new List<List<Cell>>();
        foreach (string[] texts in new string[][] {
                new[] {"header", "h"}, new[] {"r1", "x"}, new[] {text.ToString().Trim(), "beside"}}) {
            List<Cell> row = new List<Cell>();
            foreach (string t in texts) {
                Cell cell = new Cell(font, t);
                cell.SetWidth(60f);
                row.Add(cell);
            }
            data.Add(row);
        }
        Table table = new Table().SetTableData(data, 1).SetLocation(50f, 50f);
        table.SetBottomMargin(20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.True(pages.Count >= 3, pages.Count + " pages");
        Assert.Equal(-1, table.GetRowsRendered());
        string firstPage = TestSupport.Content(pages[0]);
        Assert.True(firstPage.Contains(TestSupport.Hex("r1")) && firstPage.Contains(TestSupport.Hex("word0")),
                "the row does not start on the first page, after the row above it");
        Assert.Contains(TestSupport.Hex("word199"), TestSupport.Content(pages[pages.Count - 1]));
    }

    [Fact]
    public void ACellTallerThanAPageHoldsItsTextAndAPOfItOnEachPageAfter() {
        // A cell's text is the marked content of the cell, its TD, which is an
        // element of the page it starts on: the lines on the next pages are a P
        // of the cell there, one on each page, as an element is of one page, and
        // the TD lists them after its text, or a screen reader would not find them.
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        Font font = TestSupport.Helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 200; i++) {
            text.Append("word").Append(i).Append(' ');
        }
        List<List<Cell>> data = new List<List<Cell>>();
        foreach (string[] texts in new string[][] {
                new string[] {"header", "h"}, new string[] {"r1", "x"},
                new string[] {text.ToString().Trim(), "beside"}}) {
            List<Cell> row = new List<Cell>();
            foreach (string t in texts) {
                row.Add(new Cell(font, t).SetWidth(60f));
            }
            data.Add(row);
        }
        Table table = new Table().SetTableData(data, 1).SetLocation(50f, 50f).SetBottomMargin(20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        pdf.AddPages(pages);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        string parent = null;
        StringBuilder kids = new StringBuilder();
        var onPages = new HashSet<string>();
        foreach (System.Text.RegularExpressions.Match p in System.Text.RegularExpressions.Regex.Matches(raw,
                "(\\d+) 0 obj\n<</S /P\n/P (\\d+) 0 R /Pg (\\d+) 0 R")) {
            parent ??= p.Groups[2].Value;
            Assert.Equal(parent, p.Groups[2].Value);
            kids.Append(' ').Append(p.Groups[1].Value).Append(" 0 R");
            onPages.Add(p.Groups[3].Value);
        }
        Assert.Equal(pages.Count - 1, onPages.Count);
        Assert.Matches("\n" + parent + " 0 obj\n<</S /TD\n[^\n]*\n/K \\[\\d+[ \\d]*"
                + System.Text.RegularExpressions.Regex.Escape(kids.ToString()) + "\\]", raw);
    }

    // A table of 60 rows of two cells, "r0" to "r59" and "x", whose row at
    // index has the texts given instead.
    private static List<List<Cell>> RowsWith(Font font, int index, params string[] texts) {
        List<List<Cell>> data = new List<List<Cell>>();
        for (int r = 0; r < 60; r++) {
            List<Cell> row = new List<Cell>();
            foreach (string text in (r == index) ? texts : new string[] {"r" + r, "x"}) {
                Cell cell = new Cell(font, text);
                cell.SetWidth(60f);
                row.Add(cell);
            }
            data.Add(row);
        }
        return data;
    }

    // The index of the last page that draws the text, or -1.
    private static int PageOf(List<Page> pages, string text) {
        int page = -1;
        for (int i = 0; i < pages.Count; i++) {
            if (TestSupport.Content(pages[i]).Contains(TestSupport.Hex(text))) {
                page = i;
            }
        }
        return page;
    }

    [Fact]
    public void ARowKeptWithTheNextOneGoesToThePageOfTheNextOne() {
        // A heading row, whose text wraps, is kept with the row under it: a
        // page break does not fall between them, and moves both to the next
        // page. The rows are put at each place near the end of the first page.
        bool moved = false;
        for (int at = 30; at < 50; at++) {
            PDF pdf = TestSupport.NewPDF();
            List<List<Cell>> data = RowsWith(TestSupport.Helvetica(pdf), at, LONG_TEXT, "heading");
            data[at + 1][0].SetText("follows");
            Table table = new Table().SetTableData(data, 1).SetLocation(50f, 50f);
            table.SetBottomMargin(20f);
            table.KeepRowWithNext(at);
            List<Page> pages = new List<Page>();
            table.DrawOn(pdf, pages, Letter.PORTRAIT);
            int heading = PageOf(pages, "one");
            Assert.True(heading >= 0, "the heading was not drawn");
            Assert.True(heading == PageOf(pages, "twelve"), "row " + at + ": the page break cut the heading");
            Assert.True(heading == PageOf(pages, "follows"), "row " + at + ": the heading is not with the next row");
            moved |= (heading == 1 && PageOf(pages, "r" + (at - 1)) == 0);
        }
        Assert.True(moved, "no heading was moved to the next page with the next row");
    }

    [Fact]
    public void RowsKeptWithTheNextOneOneAfterAnotherAreKeptTogether() {
        for (int at = 30; at < 50; at++) {
            PDF pdf = TestSupport.NewPDF();
            Table table = new Table().SetTableData(RowsWith(TestSupport.Helvetica(pdf), -1), 1).SetLocation(50f, 50f);
            table.SetBottomMargin(20f);
            table.KeepRowWithNext(at).KeepRowWithNext(at + 1).KeepRowWithNext(at + 2);
            List<Page> pages = new List<Page>();
            table.DrawOn(pdf, pages, Letter.PORTRAIT);
            int page = PageOf(pages, "r" + at);
            for (int r = at + 1; r <= at + 3; r++) {
                Assert.True(page == PageOf(pages, "r" + r), "row " + r + " is not with row " + at);
            }
        }
    }

    [Fact]
    public void RowsKeptTogetherThatFitNoPageAreDrawnEachOnItsOwn() {
        // Moved to the next page, rows taller than a page would go past its
        // end there too, so they are drawn from where they start as if they
        // were not kept together: the pages hold the rows they hold without
        // the marks.
        List<List<Page>> drawn = new List<List<Page>>();
        foreach (bool kept in new bool[] {false, true}) {
            PDF pdf = TestSupport.NewPDF();
            Table table = new Table().SetTableData(RowsWith(TestSupport.Helvetica(pdf), -1), 1).SetLocation(50f, 50f);
            table.SetBottomMargin(20f);
            for (int r = 1; kept && r < 59; r++) {
                table.KeepRowWithNext(r);
            }
            List<Page> pages = new List<Page>();
            table.DrawOn(pdf, pages, Letter.PORTRAIT);
            Assert.Equal(-1, table.GetRowsRendered());
            drawn.Add(pages);
        }
        Assert.Equal(2, drawn[1].Count);
        for (int r = 1; r < 60; r++) {
            Assert.True(PageOf(drawn[0], "r" + r) == PageOf(drawn[1], "r" + r), "row " + r);
        }
    }

    // The y of the baseline of the text on the page, or NaN.
    private static float YOf(Page page, string text) {
        System.Text.RegularExpressions.Match m = System.Text.RegularExpressions.Regex.Match(
                TestSupport.Content(page),
                "[-0-9.]+ ([-0-9.]+) Td\\n(?:/F\\d+ [0-9.]+ Tf\\n)?\\[<" + TestSupport.Hex(text) + ">\\] TJ");
        return m.Success ? float.Parse(m.Groups[1].Value,
                System.Globalization.CultureInfo.InvariantCulture) : float.NaN;
    }

    // A table of 60 rows, a header row, the rows "r1" to "r58", and a footer
    // row with the texts given, drawn on as many pages as it needs.
    private static List<Page> WithFooter(PDF pdf, params string[] footer) {
        List<List<Cell>> data = RowsWith(TestSupport.Helvetica(pdf), 59, footer);
        Table table = new Table().SetTableData(data, 1).SetNumberOfFooterRows(1).SetLocation(50f, 50f);
        table.SetBottomMargin(20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Equal(-1, table.GetRowsRendered());
        return pages;
    }

    [Fact]
    public void TheFooterRowsAreDrawnUnderTheLastRowOfEveryPage() {
        List<Page> pages = WithFooter(TestSupport.NewPDF(), "total", "sum");
        Assert.Equal(2, pages.Count);
        for (int r = 1; r < 59; r++) {
            int n = 0;
            foreach (Page page in pages) {
                n += Count(TestSupport.Content(page), "<" + TestSupport.Hex("r" + r) + ">");
            }
            Assert.True(n == 1, "row " + r + " is drawn " + n + " times");
        }
        float rowHeight = YOf(pages[0], "r1") - YOf(pages[0], "r2");
        for (int i = 0; i < pages.Count; i++) {
            Page page = pages[i];
            int last = 0;
            for (int r = 1; r < 59; r++) {
                if (!float.IsNaN(YOf(page, "r" + r))) {
                    last = r;
                }
            }
            TestSupport.AssertNear(rowHeight, YOf(page, "r" + last) - YOf(page, "total"), 0.02f);
            // The bottom of the footer, 4.7 under the baseline, is over the
            // bottom margin.
            Assert.True(YOf(page, "total") - 4.7f >= 20f - 0.01f, "page " + i + ": the footer is in the margin");
        }
    }

    [Fact]
    public void AFooterRowThatWrapsIsDrawnWholeOnEveryPage() {
        List<Page> pages = WithFooter(TestSupport.NewPDF(), LONG_TEXT, "sum");
        Assert.Equal(2, pages.Count);
        foreach (Page page in pages) {
            string content = TestSupport.Content(page);
            Assert.Contains(TestSupport.Hex("one"), content);
            Assert.Contains(TestSupport.Hex("twelve"), content);
            Assert.Equal(1, Count(content, TestSupport.Hex("sum")));
        }
    }

    [Fact]
    public void TheFooterRowsBeforeTheEndOfTheTableAreArtifacts() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        List<Page> pages = WithFooter(pdf, "total", "sum");
        Assert.Equal(2, pages.Count);
        for (int i = 0; i < pages.Count; i++) {
            string content = TestSupport.Content(pages[i]);
            int at = content.IndexOf(TestSupport.Hex("total"), StringComparison.Ordinal);
            string before = content.Substring(0, at);
            bool artifact = before.LastIndexOf("/Artifact BMC", StringComparison.Ordinal)
                    > before.LastIndexOf("EMC", StringComparison.Ordinal);
            Assert.True(artifact == (i < pages.Count - 1), "page " + i);
        }
        foreach (Page page in pages) {
            pdf.AddPage(page);
        }
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, Count(raw, "/S /Table\n"));
        Assert.Equal(60, Count(raw, "/S /TR\n"));
        Assert.Equal(2, Count(raw, "/S /TH\n"));
        Assert.Equal(118, Count(raw, "/S /TD\n"));
    }

    [Fact]
    public void MeasuringATableWithFooterRowsReturnsTheCornerDrawingDoes() {
        PDF pdf = TestSupport.NewPDF();
        List<List<Cell>> data = Rows(TestSupport.Helvetica(pdf), 5, 3);
        data[4][0].SetText("total");
        Table table = new Table().SetTableData(data, 1).SetNumberOfFooterRows(1).SetLocation(20f, 20f);
        float[] measured = table.DrawOn((Page) null);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TestSupport.AssertXY(measured[0], measured[1], table.DrawOn(page));
        TestSupport.AssertXY(245f, 109.36f, measured);
        Assert.Equal(1, Count(TestSupport.Content(page), TestSupport.Hex("total")));
    }

    [Fact]
    public void TheFooterSumsAreTheTotalsOfThePageAndOfThePagesUpToIt() {
        // Rows r1 to r57 hold r + 0.25 in their second cell, but for row 10,
        // which holds no number, and the two footer rows the page total and
        // the total carried forward.
        PDF pdf = TestSupport.NewPDF();
        List<List<Cell>> data = RowsWith(TestSupport.Helvetica(pdf), -1);
        for (int r = 1; r < 59; r++) {
            data[r][1].SetText(r == 10 ? "n/a" : r + ".25");
        }
        data[58][0].SetText("page");
        data[59][0].SetText("carried");
        Table table = new Table().SetTableData(data, 1).SetNumberOfFooterRows(2)
                .SetPageSum(58, 1, 2).SetRunningSum(59, 1, 2).SetLocation(50f, 50f);
        table.SetBottomMargin(20f);
        // Until it is drawn, a cell has the sum of all the rows.
        Assert.Equal("1,657.00", table.GetCellAt(58, 1).GetText());
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Equal(2, pages.Count);
        long carried = 0;
        foreach (Page page in pages) {
            long total = 0;
            for (int r = 1; r < 58; r++) {
                if (r != 10 && !float.IsNaN(YOf(page, "r" + r))) {
                    total += 100 * r + 25;
                }
            }
            carried += total;
            string content = TestSupport.Content(page);
            Assert.Contains("<" + TestSupport.Hex(Table.FormatSum(total, 2)) + ">", content);
            Assert.Contains("<" + TestSupport.Hex(Table.FormatSum(carried, 2)) + ">", content);
        }
        // Rows 1 to 57 but row 10: 1,643 and 56 quarters.
        Assert.Equal(164300 + 1400, carried);
    }

    // A sum reads each cell once, its whole text: the lines of a number wrapped
    // in a narrow column were read as numbers, and 1,234,567.89 and
    // 1,000,000.00 came to 686.89; the lines "12" and "30" of "boxes 12" and
    // "pallets 30" came to 42 (the review of 30 October 2026, E2).
    [Theory]
    [InlineData("1,234,567.89", "1,000,000.00", "2,234,567.89", "686.89")]
    [InlineData("boxes 12", "pallets 30", "0.00", "42.00")]
    public void ASumReadsTheWholeTextOfACell(String first, String second, String want, String not) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = new List<List<Cell>>();
        foreach (String text in new String[] {"Sum", first, second, ""}) {
            data.Add(new List<Cell> {new Cell(font, text)});
        }
        Table table = new Table().SetTableData(data, 1).SetNumberOfFooterRows(1).SetRunningSum(3, 0, 2);
        table.SetColumnWidth(0, 30f);
        table.SetLocation(50f, 50f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        table.DrawOn(page);
        String content = TestSupport.Content(page);
        Assert.Contains("<" + TestSupport.Hex(want) + ">", content);
        Assert.DoesNotContain("<" + TestSupport.Hex(not) + ">", content);
    }

    [Fact]
    public void ASumReadsTheNumbersAsRightAlignNumbersDoes() {
        Assert.Equal(123450L, Table.NumberOf("1,234.50", 2));
        Assert.Equal(-123450L, Table.NumberOf("(1,234.50)", 2));
        Assert.Equal(-5L, Table.NumberOf(" -5 ", 0));
        Assert.Equal(1500L, Table.NumberOf("1.5E+3", 0));
        Assert.Equal(15L, Table.NumberOf("1.5e1", 0));
        Assert.Equal(1234L, Table.NumberOf("1'234", 0));
        Assert.Equal(50L, Table.NumberOf(".5", 2));
        // Halves away from zero.
        Assert.Equal(13L, Table.NumberOf("0.125", 2));
        Assert.Equal(-13L, Table.NumberOf("-0.125", 2));
        Assert.Equal(0L, Table.NumberOf("0.004", 2));
        Assert.Equal(1L, Table.NumberOf("0.5", 0));
        Assert.Null(Table.NumberOf("1.234.567", 0));
        Assert.Null(Table.NumberOf("n/a", 0));
        Assert.Null(Table.NumberOf("", 0));
        Assert.Null(Table.NumberOf("1234567890123456789", 0));
        Assert.Null(Table.NumberOf("1E99999", 0));
        // A space inside is not in a number (review of 11 October 2026, #15).
        Assert.Null(Table.NumberOf(". 5", 0));
        Assert.Null(Table.NumberOf("5 .", 0));
        Assert.Null(Table.NumberOf("(. 5)", 2));
        Assert.Equal("1,234.50", Table.FormatSum(123450, 2));
        Assert.Equal("-1,234,567", Table.FormatSum(-1234567, 0));
        Assert.Equal("0.05", Table.FormatSum(5, 2));
        Assert.Equal("-0.05", Table.FormatSum(-5, 2));
        Assert.Equal("0.00", Table.FormatSum(0, 2));
        Assert.Equal("999", Table.FormatSum(999, 0));
        Assert.Equal("1,000", Table.FormatSum(1000, 0));
    }

    [Fact]
    public void TheTotalBroughtForwardIsTheTotalCarriedFromThePageBefore() {
        // A header row, a header row that brings the total forward, the rows
        // r2 to r58 with r + 0.25 in their second cell, and a footer row that
        // carries the total forward.
        PDF pdf = TestSupport.NewPDF();
        List<List<Cell>> data = RowsWith(TestSupport.Helvetica(pdf), -1);
        for (int r = 2; r < 59; r++) {
            data[r][1].SetText(r + ".25");
        }
        data[1][0].SetText("brought");
        data[59][0].SetText("carried");
        Table table = new Table().SetTableData(data, 2).SetNumberOfFooterRows(1)
                .SetBroughtForwardSum(1, 1, 2).SetRunningSum(59, 1, 2).SetLocation(50f, 50f);
        table.SetBottomMargin(20f);
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Equal(2, pages.Count);
        Assert.True(float.IsNaN(YOf(pages[0], "brought")), "the first page brings a total forward");
        long carried = 0;
        for (int r = 2; r < 59; r++) {
            if (!float.IsNaN(YOf(pages[0], "r" + r))) {
                carried += 100 * r + 25;
            }
        }
        string next = TestSupport.Content(pages[1]);
        string text = "<" + TestSupport.Hex(Table.FormatSum(carried, 2)) + ">";
        Assert.Contains(text, TestSupport.Content(pages[0]));
        Assert.Contains(text, next);
        // Under the header row, and over the rows of the page.
        float rowHeight = YOf(pages[0], "r2") - YOf(pages[0], "r3");
        TestSupport.AssertNear(rowHeight, YOf(pages[1], "r0") - YOf(pages[1], "brought"), 0.02f);
        int firstRow = 2;
        while (float.IsNaN(YOf(pages[1], "r" + firstRow))) {
            firstRow++;
        }
        TestSupport.AssertNear(rowHeight, YOf(pages[1], "brought") - YOf(pages[1], "r" + firstRow), 0.02f);
        // The rows are each drawn once, and the total is that of all of them.
        for (int r = 2; r < 59; r++) {
            int n = 0;
            foreach (Page page in pages) {
                n += Count(TestSupport.Content(page), "<" + TestSupport.Hex("r" + r) + ">");
            }
            Assert.True(n == 1, "row " + r);
        }
        // Rows 2 to 58: 1,710 and 57 quarters.
        Assert.Contains("<" + TestSupport.Hex(Table.FormatSum(171000 + 1425, 2)) + ">", next);
    }

    // The operator that sets the fill color, as a page writes it.
    private static string FillOperator(PDF pdf, int color) {
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.SetBrushColor(color);
        return TestSupport.Content(page).Trim();
    }

    [Fact]
    public void EveryOtherRowOfTheBodyIsStriped() {
        // A header row, the rows r1 to r6 of the body, of which r4 wraps, and
        // a cell of r2 with a background of its own.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = RowsWith(font, 4, LONG_TEXT, "x").GetRange(0, 7);
        data[2][1].SetBackgroundColor(0xFF0000);
        Table table = new Table().SetTableData(data, 1).SetAlternateRowColor(0x336699).SetLocation(50f, 50f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        table.DrawOn(page);
        int r4Lines = 0;
        for (int r = 5; ; r++) {
            List<Cell> row;
            try {
                row = table.GetRow(r);
            } catch (ArgumentOutOfRangeException) {
                break;
            }
            if ((row[0].properties & Cell.CONTINUED) != 0) {
                r4Lines++;
            }
        }
        Assert.True(r4Lines > 0, "the text did not wrap");
        // r2, the lines of r4 and r6, two cells each, but the cell of r2 that
        // has a background of its own.
        string content = TestSupport.Content(page);
        Assert.Equal(2 * (1 + 1 + r4Lines + 1) - 1, Count(content, FillOperator(pdf, 0x336699)));
        Assert.Equal(1, Count(content, FillOperator(pdf, 0xFF0000)));
        // The cells are as they were.
        Assert.Null(table.GetCellAt(2, 0).GetBackgroundColor());
    }

    [Fact]
    public void TheHeaderAndTheFooterRowsHaveTheirStyle() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Font bold = new Font(pdf, CoreFont.HELVETICA_BOLD).SetSize(9f);
        Table table = new Table().SetTableData(RowsWith(font, -1), 1).SetNumberOfFooterRows(1)
                .SetHeaderRowStyle(bold, Color.white, Color.darkblue)
                .SetFooterRowStyle(null, Color.transparent, Color.lightgray);
        Cell header = table.GetCellAt(0, 1);
        Assert.Same(bold, header.GetFont());
        Assert.Equal(9f, header.fontSize);
        TestSupport.AssertRGB(1f, 1f, 1f, header.GetTextColor());
        Assert.Equal(Color.darkblue, header.backgroundColor);
        // The footer keeps its font and its text color, and the body is as it was.
        Cell footer = table.GetCellAt(59, 0);
        Assert.Same(font, footer.GetFont());
        TestSupport.AssertRGB(0f, 0f, 0f, footer.GetTextColor());
        Assert.Equal(Color.lightgray, footer.backgroundColor);
        Assert.Null(table.GetCellAt(1, 0).GetBackgroundColor());
        Assert.Same(font, table.GetCellAt(1, 0).GetFont());
    }

    [Fact]
    public void TheColumnsShareTheWidthOfTheTable() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        // Two of four columns have percentages, and the other two share what
        // is left of 100; in either order of the calls.
        AssertWidths(new Table().SetTableData(Rows(font, 3, 4), 1)
                .SetColumnWidthsInPercent(10f, 40f).SetWidth(500f), 50f, 200f, 125f, 125f);
        AssertWidths(new Table().SetTableData(Rows(font, 3, 4), 1)
                .SetWidth(500f).SetColumnWidthsInPercent(10f, 40f), 50f, 200f, 125f, 125f);
        // Percentages that do not add up to 100 are shares.
        AssertWidths(new Table().SetTableData(Rows(font, 3, 2), 1)
                .SetColumnWidthsInPercent(30f, 90f).SetWidth(400f), 100f, 300f);
        // FitToWidth, and SetWidth with no percentages, share it by the widths.
        Table table = new Table().SetTableData(Rows(font, 3, 2), 1).SetColumnWidth(0, 60f).SetColumnWidth(1, 120f);
        AssertWidths(table.FitToWidth(360f), 120f, 240f);
        AssertWidths(table.SetWidth(90f), 30f, 60f);
        TestSupport.AssertNear(90f, table.GetWidth(), 0.001f);
    }

    private static void AssertWidths(Table table, params float[] widths) {
        for (int i = 0; i < widths.Length; i++) {
            TestSupport.AssertNear(widths[i], table.GetColumnWidth(i), 0.001f);
            for (int r = 0; r < 3; r++) {
                TestSupport.AssertNear(widths[i], table.GetCellAt(r, i).GetWidth(), 0.001f);
            }
        }
    }

    [Fact]
    public void AColumnAsWideAsItsTextDoesNotWrapIt() {
        // In IBM Plex Sans Bold at 11 points, the width that
        // AutoAdjustColumnWidths gives the column of "a", less the padding,
        // comes out a little less than the width of "a" in floating point.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Bold.otf")).SetSize(11f);
        List<List<Cell>> rows = new List<List<Cell>>();
        rows.Add(new List<Cell> { new Cell(font, "a"), new Cell(font, "b") });
        rows.Add(new List<Cell> { new Cell(font, "1"), new Cell(font, "2") });
        Table table = new Table().SetTableData(rows, 1);
        table.AutoAdjustColumnWidths();
        Assert.Equal(1, table.GetNumVerCells(table.GetRow(0), 0));
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Single(pages);
    }

    [Fact]
    public void AWordWiderThanItsColumnHasNoEmptyLine() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Cell cell = new Cell(font, "ab");
        cell.SetWidth(cell.GetLeftPadding() + cell.GetRightPadding() + 1f);
        List<List<Cell>> rows = new List<List<Cell>>();
        rows.Add(new List<Cell> { cell });
        Table table = new Table().SetTableData(rows, 0);
        // A line for each letter, and none before them.
        Assert.Equal(2, table.GetNumVerCells(table.GetRow(0), 0));
        List<Page> pages = new List<Page>();
        table.DrawOn(pdf, pages, Letter.PORTRAIT);
        Assert.Single(pages);
    }

    [Fact]
    public void AWordBrokenToFitAColumnKeepsItsCharactersWhole() {
        // A character outside the basic plane is two chars of the text, and
        // the two are not drawn on two lines.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).SetSize(11f);
        Cell cell = new Cell(font, "a😀b");
        // A column narrower than any of the characters.
        cell.SetWidth(6f);
        List<List<Cell>> rows = new List<List<Cell>>();
        rows.Add(new List<Cell> { cell });
        Table table = new Table().SetTableData(rows, 0);
        table.WrapAroundCellText();
        List<String> lines = new List<String>();
        for (int i = 0; i < 3; i++) {
            lines.Add(table.GetRow(i)[0].GetText());
        }
        Assert.Equal(new List<String> { "a", "😀", "b" }, lines);
    }

    [Fact]
    public void AWordWiderThanItsColumnStartsALineOfItsOwn() {
        // It is broken between its characters on lines of its own, not after
        // the words before it, nor after the end of another such word, which
        // made "listic e" a line (5 October 2026).
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Cell cell = new Cell(font, "Hi Supercalifragilistic expialidocious ok");
        cell.SetWidth(cell.GetLeftPadding() + cell.GetRightPadding() + 50f);
        List<List<Cell>> rows = new List<List<Cell>>();
        rows.Add(new List<Cell> { cell });
        Table table = new Table().SetTableData(rows, 0);
        table.WrapAroundCellText();
        List<String> lines = new List<String>();
        for (int i = 0; i < 5; i++) {
            lines.Add(table.GetRow(i)[0].GetText());
        }
        Assert.Equal(new List<String> { "Hi", "Supercal", "ifragilistic", "expialido", "cious ok" }, lines);
    }

    [Fact]
    public void ALineBrokenBeforeAWordWiderThanItsColumnEndsWithoutTheSpace() {
        // The second word does not fit the column, and its first character does
        // not fit after the first word, so the first line is the first word.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).SetSize(10f);
        Cell cell = new Cell(font, "abcd Wxyzwxyzw");
        cell.SetWidth(30f);
        List<List<Cell>> rows = new List<List<Cell>>();
        rows.Add(new List<Cell> { cell });
        Table table = new Table().SetTableData(rows, 0);
        table.WrapAroundCellText();
        Assert.Equal("abcd", table.GetRow(0)[0].GetText());
    }

    [Fact]
    public void TheLinesOfTheCellsAreBlackWhateverPenColorThePageHas() {
        Page page = new Page(TestSupport.NewPDF(), Letter.PORTRAIT);
        page.SetPenColor(Color.blue);
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(page.pdf), 2, 2), 0);
        table.SetLocation(50f, 50f);
        table.DrawOn(page);
        string content = TestSupport.Content(page);
        int lines = content.IndexOf(" l\n", StringComparison.Ordinal);
        Assert.True(lines >= 0, content);
        string before = content.Substring(0, lines);
        Assert.Equal(before.LastIndexOf("0 0 0 RG\n", StringComparison.Ordinal) + "0 0 0".Length,
                before.LastIndexOf(" RG\n", StringComparison.Ordinal));
    }

    [Fact]
    public void ColumnPercentagesThatAreAll0ShareTheWidthEqually() {
        PDF pdf = TestSupport.NewPDF();
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(pdf), 1, 2), 0);
        table.SetColumnWidthsInPercent(0f, 0f);
        table.SetWidth(300f);
        Assert.Equal(150f, table.GetColumnWidth(0), 2);
        Assert.Equal(150f, table.GetColumnWidth(1), 2);
    }

    [Fact]
    public void ATableWithoutLinesHasNoneUnderItsHeader() {
        Page page = new Page(TestSupport.NewPDF(), Letter.PORTRAIT);
        Table table = new Table().SetTableData(Rows(TestSupport.Helvetica(page.pdf), 3, 2), 1);
        table.SetCellBorders(false);
        table.SetLocation(50f, 50f);
        table.DrawOn(page);
        string content = TestSupport.Content(page);
        Assert.DoesNotContain(" l\n", content);
    }

    [Fact]
    public void DrawnFromAPageStartsOnItUnderItsContent() {
        // The table starts on the page given, under the top margin of the first
        // page, and goes on to new pages, which are added to the list.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page first = new Page(pdf, Letter.PORTRAIT, false);
        new TextLine(font, "Heading").SetLocation(20f, 40f).DrawOn(first);
        Table table = new Table().SetTableData(Rows(font, 60, 1), 1).SetLocation(20f, 20f);
        table.SetFirstPageTopMargin(500f);
        List<Page> pages = new List<Page> {first};
        table.DrawOn(pdf, first, pages, Letter.PORTRAIT);
        Assert.Equal(3, pages.Count);
        Assert.Same(first, pages[0]);
        string content = TestSupport.Content(first);
        int heading = content.IndexOf(TestSupport.Hex("Heading"));
        Assert.True(heading != -1 && heading < content.IndexOf(TestSupport.Hex("row0")), "the heading first");
        Assert.Contains(TestSupport.Hex("row59"), TestSupport.Content(pages[2]));
    }
    static List<List<Cell>> PaddingRows(Font font) {
        return new List<List<Cell>> {
            new List<Cell> {new Cell(font, "Name"), new Cell(font, "Notes")},
            new List<Cell> {new Cell(font, "a"),
                    new Cell(font, "a note long enough to wrap to more than one line of its column")},
        };
    }

    [Fact]
    public void SetCellPaddingIsThePaddingOfEveryCell() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        // The table's padding, and the same set cell by cell, are the same table
        List<List<Cell>> cells = PaddingRows(font);
        foreach (List<Cell> row in cells) {
            foreach (Cell cell in row) {
                cell.SetLeftPadding(4f).SetRightPadding(4f).SetTopPadding(3f).SetBottomPadding(3f);
            }
        }
        Table byTable = new Table().SetTableData(PaddingRows(font), 1).SetCellPadding(4f, 3f);
        Table byCell = new Table().SetTableData(cells, 1);
        Table plain = new Table().SetTableData(PaddingRows(font), 1);
        foreach (Table table in new Table[] {byTable, byCell, plain}) {
            table.SetColumnWidth(0, 60f).SetColumnWidth(1, 90f);
            table.SetLocation(20f, 20f);
        }
        float[] a = byTable.DrawOn(new Page(pdf, Letter.PORTRAIT));
        float[] b = byCell.DrawOn(new Page(pdf, Letter.PORTRAIT));
        float[] c = plain.DrawOn(new Page(pdf, Letter.PORTRAIT));
        Assert.Equal(b, a);
        Assert.True(a[1] > c[1]);
        // Where the four ports end it, the same in each
        Assert.Equal(new float[] {170f, 123.23201f}, a);
    }

    [Fact]
    public void TheLinesOfAWrappedCellAreEvenlyApartWithItsPadding() {
        // With 8 points over and under the text, the 8 under it were between
        // the first two lines of a wrapped cell, and its last line had NewCell's
        // 2 (the review of 9 October 2026). The lines are 2 apart, as the rows
        // of a wrap are, and the 8 are over the first and under the last.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> {new Cell(font, "a"),
                    new Cell(font, "a note long enough to wrap to four lines or more of text")},
        };
        Table table = new Table().SetTableData(data, 0);
        table.SetColumnWidth(0, 50f);
        table.SetColumnWidth(1, 60f);
        table.SetCellPadding(4f, 8f);
        table.SetLocation(20f, 20f);
        table.DrawOn(new Page(pdf, Letter.PORTRAIT));
        float[] heights = (float[]) typeof(Table).GetField("heights",
                System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(table);
        Assert.True(heights.Length >= 4, heights.Length + " rows");
        float line = heights[1] - 2f;   // A middle line: none over it, 2 under it
        TestSupport.AssertNear(line + 8f + 2f, heights[0], 0.001f, "the first line");
        for (int r = 1; r < heights.Length - 1; r++) {
            TestSupport.AssertNear(line + 2f, heights[r], 0.001f, "a middle line");
        }
        TestSupport.AssertNear(line + 8f, heights[heights.Length - 1], 0.001f, "the last line");
    }

    [Fact]
    public void DrawingLeavesTheCellsAsTheyWere() {
        // Drawing a table leaves the caller's cells as they were: a long text
        // was cut to its first line in the cell, and a table made again of the
        // cells lost the rest (review of 11 October 2026, #12).
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string longText = string.Concat(System.Linq.Enumerable.Repeat("a long text that wraps over several lines ", 4));
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> {new Cell(font, "Header")},
            new List<Cell> {new Cell(font, longText)},
        };
        Table table = new Table().SetTableData(data, 1);
        table.SetColumnWidth(0, 80f);
        table.SetLocation(20f, 20f);
        table.DrawOn(new Page(pdf, Letter.PORTRAIT));
        Assert.Equal(longText, data[1][0].GetText());
    }

    [Fact]
    public void DrawingLeavesTheTextBlockAndTheMarkerWhereTheyWere() {
        // Drawing a table leaves the text block and the marker of a cell where the
        // caller put them: it moved them to where the cell drew them (review of
        // 12 October 2026, R22).
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        TextBlock textBlock = new TextBlock(font, "a text block in a cell");
        textBlock.SetLocation(50f, 60f);
        Point point = new Point(5f, 5f);
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> {new Cell(font, "Header")},
            new List<Cell> {new Cell(font, "").SetTextBlock(textBlock)},
            new List<Cell> {new Cell(font, "marked").SetMarker(point, Alignment.LEFT)},
        };
        Table table = new Table().SetTableData(data, 1);
        table.SetColumnWidth(0, 120f);
        table.SetLocation(200f, 300f);
        table.DrawOn(new Page(pdf, Letter.PORTRAIT));
        Assert.Equal(50f, textBlock.x);
        Assert.Equal(60f, textBlock.y);
        Assert.Equal(5f, point.GetX());
        Assert.Equal(5f, point.GetY());
    }

    // AutoAdjustColumnWidths measures the cells of a row longer than the
    // first: it sized the widths from the first row and indexed past them
    // (review of 11 October 2026, #17).
    [Fact]
    public void AutoAdjustColumnWidthsMeasuresARowLongerThanTheFirst() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> {new Cell(font, "a"), new Cell(font, "b")},
            new List<Cell> {new Cell(font, "a"), new Cell(font, "b"), new Cell(font, "a wide third cell")},
        };
        new Table().SetTableData(data, 1).AutoAdjustColumnWidths();
        Assert.True(data[1][2].GetWidth() > data[1][0].GetWidth(),
                "the third cell is " + data[1][2].GetWidth() + " wide, the first " + data[1][0].GetWidth());
    }

    // A table whose first row is empty is drawn: its rows are completed from
    // the first row that has cells, and the empty row was drawn from its first
    // cell; rows of no cells draw nothing, as no rows do (review of 11 October
    // 2026, #18). Where Go's index went past the empty row, C# drew nothing of
    // the table, so the cell of the first data set is looked for on its page.
    [Fact]
    public void AnEmptyFirstRowIsDrawn() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<List<Cell>>> dataSets = new List<List<List<Cell>>> {
            new List<List<Cell>> {new List<Cell>(), new List<Cell> {new Cell(font, "a")}},
            new List<List<Cell>> {new List<Cell>()},
            new List<List<Cell>> {new List<Cell>(), new List<Cell>()},
        };
        foreach (List<List<Cell>> data in dataSets) {
            Table table = new Table().SetTableData(data, 1);
            table.SetLocation(20f, 20f);
            Page page = new Page(pdf, Letter.PORTRAIT);
            table.DrawOn(page);
            table.AutoAdjustColumnWidths();
            if (data.Count == 2 && data[1].Count > 0) {
                Assert.Contains("<" + TestSupport.Hex("a") + ">", TestSupport.Content(page));
            }
        }
    }

    // A cell's word too wide for its column breaks at a soft hyphen, the line
    // ending with a hyphen (review of 11 October 2026, #21).
    [Fact]
    public void ACellBreaksAWordAtASoftHyphen() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        Cell cell = new Cell(font, TextBlockTest.SoftHyphenWord);
        cell.SetWidth(TextBlockTest.SoftHyphenWidth(font));
        cell.SetLeftPadding(0f);
        cell.SetRightPadding(0f);
        List<string> lines = new List<string>();
        foreach (string line in new Table().WrapCellText(new List<Cell> {cell}, 0)) {
            lines.Add(line.Replace("\u00ad", ""));
        }
        Assert.True(lines.Count >= 2 && lines[0] == "Donaudampf-", "the lines [" + string.Join("|", lines) + "]");
        Assert.Equal("Donaudampfschifffahrt", string.Join("", lines).Replace("-", ""));
    }

    // A row drawn whole that fits a page from its top, but not under the
    // first-page top margin, goes on the next page: it was refused, though the
    // next page had room for it (review of 17 October 2026).
    [Fact]
    public void ARowDrawnWholeGoesOnTheNextPageWhenTheFirstHasNoRoom() {
        int moved = 0;
        for (int words = 40; words <= 70; words++) {
            if (!DrawsWhole(words, 0f)) {
                continue;
            }
            Assert.True(DrawsWhole(words, 400f), "the row of " + words + " words is refused under the margin");
            moved++;
        }
        Assert.True(moved > 0 && moved < 31, "the rows tried are of every height: " + moved);
    }

    private static bool DrawsWhole(int words, float firstPageTopMargin) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < words; i++) {
            text.Append("word").Append(i).Append(' ');
        }
        Cell cell = new Cell(font, "");
        cell.SetTextBlock(new TextBlock(font, text.ToString()));
        cell.SetWidth(70f);
        List<List<Cell>> data = new List<List<Cell>> { new List<Cell> { cell } };
        Table table = new Table().SetTableData(data, 0).SetLocation(50f, 50f).SetBottomMargin(30f);
        if (firstPageTopMargin > 0f) {
            table.SetFirstPageTopMargin(firstPageTopMargin);
        }
        List<Page> pages = new List<Page>();
        try {
            table.DrawOn(pdf, pages, Letter.PORTRAIT);
            pdf.AddPages(pages);
            pdf.Complete();
            return true;
        } catch (InvalidOperationException) {
            return false;
        }
    }

    // A row or column that is not there is the port's error, not a panic: a
    // SetVisibleColumns past the last column left rows of no cells, which panicked
    // when they were drawn (the review of 30 October 2026, E7 and G9).
    [Fact]
    public void AWrongIndexIsAnError() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> {new Cell(font, "a")}, new List<Cell> {new Cell(font, "b")}
        };
        Table table = new Table().SetTableData(data, 1);
        Assert.Throws<ArgumentException>(() => table.SetVisibleColumns(5));
        Assert.Throws<ArgumentException>(() => table.SetVisibleColumns(-1));
        Assert.Throws<ArgumentException>(() => table.SetVisibleColumns());
        Assert.Throws<ArgumentOutOfRangeException>(() => table.SetColumnWidth(-1, 10f));
        Assert.Throws<ArgumentOutOfRangeException>(() => table.SetTextColorInRow(-1, 0));
        Assert.Throws<ArgumentOutOfRangeException>(() => table.GetRow(5));
        Assert.Throws<ArgumentOutOfRangeException>(() => table.GetCellAt(0, 5));
    }

    // The width and the percentages take effect whichever comes first, the data
    // or they: given before the data, they were lost (the review of 30 October
    // 2026, E8).
    [Fact]
    public void AWidthSetBeforeTheDataIsKept() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        List<List<Cell>> data = new List<List<Cell>> {new List<Cell> {new Cell(font, "a"), new Cell(font, "b")}};
        Table table = new Table().SetColumnWidthsInPercent(25f, 75f).SetWidth(400f).SetTableData(data, 0);
        Assert.Equal(100f, table.GetColumnWidth(0), 3);
        Assert.Equal(300f, table.GetColumnWidth(1), 3);
    }

    // A negative number of header rows is refused: -1 was the value of a
    // table drawn whole, and the table drew nothing, with no error.
    [Fact]
    public void ANegativeNumberOfHeaderRowsIsRefused() {
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> { new Cell(font, "a"), new Cell(font, "b") } };
        ArgumentException e = Assert.Throws<ArgumentException>(() => new Table().SetTableData(data, -1));
        Assert.Equal("The number of header rows cannot be negative.", e.Message);
    }
}
}

/*
 * BigTableTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text.RegularExpressions;
using System.Text;
using Xunit;

namespace PDFjet.NET {
public sealed class BigTableTest : IDisposable {
    private readonly TestSupport.TempDir tempDir = new TestSupport.TempDir();

    public void Dispose() {
        tempDir.Dispose();
    }

    internal static readonly string[] Header = {"Name", "City", "Total"};

    // A hundred rows, with a delimiter inside a quoted field, and a short row
    // in the middle, which is skipped.
    internal static List<string[]> Rows() {
        List<string[]> rows = new List<string[]>();
        for (int i = 0; i < 100; i++) {
            if (i == 90) {
                rows.Add(new string[] {"short"});
            }
            rows.Add(new string[] {"n" + i, "City, " + i, i + ".5"});
        }
        return rows;
    }

    private static List<Page> Draw(BigTable table) {
        table.SetLocation(10f, 10f);
        table.Complete();
        return table.GetPages();
    }

    // The rows as a delimited file, with the fields that hold a comma quoted.
    private static string Csv() {
        StringBuilder csv = new StringBuilder("Name,City,Total\n");
        foreach (string[] row in Rows()) {
            csv.Append(row.Length == 1 ? row[0] : row[0] + ",\"" + row[1] + "\"," + row[2]).Append('\n');
        }
        return csv.ToString();
    }

    [Fact]
    public void RowsFromMemoryDrawWhatTheSameFileDraws() {
        string file = tempDir.Write("rows.csv", Encoding.UTF8.GetBytes(Csv()));

        PDF pdf1 = TestSupport.NewPDF();
        Font font1 = TestSupport.Helvetica(pdf1);
        List<Page> filePages = Draw(new BigTable(pdf1, font1, font1, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(file, ","));

        PDF pdf2 = TestSupport.NewPDF();
        Font font2 = TestSupport.Helvetica(pdf2);
        List<Page> memoryPages = Draw(new BigTable(pdf2, font2, font2, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(Header, Rows()));

        // A page releases its content when it is written, so the last page is
        // compared, which also shows the column widths of the first pass.
        Assert.Equal(2, filePages.Count);
        Assert.Equal(2, memoryPages.Count);
        string last = TestSupport.Content(memoryPages[1]);
        Assert.Equal(TestSupport.Content(filePages[1]), last);
        Assert.Contains(TestSupport.Hex("Name"), last);
        Assert.Contains(TestSupport.Hex("n99"), last);
        Assert.DoesNotContain(TestSupport.Hex("short"), last);
    }

    [Fact]
    public void ChosenColumnsAreDrawnInTheirOrder() {
        string file = tempDir.Write("rows.csv", Encoding.UTF8.GetBytes(Csv()));
        List<string[]> rows = Rows();
        rows.Insert(95, new string[] {"n95b", "x"});    // No third field, so it is skipped

        PDF pdf1 = TestSupport.NewPDF();
        Font font1 = TestSupport.Helvetica(pdf1);
        List<Page> filePages = Draw(new BigTable(pdf1, font1, font1, Letter.PORTRAIT)
                .SetColumns(2, 0).SetTableData(file, ","));
        PDF pdf2 = TestSupport.NewPDF();
        Font font2 = TestSupport.Helvetica(pdf2);
        List<Page> memoryPages = Draw(new BigTable(pdf2, font2, font2, Letter.PORTRAIT)
                .SetColumns(2, 0).SetTableData(Header, rows));

        Assert.Equal(2, memoryPages.Count);
        string last = TestSupport.Content(memoryPages[1]);
        Assert.Equal(TestSupport.Content(filePages[1]), last);
        Assert.True(last.IndexOf(TestSupport.Hex("Total")) < last.IndexOf(TestSupport.Hex("Name")));
        Assert.Contains(TestSupport.Hex("n99"), last);
        Assert.DoesNotContain(TestSupport.Hex("City"), last);
        Assert.DoesNotContain(TestSupport.Hex("n95b"), last);
    }

    [Fact]
    public void ANegativeColumnIndexIsRefused() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT);
        ArgumentException e = Assert.Throws<ArgumentException>(() => table.SetColumns(1, -1));
        Assert.Equal("A column index cannot be negative.", e.Message);
    }

    // A table of the first five rows on one page, drawn after the change.
    private static string DrawSmall(PDF pdf, Action<BigTable> change) {
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(Header, Rows().GetRange(0, 5));
        change(table);
        List<Page> pages = Draw(table);
        Assert.Single(pages);
        return TestSupport.Content(pages[0]);
    }

    [Fact]
    public void TheVerticalLinesCanBeLeftOut() {
        // The lines between the columns and at the sides, one for each of the
        // three columns and one more, are left out, and the lines between the
        // rows are drawn as before. The lines of a page are one path.
        string all = DrawSmall(TestSupport.NewPDF(), table => {});
        string rows = DrawSmall(TestSupport.NewPDF(), table => table.SetVerticalLines(false));
        Assert.Equal(Count(all, " m\n") - 4, Count(rows, " m\n"));
        Assert.True(Count(rows, " m\n") > 0, "the lines between the rows are drawn");
        Assert.Equal(1, Count(rows, "\nS\n"));
        Assert.Equal(all, DrawSmall(TestSupport.NewPDF(), table => table.SetVerticalLines(true)));
    }

    [Fact]
    public void AnEmptyFieldDrawsNoText() {
        // Three rows of three fields, the middle one of the second row empty:
        // the header's three texts, eight of the rows' and the footer's, and
        // no text object for the empty field, which drew one and showed
        // nothing.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<string[]> rows = new List<string[]> {
            new string[] {"a", "b", "c"}, new string[] {"d", "", "f"}, new string[] {"g", "h", "i"}};
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(new string[] {"Name", "City", "Total"}, rows);
        string content = TestSupport.Content(Draw(table)[0]);
        Assert.Equal(3 + 8 + 1, Count(content, "BT\n"));
    }

    [Fact]
    public void TheShadingAndTheBorderColorsCanBeChangedOrLeftOut() {
        string defaults = DrawSmall(TestSupport.NewPDF(), table => {});
        Assert.Contains("0.94 0.94 0.94 rg\n", defaults);
        Assert.Contains("0.69 0.69 0.69 RG\n", defaults);
        Assert.Contains(" re\nf\n", defaults);     // A shaded row is one rectangle

        string colored = DrawSmall(TestSupport.NewPDF(),
                table => table.SetShadingColor(0xFF0000).SetBorderColor(new float[] {0f, 0f, 1f}));
        Assert.Contains("1 0 0 rg\n", colored);
        Assert.Contains("0 0 1 RG\n", colored);
        Assert.DoesNotContain("0.94 0.94 0.94 rg", colored);
        Assert.DoesNotContain("0.69 0.69 0.69 RG", colored);

        string plain = DrawSmall(TestSupport.NewPDF(),
                table => table.SetShadingColor(Color.transparent).SetBorderColor((float[]) null));
        Assert.DoesNotContain("\nf\n", plain);
        Assert.DoesNotContain("\nS\n", plain);
        Assert.Contains(TestSupport.Hex("n4"), plain);
    }

    [Fact]
    public void ThePaddingCanBeSetAfterTheData() {
        string content = DrawSmall(TestSupport.NewPDF(), table => table.SetPadding(10f));
        Assert.Contains("BT\n20 ", content);    // The location is 10, 10
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        ArgumentException e = Assert.Throws<ArgumentException>(
                () => new BigTable(pdf, font, font, Letter.PORTRAIT).SetPadding(-1f));
        Assert.Equal("The padding cannot be negative.", e.Message);
    }

    [Fact]
    public void TheFooterCanHaveItsOwnTextAndFontOrBeLeftOut() {
        PDF pdf = TestSupport.NewPDF();
        Font big = TestSupport.Helvetica(pdf).SetSize(20f);
        string custom = DrawSmall(pdf, table => table.SetFooter("{page}/{pages}", big));
        Assert.Contains(TestSupport.Hex("1/1"), custom);
        Assert.Contains(" 20 Tf\n", custom);

        string none = DrawSmall(TestSupport.NewPDF(), table => table.SetFooter(null, null));
        string defaults = DrawSmall(TestSupport.NewPDF(), table => {});
        Assert.StartsWith(none, defaults);
        Assert.True(defaults.Length > none.Length);
    }

    [Fact]
    public void TheVerticalPaddingMakesTallerRowsOnMorePages() {
        // The rows are taller by the padding above and below their text, so
        // the table takes more pages, and the footer counts them all.
        int[] counts = new int[2];
        float[] paddings = {0f, 3f};
        for (int i = 0; i < 2; i++) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT)
                    .SetNumberOfColumns(3).SetTableData(Header, Rows())
                    .SetVerticalPadding(paddings[i]).SetFooter("{page}/{pages}", null);
            List<Page> pages = Draw(table);
            counts[i] = pages.Count;
            string last = TestSupport.Content(pages[pages.Count - 1]);
            Assert.Contains(TestSupport.Hex(counts[i] + "/" + counts[i]), last);
            Assert.Contains(TestSupport.Hex("n99"), last);
        }
        Assert.True(counts[1] > counts[0], counts[0] + " pages, then " + counts[1]);
        // 0 is the table as it was.
        Assert.Equal(DrawSmall(TestSupport.NewPDF(), table => {}),
                DrawSmall(TestSupport.NewPDF(), table => table.SetVerticalPadding(0f)));
        foreach (float bad in new float[] {-1f, float.NaN, float.PositiveInfinity}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            ArgumentException e = Assert.Throws<ArgumentException>(
                    () => new BigTable(pdf, font, font, Letter.PORTRAIT).SetVerticalPadding(bad));
            Assert.Equal("The vertical padding must be a number, 0 or more.", e.Message);
        }
    }

    [Fact]
    public void TheHeaderCanHaveAColorOfItsOwn() {
        // With no shading, the header alone is filled, in its color.
        string header = DrawSmall(TestSupport.NewPDF(),
                table => table.SetShadingColor(Color.transparent).SetHeaderColor(0xFF0000));
        Assert.Contains("1 0 0 rg\n", header);
        Assert.Equal(1, Count(header, "\nf\n"));
        // With the shading, the rows under it are shaded as before.
        string shaded = DrawSmall(TestSupport.NewPDF(), table => table.SetHeaderColor(0xFF0000));
        string defaults = DrawSmall(TestSupport.NewPDF(), table => {});
        Assert.Equal(Count(defaults, "\nf\n"), Count(shaded, "\nf\n"));
        Assert.Contains("1 0 0 rg\n", shaded);
        Assert.Contains("0.94 0.94 0.94 rg\n", shaded);
        // Color.transparent is the table as it was.
        Assert.Equal(defaults, DrawSmall(TestSupport.NewPDF(), table => table.SetHeaderColor(Color.transparent)));
    }

    [Fact]
    public void TheFooterCanBeSmallerThanItsFont() {
        string small = DrawSmall(TestSupport.NewPDF(), table => table.SetFooterFontSize(7f));
        string defaults = DrawSmall(TestSupport.NewPDF(), table => {});
        Assert.Contains(" 7 Tf\n", small);
        Assert.DoesNotContain(" 7 Tf\n", defaults);
        foreach (float bad in new float[] {0f, -8f, float.NaN, float.PositiveInfinity}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            ArgumentException e = Assert.Throws<ArgumentException>(
                    () => new BigTable(pdf, font, font, Letter.PORTRAIT).SetFooterFontSize(bad));
            Assert.Equal("The size of the footer must be a number more than 0.", e.Message);
        }
    }

    [Fact]
    public void TheFooterCanSitAtTheBottomMargin() {
        // The baseline of the footer is the offset above the bottom of the
        // page, y = 30 in the coordinates of the PDF.
        string raised = DrawSmall(TestSupport.NewPDF(), table => table.SetFooterOffset(30f));
        string defaults = DrawSmall(TestSupport.NewPDF(), table => {});
        Assert.Contains(" 30 Td\n", raised);
        Assert.DoesNotContain(" 30 Td\n", defaults);
        foreach (float bad in new float[] {-1f, float.NaN, float.PositiveInfinity}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            ArgumentException e = Assert.Throws<ArgumentException>(
                    () => new BigTable(pdf, font, font, Letter.PORTRAIT).SetFooterOffset(bad));
            Assert.Equal("The offset of the footer must be a number, 0 or more.", e.Message);
        }
    }

    [Fact]
    public void LineBreaksInFieldsAreDrawnAsSpaces() {
        string file = tempDir.Write("breaks.csv", Encoding.UTF8.GetBytes(
                "Name,City,Total\n\"n\n0\",\"City\r\n0\",1\nn1,City 1,2\n"));
        PDF pdf1 = TestSupport.NewPDF();
        Font font1 = TestSupport.Helvetica(pdf1);
        List<Page> fromFile = Draw(new BigTable(pdf1, font1, font1, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(file, ","));

        PDF pdf2 = TestSupport.NewPDF();
        Font font2 = TestSupport.Helvetica(pdf2);
        List<string[]> rows = new List<string[]> {new string[] {"n\r0", "City\r\n0", "1"}, new string[] {"n1", "City 1",
                "2"}};
        List<Page> fromMemory = Draw(new BigTable(pdf2, font2, font2, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(Header, rows));

        PDF pdf3 = TestSupport.NewPDF();
        Font font3 = TestSupport.Helvetica(pdf3);
        List<string[]> spaces = new List<string[]> {new string[] {"n 0", "City 0", "1"}, new string[] {"n1", "City 1",
                "2"}};
        List<Page> withSpaces = Draw(new BigTable(pdf3, font3, font3, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(Header, spaces));

        Assert.Single(fromFile);
        Assert.Equal(TestSupport.Content(withSpaces[0]), TestSupport.Content(fromFile[0]));
        Assert.Equal(TestSupport.Content(withSpaces[0]), TestSupport.Content(fromMemory[0]));
    }

    [Fact]
    public void TheRowsAreReadTwiceAndDisposed() {
        List<string[]> rows = Rows();
        int opened = 0;
        int disposed = 0;
        IEnumerable<string[]> Source() {
            opened++;
            try {
                foreach (string[] row in rows) {
                    yield return row;
                }
            } finally {
                disposed++;
            }
        }
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Draw(new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(3).SetTableData(Header, Source()));
        Assert.Equal(2, opened);
        Assert.Equal(2, disposed);
    }

    [Fact]
    public void AHeaderWithFewerFieldsThanColumnsIsRefused() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(4);
        ArgumentException e = Assert.Throws<ArgumentException>(() => table.SetTableData(Header, Rows()));
        Assert.Equal("The header does not have a field for every column.", e.Message);
    }
    // The number of times the text is in the string.
    private static int Count(string str, string text) {
        return str.Split(new string[] {text}, StringSplitOptions.None).Length - 1;
    }

    [Fact]
    public void IsTaggedAsATableInAPDFUADocument() {
        // The table is one Table element over all its pages: a TR for each
        // row, and a TH for each header field the first time the header is
        // drawn or a TD for each field of a row, each holding its own text.
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT);
        table.SetNumberOfColumns(3);
        table.SetTableData(Header, Rows());
        List<Page> pages = Draw(table);
        Assert.Equal(2, pages.Count);
        // The header that repeats on the second page is an artifact, and the
        // shading and the lines of every page are artifacts too.
        string content = TestSupport.Latin1(pages[1].GetContent());
        Assert.True(content.IndexOf(TestSupport.Hex("Name")) < content.IndexOf("BDC\n"), content);
        Assert.True(content.IndexOf("/Artifact BMC\n") < content.IndexOf(TestSupport.Hex("Name")), content);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, Count(raw, "/S /Table\n"));
        // The 100 rows of the data, and the header row of the first page.
        Assert.Equal(101, Count(raw, "/S /TR\n"));
        Assert.Equal(3, Count(raw, "/S /TH\n"));
        Assert.Equal(300, Count(raw, "/S /TD\n"));
        // A cell holds the text itself and has no paragraph under it.
        Assert.Equal(0, Count(raw, "/S /P\n"));
        Assert.Equal(3, Count(raw, "/A <</O /Table /Scope /Column>>"));
    }

    [Fact]
    public void IsNotTaggedInADocumentThatIsNotPDFUA() {
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT);
        table.SetNumberOfColumns(3);
        table.SetTableData(Header, Rows());
        Draw(table);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        foreach (string text in new string[] {"/S /Table\n", "/S /TR\n", "BDC\n", "/Artifact BMC\n"}) {
            Assert.Equal(0, Count(raw, text));
        }
    }

    // The x coordinate and the length of the text the page draws, in order.
    private static List<float[]> TextPositions(Page page) {
        List<float[]> list = new List<float[]>();
        foreach (Match m in Regex.Matches(TestSupport.Latin1(page.GetContent()),
                @"([-0-9.]+) [-0-9.]+ Td\n(?:/F\d+ [0-9.]+ Tf\n)?<([0-9A-F]*)> Tj")) {
            list.Add(new float[] {
                    float.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture),
                    m.Groups[2].Value.Length / 4f});
        }
        return list;
    }

    [Fact]
    public void TheAlignmentOfAColumnTheTableDoesNotHaveIsRefused() {
        // The alignment of a column was written into the array of them
        // whatever the column was, and there is no array before SetTableData.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(2);
        Assert.Equal("The table has no column 0: set the alignment of a column after SetTableData.",
                Assert.Throws<ArgumentException>(() => table.SetTextAlignment(0, Alignment.RIGHT)).Message);
        table.SetTableData(new string[] {"A", "B"}, Rows());
        table.SetTextAlignment(1, Alignment.RIGHT);
        Assert.Equal("The table has no column 2: set the alignment of a column after SetTableData.",
                Assert.Throws<ArgumentException>(() => table.SetTextAlignment(2, Alignment.RIGHT)).Message);
    }

    [Fact]
    public void AColumnIsAsWideAsTheFontOfEachRowDrawsIt() {
        // The columns were measured with the header font whatever font a row
        // was drawn with, so a body font wider than the header font ran over
        // the column on its right.
        PDF pdf = TestSupport.NewPDF();
        Font f1 = new Font(pdf, CoreFont.HELVETICA_BOLD).SetSize(8f);
        Font f2 = new Font(pdf, CoreFont.HELVETICA).SetSize(14f);
        BigTable table = new BigTable(pdf, f1, f2, Letter.PORTRAIT);
        table.SetNumberOfColumns(2);
        List<string[]> rows = new List<string[]>();
        rows.Add(new string[] {"wwww", "xx"});
        table.SetTableData(new string[] {"A", "B"}, rows);
        table.SetLocation(50f, 50f);
        table.SetFooter(null, null);
        table.Complete();

        List<float[]> positions = TextPositions(table.GetPages()[0]);
        Assert.Equal(4, positions.Count);
        // The header "A" ends before "B" starts, and so does the row under it.
        Assert.True(positions[0][0] + f1.StringWidth("A") <= positions[1][0],
                "the header runs into the next column");
        Assert.True(positions[2][0] + f2.StringWidth("wwww") <= positions[3][0],
                "the row runs into the next column");
    }

    // Most of the values of a column decide its alignment, empty ones aside: a
    // price of N/A or none leaves the prices on the right, and 500, a model of
    // a car, is with the models. Half of them are not most.
    [Fact]
    public void AColumnMostOfWhoseValuesAreNumbersIsAlignedToTheRight() {
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, CoreFont.HELVETICA);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(3);
        List<string[]> rows = new List<string[]>();
        rows.Add(new string[] {"N/A", "Panda", "7"});
        rows.Add(new string[] {"", "500", "A"});
        rows.Add(new string[] {"12.50", "Tipo", ""});
        rows.Add(new string[] {"(3)", "", " "});
        table.SetTableData(new string[] {"Price", "Model", "Half"}, rows);
        table.SetColumnWidths(200f, 100f, 100f);
        table.SetLocation(50f, 50f);
        table.SetFooter(null, null);
        table.Complete();

        List<float[]> positions = TextPositions(table.GetPages()[0]);
        TestSupport.AssertNear(248f, positions[0][0] + font.StringWidth("Price"), 0.01f);
        TestSupport.AssertNear(248f, positions[3][0] + font.StringWidth("N/A"), 0.01f);
        TestSupport.AssertNear(252f, positions[1][0], 0.01f);
        TestSupport.AssertNear(352f, positions[2][0], 0.01f);
    }

    // A column set to CENTER has its text centered between the paddings, in
    // the header and the rows, wrapped or not: the middle of each text is the
    // middle of the column. Only RIGHT was looked at, so a centered column was
    // drawn on the left (the review of 12 December 2026).
    [Fact]
    public void ACenteredColumnIsCentered() {
        foreach (bool wrap in new bool[] {false, true}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = new Font(pdf, CoreFont.HELVETICA);
            BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT);
            table.SetNumberOfColumns(2);
            List<string[]> rows = new List<string[]>();
            rows.Add(new string[] {"a", "b"});
            rows.Add(new string[] {"abcd", "b"});
            table.SetTableData(new string[] {"A centered column", "B"}, rows);
            table.SetTextAlignment(0, Alignment.CENTER);
            table.SetWrapText(wrap);
            table.SetLocation(50f, 50f);
            table.SetFooter(null, null);
            table.Complete();

            List<float[]> positions = TextPositions(table.GetPages()[0]);
            Assert.Equal(6, positions.Count);
            float header = positions[0][0] + font.StringWidth("A centered column") / 2f;
            TestSupport.AssertNear(header, positions[2][0] + font.StringWidth("a") / 2f, 0.01f);
            TestSupport.AssertNear(header, positions[4][0] + font.StringWidth("abcd") / 2f, 0.01f);
        }
    }

    // A table of one column of the given text, drawn on a letter page in a
    // font wide enough that the text may not fit it.
    [Fact]
    public void TheColumnsCanBeGivenWidthsInPercent() {
        // The columns take the percentages of the table's width that
        // SetColumnWidthsInPercent gives them, the page less the margin on each
        // side, and a field wider than its column is cut to fit it; percentages that
        // are not one for each column, or a negative one, are refused.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, CoreFont.HELVETICA);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetWrapText(false);
        table.SetNumberOfColumns(3);
        table.SetColumnWidthsInPercent(20f, 30f, 50f);
        List<string[]> rows = new List<string[]>();
        rows.Add(new string[] {"A field far wider than a fifth of the width of the table", "b", "c"});
        table.SetTableData(new string[] {"A", "B", "C"}, rows);
        table.SetLocation(36f, 20f);
        table.SetFooter(null, null);
        table.Complete();
        Page page = table.GetPages()[0];
        // The vertical lines, 540 points of the table at 20, 30 and 50 percent.
        List<float> lines = new List<float>();
        foreach (Match m in new Regex("([-0-9.]+) [-0-9.]+ m").Matches(TestSupport.Content(page))) {
            lines.Add(float.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture));
        }
        foreach (float x in new float[] {36f, 144f, 306f, 576f}) {
            Assert.Contains(x, lines);
        }
        List<string> drawn = DrawnText(page);
        Assert.True(drawn.Count == 6 && drawn[3].EndsWith(" ...", StringComparison.Ordinal) && drawn[4] == "b",
                string.Join("|", drawn));
        Assert.True(font.StringWidth(drawn[3]) <= 108f - 4f, "the cut field is " + font.StringWidth(drawn[3]));

        foreach (float[] percents in new float[][] {new float[] {50f, 50f}, new float[] {20f, 30f, -50f}}) {
            BigTable refused = new BigTable(TestSupport.NewPDF(), font, font, Letter.PORTRAIT);
            refused.SetNumberOfColumns(3);
            Assert.Throws<ArgumentException>(() => refused.SetColumnWidthsInPercent(percents));
        }
    }

    [Fact]
    public void TheColumnsCanBeGivenWidthsInPoints() {
        // The columns take the widths in points that SetColumnWidths gives
        // them, as Table's cells do, and the table is as wide as their sum; a
        // field wider than its column is cut to fit it. Widths that are not one
        // for each column, or a negative one, are refused, and
        // SetColumnWidthsInPercent takes the place of the widths, as they take
        // the place of it.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, CoreFont.HELVETICA);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetWrapText(false);
        table.SetNumberOfColumns(3);
        table.SetColumnWidths(60f, 80f, 100f);
        List<string[]> rows = new List<string[]>();
        rows.Add(new string[] {"A field far wider than sixty points", "b", "c"});
        table.SetTableData(new string[] {"A", "B", "C"}, rows);
        table.SetLocation(36f, 20f);
        table.SetFooter(null, null);
        table.Complete();
        Page page = table.GetPages()[0];
        List<float> lines = new List<float>();
        foreach (Match m in new Regex("([-0-9.]+) [-0-9.]+ m").Matches(TestSupport.Content(page))) {
            lines.Add(float.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture));
        }
        foreach (float x in new float[] {36f, 96f, 176f, 276f}) {
            Assert.Contains(x, lines);
        }
        Assert.DoesNotContain(576f, lines);
        List<string> drawn = DrawnText(page);
        Assert.True(drawn[3].EndsWith(" ...", StringComparison.Ordinal), string.Join("|", drawn));
        Assert.True(font.StringWidth(drawn[3]) <= 60f - 4f, "the cut field is " + font.StringWidth(drawn[3]));

        foreach (float[] widths in new float[][] {new float[] {50f, 50f}, new float[] {20f, 30f, -50f}}) {
            BigTable refused = new BigTable(TestSupport.NewPDF(), font, font, Letter.PORTRAIT);
            refused.SetNumberOfColumns(3);
            Assert.Throws<ArgumentException>(() => refused.SetColumnWidths(widths));
        }

        // The percentages after the widths: the table is as wide as the page.
        PDF pdf2 = TestSupport.NewPDF();
        Font font2 = new Font(pdf2, CoreFont.HELVETICA);
        BigTable percent = new BigTable(pdf2, font2, font2, Letter.PORTRAIT);
        percent.SetNumberOfColumns(3);
        percent.SetColumnWidths(60f, 80f, 100f).SetColumnWidthsInPercent(20f, 30f, 50f);
        percent.SetTableData(new string[] {"A", "B", "C"}, rows);
        percent.SetLocation(36f, 20f);
        percent.SetFooter(null, null);
        percent.Complete();
        Assert.Contains("\n576 ", TestSupport.Content(percent.GetPages()[0]));
    }

    [Fact]
    public void TheLineAboveTheHeaderCanBeLeftOut() {
        // SetTopLine(false) leaves out the line above the header, and only it.
        string all = DrawSmall(TestSupport.NewPDF(), table => {});
        string rows = DrawSmall(TestSupport.NewPDF(), table => table.SetTopLine(false));
        Assert.Equal(Count(all, " m\n") - 1, Count(rows, " m\n"));
        // The table starts at y = 10, the top of the page 792: its top line at 782
        Assert.True(all.Contains(" 782 m\n") && !rows.Contains(" 782 m\n"), rows);
        Assert.Equal(all, DrawSmall(TestSupport.NewPDF(), table => table.SetTopLine(true)));
    }

    [Fact]
    public void TheCornersAreClosed() {
        // The lines close the corners as a Table's do: a horizontal line
        // starts half the width of the pen, 0.25 points, left of the table, and
        // a vertical line runs 0.25 points past its top.
        string content = DrawSmall(TestSupport.NewPDF(), table => {});
        Assert.Contains("\n9.75 782 m\n", content);
        Assert.Contains("\n10 782.25 m\n", content);
    }

    private static BigTable TooWide(PDF pdf, Font font, string text) {
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetWrapText(false);
        table.SetNumberOfColumns(1);
        List<string[]> rows = new List<string[]>();
        rows.Add(new string[] {text});
        table.SetTableData(new string[] {"Header"}, rows);
        table.SetLocation(0f, 20f);
        table.SetFooter(null, null);
        table.Complete();
        return table;
    }

    // The strings the page draws, in the order they are drawn.
    internal static List<string> DrawnText(Page page) {
        List<string> list = new List<string>();
        foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(
                        TestSupport.Latin1(page.GetContent()), @"<([0-9A-F]*)> Tj")) {
            list.Add(TestSupport.Unhex(m.Groups[1].Value));
        }
        return list;
    }

    [Fact]
    public void ATableTooWideForItsPageIsCutBackToItAndSaysSo() {
        // The columns of a table are as wide as their widest field, which can
        // come to more than the page holds; the last of them were drawn off
        // the right edge, where they are lost. They are cut back to the page
        // now, and a field that was cut ends in " ..." to say it was.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, CoreFont.HELVETICA).SetSize(24f);
        string text = "A string that is far too long to fit across the width of a letter page";
        BigTable table = TooWide(pdf, font, text);
        Page page = table.GetPages()[0];
        List<string> drawn = DrawnText(page);
        Assert.Equal(2, drawn.Count);
        Assert.EndsWith(" ...", drawn[1]);
        Assert.StartsWith(drawn[1].Substring(0, drawn[1].Length - 4), text);
        // What is drawn fits the page, which the whole of the text does not.
        Assert.True(font.StringWidth(text) > Letter.PORTRAIT.GetWidth(), "the text fits the page");
        Assert.True(font.StringWidth(drawn[1]) <= Letter.PORTRAIT.GetWidth(),
                "the text drawn does not fit the page");
        // And the vertical lines of the table are on the page with it.
        foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(
                        TestSupport.Content(page), "([-0-9.]+) [-0-9.]+ m")) {
            Assert.True(float.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture)
                    <= Letter.PORTRAIT.GetWidth(), "a line of the table is off the page");
        }
    }

    [Fact]
    public void ATableThatFitsItsPageIsNotCut() {
        // Nothing is measured or cut when the columns fit, and no field of a
        // table that fits ends in the mark of one that was cut.
        PDF pdf = TestSupport.NewPDF();
        Font font = new Font(pdf, CoreFont.HELVETICA).SetSize(24f);
        string text = "Short enough";
        BigTable table = TooWide(pdf, font, text);
        Assert.Equal(new List<string> {"Header", text}, DrawnText(table.GetPages()[0]));
    }

    [Fact]
    public void TheCellOfACutFieldKeepsTheWholeOfItsText() {
        // A field the page was too narrow for is drawn cut, but a reader is
        // read the whole of it: the cell of the structure tree keeps it.
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = new Font(pdf, CoreFont.HELVETICA).SetSize(24f);
        string text = "A string that is far too long to fit across the width of a letter page";
        BigTable table = TooWide(pdf, font, text);   // Its pages are added as they are drawn.
        // The content of a page is written out and let go by Complete().
        List<string> drawn = DrawnText(table.GetPages()[0]);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        // An Alt is written as the UTF-16 of the text, after a byte order mark.
        StringBuilder alt = new StringBuilder();
        foreach (byte b in Encoding.BigEndianUnicode.GetBytes("﻿" + text)) {
            alt.Append(b.ToString("x2"));
        }
        Assert.Contains("/Alt <" + alt + ">", raw);
        Assert.True(drawn[1].EndsWith(" ...") && drawn[1] != text, drawn[1]);
    }

    [Fact]
    public void CanStartOnAPageWithAHeadingAboveIt() {
        // The first page is the one given, with the table under what is on it;
        // the next pages are new, and the footer counts them all.
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = TestSupport.Helvetica(pdf);
        Page first = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Heading").SetLocation(10f, 20f).DrawOn(first);
        List<Page> pages = Draw(new BigTable(pdf, font, font, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(Header, Rows()).SetFirstPage(first, 500f));
        Assert.True(pages.Count >= 2, pages.Count + " pages");
        Assert.Same(first, pages[0]);
        string last = "Page " + pages.Count + " of " + pages.Count;
        Assert.Contains(TestSupport.Hex(last), TestSupport.Content(pages[pages.Count - 1]));
        // The page given is a page of the PDF once, not a new one as well.
        pdf.Complete();
        Assert.Contains("/Count " + pages.Count + "\n", TestSupport.Latin1(stream.ToArray()));
        // Without a first page, the rows fit on fewer pages.
        PDF pdf2 = TestSupport.NewPDF();
        Font font2 = TestSupport.Helvetica(pdf2);
        List<Page> plain = Draw(new BigTable(pdf2, font2, font2, Letter.PORTRAIT)
                .SetNumberOfColumns(3).SetTableData(Header, Rows()));
        Assert.True(plain.Count < pages.Count, pages.Count
                + " pages from a y of 500 on the first page, and " + plain.Count + " from the top");
    }

    // A table of three columns, which Fill gives a field wider than its
    // column in the first and the third, and a fourth field in each row.
    private static BigTable EdgeTable(PDF pdf) {
        Font font = new Font(pdf, CoreFont.HELVETICA);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT);
        table.SetNumberOfColumns(3);
        table.SetLocation(36f, 20f);
        table.SetFooter(null, null);
        return table;
    }

    private static BigTable Fill(BigTable table) {
        string wide = "A field far wider than a fifth of the width of the table";
        List<string[]> rows = new List<string[]>();
        rows.Add(new string[] {wide, "b", wide, "d"});
        return table.SetTableData(new string[] {"A", "B", "C", "D"}, rows);
    }

    [Fact]
    public void TheEdgeCasesOfColumnWidthsInPercent() {
        // The edge cases of SetColumnWidthsInPercent: the columns set again
        // after the percentages, fewer threw an IndexOutOfRangeException
        // (review of 12 October 2026, C4); a column too narrow for " ..." drew
        // it over the next column; the largest float as a share made the
        // widths infinite; a margin of half the page or more made widths of
        // less than nothing (T5).
        foreach (int columns in new int[] {2, 4}) {
            BigTable table = EdgeTable(TestSupport.NewPDF());
            table.SetColumnWidthsInPercent(20f, 30f, 50f);
            table.SetNumberOfColumns(columns);
            Exception e = Assert.Throws<ArgumentException>(() => Fill(table).Complete());
            Assert.Equal("The table has " + columns + " columns, and 3 percentages: give one for each column.",
                    e.Message);
        }
        BigTable narrow = EdgeTable(TestSupport.NewPDF());
        narrow.SetColumnWidthsInPercent(1f, 98f, 1f);
        Fill(narrow).Complete();
        Assert.DoesNotContain(" ...", DrawnText(narrow.GetPages()[0]));
        BigTable huge = EdgeTable(TestSupport.NewPDF());
        huge.SetColumnWidthsInPercent(float.MaxValue, 1f, 1f);
        Fill(huge).Complete();
        Assert.Contains("576 ", TestSupport.Content(huge.GetPages()[0]));
        BigTable margin = Fill(EdgeTable(TestSupport.NewPDF()));
        margin.SetColumnWidthsInPercent(20f, 30f, 50f);
        Exception refused = Assert.Throws<ArgumentException>(() => margin.SetLocation(400f, 20f));
        Assert.Equal("The margin of the table, its x, is half the width of the page or more: the columns have no room.",
                refused.Message);
    }

    // The pages are counted with the arithmetic of the drawing, rounded as it
    // rounds: at the bottom margin to the last bit, the count was a page off, and
    // the footer read "of 1" on two pages (the review of 30 October 2026, E6).
    [Fact]
    public void ThePagesAreCountedAsTheyAreDrawn() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<string[]> rows = new List<string[]> {
            new string[] {"a"}, new string[] {"b"}, new string[] {"c"}, new string[] {"d"}, new string[] {"e"}
        };
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(1)
                .SetTableData(new string[] {"Name"}, rows).SetVerticalPadding(0f).SetBottomMargin(649.968f);
        table.SetLocation(10f, 61.5f);
        table.Complete();
        List<Page> pages = table.GetPages();
        Assert.Equal(2, pages.Count);
        Assert.Contains(TestSupport.Hex("Page 2 of 2"), TestSupport.Content(pages[1]));
    }
}
}

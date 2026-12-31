/*
 * BigTableWrapTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;
using Xunit;

namespace PDFjet.NET {
// The tests of BigTable.SetWrapText, as those of bigtable_wrap_test.go.
public sealed class BigTableWrapTest {
    // Draws the rows in a table of the header's columns, with wrapping on or
    // off, and returns its pages.
    private static List<Page> WrapTable(PDF pdf, Font font, bool wrap, string[] header, List<string[]> rows,
            Action<BigTable> set) {
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(header.Length);
        table.SetTableData(header, rows);
        table.SetWrapText(wrap);
        set?.Invoke(table);
        table.SetLocation(20f, 20f);
        table.Complete();
        return table.GetPages();
    }

    // A text of n words of the random lengths.
    private static string Words(Random random, int n) {
        string[] words = new string[n];
        for (int i = 0; i < n; i++) {
            words[i] = new string((char) ('a' + random.Next(26)), 1 + random.Next(9));
        }
        return string.Join(" ", words);
    }

    private static string Repeat(string text, int count) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < count; i++) {
            sb.Append(text);
        }
        return sb.ToString();
    }

    [Fact]
    public void WrapOnATableThatFitsDrawsTheSameAsOff() {
        // Nothing wraps, and the rows and pages are where they were, byte for byte.
        List<string> Draw(bool wrap) {
            PDF pdf = TestSupport.NewPDF();
            List<string> content = new List<string>();
            foreach (Page page in WrapTable(pdf, TestSupport.Helvetica(pdf), wrap,
                    BigTableTest.Header, BigTableTest.Rows(), null)) {
                content.Add(TestSupport.Content(page));
            }
            return content;
        }
        Assert.Equal(Draw(false), Draw(true));
    }

    [Fact]
    public void ALongFieldWrapsWholeWithinItsColumn() {
        // Its words whole and in their order, no line wider than the column,
        // and nothing cut.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string text = "The quick brown fox jumps over the lazy dog, again and again, until the page "
                + "is far too narrow for the whole of the sentence on one line of the table.";
        List<string[]> rows = new List<string[]> { new string[] {"1", text, "2.5"} };
        List<Page> pages = WrapTable(pdf, font, true, new string[] {"No", "Description", "Total"}, rows, null);
        List<string> drawn = BigTableTest.DrawnText(pages[0]);
        // The header, then the row's three fields, the description on lines
        Assert.True(drawn.Count >= 6, string.Join("|", drawn));
        List<string> lines = drawn.GetRange(4, drawn.Count - 6);    // Before the total and the footer
        Assert.Equal(text, string.Join(" ", lines));
        float room = Letter.PORTRAIT.GetWidth() - 40f;
        foreach (string line in lines) {
            Assert.False(line.EndsWith(" ...", StringComparison.Ordinal), "a line was cut: " + line);
            Assert.True(font.StringWidth(line) <= room, "a line is wider than the table: " + line);
        }
    }

    [Fact]
    public void AWordLongerThanItsColumnIsBroken() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string word = Repeat("abcdefghij", 12);
        string[] lines = BigTable.Wrap(word, new BigTable.TextMeasure(font, null), 60f);
        Assert.True(lines.Length >= 2, string.Join("|", lines));
        Assert.Equal(word, string.Join("", lines));
        foreach (string line in lines) {
            Assert.True(font.StringWidth(line) <= 60f, "a piece is wider than the column: " + line);
        }
        // A column too narrow for one character still draws one on each line
        Assert.Equal(new string[] {"a", "b", "c"}, BigTable.Wrap("abc", new BigTable.TextMeasure(font, null), 0.5f));
        // Spaces are where lines break, not text: an empty field is one line
        Assert.Equal(new string[] {""}, BigTable.Wrap("  ", new BigTable.TextMeasure(font, null), 60f));
        // A character is a code point: a surrogate pair is never broken in half
        string astral = Repeat("\U0001F600", 6);
        foreach (string line in BigTable.Wrap(astral, new BigTable.TextMeasure(font, null), 0.5f)) {
            Assert.Equal("\U0001F600", line);
        }
    }

    [Fact]
    public void TheNarrowColumnsKeepTheirWidths() {
        // And the wide ones share the rest of the page equally.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string text = Repeat("word ", 60);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(4);
        table.SetTableData(new string[] {"No", "A", "B", "Total"},
                new List<string[]> { new string[] {"1", text, text, "12.50"} });
        table.SetWrapText(true);
        table.SetLocation(20f, 20f);
        float[] natural = (float[]) table.widths.Clone();
        Assert.Equal(natural[0], table.textWidths[0]);
        Assert.Equal(natural[3], table.textWidths[3]);
        Assert.Equal(table.textWidths[1], table.textWidths[2]);
        Assert.True(table.textWidths[1] < natural[1], "the wide columns kept their widths");
        Assert.True(table.vertLines[4] <= Letter.PORTRAIT.GetWidth() - 20f + 0.01f,
                "the table is wider than its page: " + table.vertLines[4]);
    }

    [Fact]
    public void ThePagesAreCountedAsTheyAreDrawn() {
        // The footer of every page says how many pages there are, however the
        // rows wrap.
        for (int seed = 1; seed <= 20; seed++) {
            Random random = new Random(seed);
            int count = 40 + random.Next(120);
            List<string[]> rows = new List<string[]>();
            for (int i = 0; i < count; i++) {
                rows.Add(new string[] {i.ToString(), Words(random, random.Next(60)), Words(random, random.Next(12))});
            }
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            float verticalPadding = random.Next(4);
            List<Page> pages = WrapTable(pdf, font, true, new string[] {"No", "Notes", "Name"}, rows,
                    table => table.SetVerticalPadding(verticalPadding));
            string last = "Page " + pages.Count + " of " + pages.Count;
            Assert.True(TestSupport.Content(pages[pages.Count - 1]).Contains(TestSupport.Hex(last)),
                    "seed " + seed + ": " + pages.Count + " pages, and the last does not say " + last);
        }
    }

    [Fact]
    public void ARowThatDoesNotFitStartsTheNextPage() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<string[]> rows = new List<string[]>();
        for (int i = 0; i < 50; i++) {
            rows.Add(new string[] {i.ToString(), "short"});
        }
        rows.Add(new string[] {"tall", Repeat("several words of a long note ", 40)});
        List<Page> pages = WrapTable(pdf, font, true, new string[] {"No", "Notes"}, rows, null);
        Assert.True(pages.Count >= 2, pages.Count + " pages");
        Assert.DoesNotContain("|tall|", string.Join("|", BigTableTest.DrawnText(pages[0])));
        Assert.Contains("tall", string.Join(" ", BigTableTest.DrawnText(pages[pages.Count - 1])));
    }

    [Fact]
    public void ARowTallerThanAPageIsCutAndItsCellKeepsTheText() {
        // Cut at the lines that fit it, its last line ending in the mark, and
        // the cell of a PDF/UA document keeps the whole of its text.
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        Font font = new Font(pdf, CoreFont.HELVETICA).SetSize(12f);
        string text = Repeat("a note that runs on and on ", 400).Trim();
        List<Page> pages = WrapTable(pdf, font, true, new string[] {"No", "Notes"},
                new List<string[]> { new string[] {"1", text} }, null);
        Assert.Single(pages);
        List<string> drawn = BigTableTest.DrawnText(pages[0]);
        Assert.EndsWith(" ...", drawn[drawn.Count - 2]);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Contains("/Alt " + TestSupport.TextString(text), raw);
    }

    [Fact]
    public void TheHeaderWrapsToo() {
        // A header too long for its column wraps, and the rows start under it.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string[] header = {"No", "A heading of many words for a narrow column of short values"};
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(2);
        table.SetTableData(header, new List<string[]> { new string[] {"1", "x"} })
                .SetWrapText(true).SetColumnWidthsInPercent(80f, 20f);
        table.SetLocation(20f, 20f);
        Assert.True(table.headerCount >= 2, "the header did not wrap");
        table.Complete();
        List<string> drawn = BigTableTest.DrawnText(table.GetPages()[0]);
        Assert.Equal("x", drawn[drawn.Count - 2]);
    }

    [Fact]
    public void WrapReadsTheRowsThreeTimes() {
        // Once more, to count the pages: three times in all, and none of them kept.
        List<string[]> rows = BigTableTest.Rows();
        int opened = 0;
        IEnumerable<string[]> Source() {
            opened++;
            foreach (string[] row in rows) {
                yield return row;
            }
        }
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(3)
                .SetTableData(BigTableTest.Header, Source()).SetColumnWidths(20f, 20f, 20f);
        table.SetLocation(10f, 10f);
        table.Complete();
        Assert.Equal(3, opened);
    }

    [Fact]
    public void TheFieldsWrapUnlessTurnedOff() {
        string Draw(bool? wrap) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            BigTable table = new BigTable(pdf, font, font, Letter.PORTRAIT).SetNumberOfColumns(1);
            if (wrap.HasValue) {
                table.SetWrapText(wrap.Value);
            }
            table.SetTableData(new string[] {"Notes"}, new List<string[]> { new string[] {Repeat("word ", 80)} });
            table.Complete();
            return TestSupport.Content(table.GetPages()[0]);
        }
        string unset = Draw(null);
        Assert.Equal(unset, Draw(true));
        Assert.NotEqual(unset, Draw(false));
    }

    [Fact]
    public void WrapTurnedOffAgainIsAsNeverOn() {
        string text = Repeat("word ", 80);
        string Draw(Action<BigTable> set) {
            PDF pdf = TestSupport.NewPDF();
            List<Page> pages = WrapTable(pdf, TestSupport.Helvetica(pdf), false, new string[] {"No", "Notes"},
                    new List<string[]> { new string[] {"1", text}, new string[] {"2", "short"} }, set);
            return TestSupport.Content(pages[0]);
        }
        Assert.Equal(Draw(null), Draw(table => table.SetWrapText(true).SetWrapText(false)));
    }

    // The fallback fonts measure and draw the characters the fonts of the
    // table do not have: a Korean answer in a table of a Latin font is in the
    // Korean font, its column as wide as it is drawn; without them, nothing
    // changes.
    [Fact]
    public void TheFallbackFontsDrawWhatTheFontsDoNotHave() {
        string text = "안녕하세요 반갑습니다";
        BigTable Table(bool fallback) {
            PDF pdf = TestSupport.NewPDF();
            Font f1 = new Font(pdf, IBMPlexSans.SemiBold);
            Font f2 = new Font(pdf, IBMPlexSans.Regular);
            BigTable table = new BigTable(pdf, f1, f2, Letter.PORTRAIT).SetNumberOfColumns(2);
            if (fallback) {
                table.SetFallbackFonts(new Font(pdf, IBMPlexSansKR.SemiBold), new Font(pdf, IBMPlexSansKR.Regular));
            }
            table.SetTableData(new string[] {"No", "Answer"}, new List<string[]> { new string[] {"1", text} });
            table.SetLocation(20f, 20f);
            table.Complete();
            return table;
        }
        BigTable with = Table(true);
        BigTable without = Table(false);
        Assert.True(with.widths[1] > without.widths[1],
                "the answer is not measured in the Korean font: " + with.widths[1]
                + ", without it " + without.widths[1]);
        string content = TestSupport.Content(with.GetPages()[0]);
        int fonts = content.Split(new string[] {" Tf"}, StringSplitOptions.None).Length - 1;
        Assert.True(content.Contains("Tf") && fonts >= 3, "the Korean font is not drawn with: " + content);
    }

    [Fact]
    public void TheFirstRowStartsTheNextPageWhenItFitsThere() {
        // The first row on the page SetFirstPage set, which has room for a
        // line or two, starts the table on the next page when it fits there
        // whole: it was cut at the lines that fit, and the rest of its text was
        // never drawn. The header goes with it: moved alone, the row left the
        // header and the footer on the first page, with no row under them.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page first = new Page(pdf, Letter.PORTRAIT);
        string greek = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu " +
                "nu xi omicron pi rho sigma tau upsilon phi chi psi omega";
        List<string[]> rows = new List<string[]> {
            new string[] {"first", greek}, new string[] {"second", "short"} };
        List<Page> pages = WrapTable(pdf, font, true, new string[] {"No", "Notes"}, rows, table => {
            table.SetColumnWidths(100f, 100f);
            table.SetFirstPage(first, 792f - 20f - 60f);
        });
        Assert.Single(pages);
        Assert.NotSame(first, pages[0]);
        Assert.Empty(BigTableTest.DrawnText(first));
        string text = string.Join(" ", BigTableTest.DrawnText(pages[0]));
        Assert.True(text.StartsWith("No Notes first alpha") && text.Contains("omega") && !text.Contains(" ..."),
                "the header and the first row are not whole on the next page: " + text);
        Assert.Contains(TestSupport.Hex("Page 1 of 1"), TestSupport.Content(pages[0]));
    }

    [Fact]
    public void AFirstRowTallerThanAPageStartsOnTheFirstPage() {
        // A first row too tall for a whole page starts the table on the page
        // SetFirstPage set all the same: it is cut wherever it starts.
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page first = new Page(pdf, Letter.PORTRAIT);
        List<string[]> rows = new List<string[]> {
            new string[] {"first", Repeat("word ", 400)},
            new string[] {"second", "short"} };
        List<Page> pages = WrapTable(pdf, font, true, new string[] {"No", "Notes"}, rows, table => {
            table.SetColumnWidths(100f, 100f);
            table.SetFirstPage(first, 792f - 20f - 60f);
        });
        Assert.True(pages.Count >= 2, pages.Count + " pages");
        Assert.Same(first, pages[0]);
    }
}

// A word broken into thousands of lines takes time in proportion to its
// length: each line was searched for in the whole of the rest of the word.
[Collection("Timing")]
public sealed class BigTableWrapTimingTest {
    [Fact]
    public void ALongWordTakesLinearTime() {
        PDF pdf = TestSupport.NewPDF();
        BigTable.TextMeasure m = new BigTable.TextMeasure(TestSupport.Helvetica(pdf), null);
        TestSupport.AssertLinearTime(20000, n => BigTable.Wrap(new string('x', n), m, 100f));
    }

    // A token broken into thousands of lines takes time in proportion to its
    // length: the whole of the rest of it was measured for each line.
    [Fact]
    public void ATableTokenTakesLinearTime() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        TestSupport.AssertLinearTime(20000, n => {
            List<List<Cell>> data = new List<List<Cell>> {
                new List<Cell> { new Cell(font, "a"), new Cell(font, new string('x', n)) } };
            Table table = new Table().SetTableData(data, 0);
            table.SetColumnWidth(0, 100f).SetColumnWidth(1, 100f);
            table.DrawOn(pdf, new List<Page>(), Letter.PORTRAIT);
        });
    }

    // Wrap of 9.2.1, which measured the whole line again for each word: the
    // reference the runs must give the same lines as.
    private static string[] WrapWhole(string text, BigTable.TextMeasure m, float width) {
        List<string> lines = new List<string>(1);
        string line = "";
        foreach (string word in text.Split(' ')) {
            if (word.Length == 0) {
                continue;
            }
            if (line.Length != 0) {
                string candidate = line + " " + word;
                if (m.Width(candidate) <= width) {
                    line = candidate;
                    continue;
                }
                lines.Add(line);
                line = "";
            }
            if (m.Width(word) <= width) {
                line = word;
                continue;
            }
            List<int> starts = BigTable.CodePointStarts(word);
            int first = 0;
            int last = starts.Count - 1;
            while (first < last) {
                int end = BigTable.CodePointsThatFit(word, starts, first, m, width);
                if (first + end == last) {
                    line = word.Substring(starts[first]);
                    break;
                }
                lines.Add(word.Substring(starts[first], starts[first + end] - starts[first]));
                first += end;
            }
        }
        lines.Add(line);
        return lines.ToArray();
    }

    // The lines measured by runs are the lines measured whole, to the bit:
    // random fields of words, kerned pairs, long words and spaces, in fonts
    // with and without kerning, at widths where a word decides by a hair.
    [Fact]
    public void WrapByRunsIsTheSameAsMeasuredWhole() {
        PDF pdf = TestSupport.NewPDF();
        Random rng = new Random(923);
        string[] pieces = {"AV", "To", "Wa", "y.", "fi", "LT", "word", "Ünïcödé", "Ж", "€12.50",
                "supercalifragilisticexpialidocious", "", "a", "W", "—", "Tj", "7", "ff"};
        string[] files = {"fonts/IBMPlexSans/IBMPlexSans-Regular.otf", "fonts/IBMPlexSerif/IBMPlexSerif-Italic.otf",
                "fonts/CascadiaMono/CascadiaMono-Regular.otf"};
        foreach (string file in files) {
            foreach (bool kern in new bool[] {true, false}) {
                Font font = new Font(pdf, TestSupport.Open(file)).SetKernPairs(kern);
                font.SetSize(9.5f);
                BigTable.TextMeasure m = new BigTable.TextMeasure(font, null);
                Assert.True(m.ByRuns(), file + ": not measured by runs");
                for (int i = 0; i < 3000; i++) {
                    string[] words = new string[1 + rng.Next(40)];
                    for (int j = 0; j < words.Length; j++) {
                        words[j] = pieces[rng.Next(pieces.Length)] + pieces[rng.Next(pieces.Length)];
                    }
                    string text = string.Join(" ", words);
                    float width = 0f;
                    List<int> starts = BigTable.CodePointStarts(text);
                    if (starts.Count > 1) {
                        int n = 1 + rng.Next(starts.Count - 1);
                        width = m.Width(text.Substring(0, starts[n]));
                    }
                    if (rng.Next(3) == 0) {
                        width = 1 + rng.Next(200);
                    }
                    string[] want = WrapWhole(text, m, width);
                    string[] got = BigTable.Wrap(text, m, width);
                    Assert.True(string.Join("|", want) == string.Join("|", got),
                            file + " kern " + kern + ", \"" + text + "\" at " + width);
                }
            }
        }
    }
}
}

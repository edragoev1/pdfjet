/*
 * PDFTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using Xunit;

namespace PDFjet.NET {
/// <summary>Writing a document and reading it back.</summary>
[Collection("Timing")]
public class PDFTest {
    private static byte[] Document(params PageSize[] sizes) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = TestSupport.Helvetica(pdf);
        foreach (PageSize size in sizes) {
            Page page = new Page(pdf, size);
            new TextLine(font, "Page").SetLocation(50f, 50f).DrawOn(page);
        }
        pdf.Complete();
        return stream.ToArray();
    }

    /// <summary>A stream that remembers that it was closed.</summary>
    private sealed class ClosingStream : MemoryStream {
        public bool Closed;

        protected override void Dispose(bool disposing) {
            Closed = true;
            base.Dispose(disposing);
        }
    }

    [Fact]
    public void StartsWithTheHeaderAndEndsWithEof() {
        string raw = TestSupport.Latin1(Document(Letter.PORTRAIT));
        Assert.StartsWith("%PDF-1.7\n%", raw);
        Assert.EndsWith("%%EOF\n", raw);
    }

    [Fact]
    public void TheCrossReferenceTablePointsAtEveryObject() {
        string raw = TestSupport.Latin1(Document(Letter.PORTRAIT, A4.PORTRAIT));
        Match header = Regex.Match(raw, "xref\n0 (\\d+)\n");
        Assert.True(header.Success);
        int count = int.Parse(header.Groups[1].Value);
        int entries = header.Index + header.Length;
        for (int number = 1; number < count; number++) {
            string entry = raw.Substring(entries + 20 * number, 20);
            if (entry[17] == 'n') {
                int offset = int.Parse(entry.Substring(0, 10));
                Assert.True(string.CompareOrdinal(raw, offset, number + " 0 obj", 0, (number + " 0 obj").Length) == 0,
                        "object " + number + " at " + offset);
            }
        }
        Match startxref = Regex.Match(raw, "startxref\n(\\d+)\n%%EOF\n$");
        Assert.True(startxref.Success);
        Assert.Equal("xref\n", raw.Substring(int.Parse(startxref.Groups[1].Value), 5));
    }

    [Fact]
    public void DocumentIdsAreRandomAndDifferent() {
        HashSet<string> ids = new HashSet<string>();
        for (int i = 0; i < 100; i++) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            new Page(pdf, A4.PORTRAIT);
            pdf.Complete();
            string id = TestSupport.TrailerID(stream.ToArray());
            Assert.Matches("^[0-9a-f]{32}$", id);
            ids.Add(id);
        }
        Assert.Equal(100, ids.Count);
    }

    [Fact]
    public void TheXmpDocumentIdIsTheTrailerId() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.SetTitle("Title");
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        string id = TestSupport.TrailerID(stream.ToArray());
        Assert.Contains("<xapMM:DocumentID>uuid:" + id + "</xapMM:DocumentID>", TestSupport.Latin1(stream.ToArray()));
    }

    [Fact]
    public void TheInfoDictionaryHasTheTitleInUtf16() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetTitle("Grüße (x)").SetAuthor("Author");
        new TextLine(TestSupport.Helvetica(pdf), "x").SetLocation(10f, 10f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        PDFobj info = TestSupport.FindObject(TestSupport.Read(stream.ToArray()), "/Producer");
        Assert.NotNull(info);
        Assert.Equal("Grüße (x)", TestSupport.Utf16Hex(info.GetValue("/Title")));
        Assert.Equal("Author", TestSupport.Utf16Hex(info.GetValue("/Author")));
    }

    [Fact]
    public void PageSizesSurviveReadingBack() {
        List<PDFobj> objects = TestSupport.Read(Document(Letter.PORTRAIT, A4.LANDSCAPE, Letter.PORTRAIT));
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Equal(3, pages.Count);
        Assert.Equal(612f, pages[0].GetPageSize().GetWidth());
        Assert.Equal(842f, pages[1].GetPageSize().GetWidth());
        Assert.Equal(595f, pages[1].GetPageSize().GetHeight());
        Assert.Equal(792f, pages[2].GetPageSize().GetHeight());
    }

    [Fact]
    public void ReadsAPdfWhoseCrossReferenceOffsetIsWrong() {
        string raw = TestSupport.Latin1(Document(Letter.PORTRAIT, Letter.PORTRAIT));
        string damaged = new Regex("startxref\n\\d+\n").Replace(raw, "startxref\n12\n", 1);
        List<PDFobj> objects = TestSupport.Read(Encoding.Latin1.GetBytes(damaged));
        Assert.Equal(2, new PDF().GetPageObjects(objects).Count);
    }

    [Fact]
    public void CrossReferenceOffsetsAreTenDigits() {
        Assert.Equal("0000000017", PDF.XrefOffset(17));
        Assert.Equal("9999999999", PDF.XrefOffset(9999999999L));
        IOException e = Assert.Throws<IOException>(() => PDF.XrefOffset(10000000000L));
        Assert.Equal("The PDF is too large for a cross-reference table: an object starts at byte 10000000000.",
                e.Message);
    }

    [Fact]
    public void CompleteClosesTheStream() {
        ClosingStream stream = new ClosingStream();
        PDF pdf = new PDF(stream);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        Assert.True(stream.Closed);
    }

    // Complete(leaveOpen: true), as the leaveOpen of StreamWriter, for a
    // stream the caller goes on with (GitHub Discussion #5)
    [Fact]
    public void CompleteLeavesTheStreamOpenWhenAsked() {
        ClosingStream stream = new ClosingStream();
        PDF pdf = new PDF(stream);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete(true);
        Assert.False(stream.Closed);
        Assert.True(stream.CanWrite);
        Assert.Single(new PDF().GetPageObjects(TestSupport.Read(stream.ToArray())));
        stream.Close();
        Assert.True(stream.Closed);
    }

    [Fact]
    public void ReadsAPdfWithABlankPage() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        Assert.Single(new PDF().GetPageObjects(TestSupport.Read(stream.ToArray())));
    }

    // A PDF with one stream whose data starts with a line feed, the byte that
    // ends the stream keyword. Every stream of an encrypted PDF starts with a
    // random IV, so one in 256 of them starts that way.
    private static byte[] PdfWithStream(string data) {
        string o1 = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
        string o2 = "2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";
        string o3 = "3 0 obj\n<< /Length " + data.Length + " >>\nstream\n" + data + "\nendstream\nendobj\n";
        string header = "%PDF-1.4\n";
        int off1 = header.Length;
        int off2 = off1 + o1.Length;
        int off3 = off2 + o2.Length;
        int xref = off3 + o3.Length;
        string body = header + o1 + o2 + o3
                + "xref\n0 4\n0000000000 65535 f \n"
                + off1.ToString("D10") + " 00000 n \n" + off2.ToString("D10") + " 00000 n \n" + off3.ToString("D10")
                        + " 00000 n \n"
                + "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n" + xref + "\n%%EOF\n";
        return Encoding.Latin1.GetBytes(body);
    }

    [Fact]
    public void AStreamThatStartsWithALineFeedKeepsIt() {
        List<PDFobj> objects = TestSupport.Read(PdfWithStream("\nHELLO"));
        foreach (PDFobj obj in objects) {
            if (obj.GetNumber() == 3) {
                Assert.Equal("\nHELLO", Encoding.Latin1.GetString(obj.GetData()));
                return;
            }
        }
        Assert.Fail("object 3 not read");
    }

    [Fact]
    public void AnEmptyDocumentPropertyIsNotWritten() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetTitle("").SetAuthor("").SetSubject("").SetKeywords("").SetCreator("");
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        foreach (string key in new string[] {"/Title", "/Author", "/Subject", "/Keywords", "/Creator"}) {
            Assert.DoesNotContain(key, raw);
        }
    }

    [Fact]
    public void AShapeWithoutADescriptionWritesNoAltText() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Line(10f, 10f, 100f, 10f).DrawOn(page);
        new Line(10f, 20f, 100f, 20f).SetAltDescription("A rule").DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, raw.Split("/Alt <").Length - 1);
        Assert.DoesNotContain("/ActualText", raw);
    }

    [Fact]
    public void PointsAndTwoDimensionalBarcodesAreArtifacts() {
        PDF pdf = new PDF(new MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
        IDrawable[] drawables = {
                new Point(50f, 50f),
                new QRCode("https://pdfjet.com", ErrorCorrectionLevel.M),
                new DataMatrix("PDFjet")};
        foreach (IDrawable drawable in drawables) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            drawable.DrawOn(page);
            string content = TestSupport.Content(page);
            Assert.StartsWith("/Artifact BMC\n", content);
            Assert.EndsWith("EMC\n", content);
        }
    }

    [Fact]
    public void ALinkIsInALinkElementAndAnyOtherAnnotationInAnAnnotElement() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "PDFjet").SetURIAction("https://pdfjet.com").SetLocation(70f, 80f).DrawOn(page);
        TextAnnotation note = new TextAnnotation();
        note.SetLocation(70f, 100f);
        note.SetContents("A note");
        note.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(1, raw.Split("/S /Link\n").Length - 1);
        Assert.Equal(1, raw.Split("/S /Annot\n").Length - 1);
    }

    // The structure elements of the raw PDF, by their object numbers: the S,
    // the P and the K of each.
    internal static Dictionary<string, string[]> Elements(string raw) {
        Dictionary<string, string[]> elements = new Dictionary<string, string[]>();
        Regex re = new Regex(
                @"(\d+) 0 obj\n<</S /(\w+)\n/P (\d+) 0 R /Pg \d+ 0 R\n(?:/K (\[[^\n]*\]|<<[^\n]*>>|\d+)\n)?");
        foreach (Match m in re.Matches(raw)) {
            elements[m.Groups[1].Value] = new string[] {m.Groups[2].Value, m.Groups[3].Value, m.Groups[4].Value};
        }
        return elements;
    }

    // The Link elements of the raw PDF.
    internal static Dictionary<string, string[]> Links(string raw) {
        Dictionary<string, string[]> links = new Dictionary<string, string[]>();
        foreach (KeyValuePair<string, string[]> element in Elements(raw)) {
            if (element.Value[0] == "Link") {
                links[element.Key] = element.Value;
            }
        }
        return links;
    }

    // A text line that is a link is the Link of its paragraph, holding its text
    // and its annotation both, as PDF/UA asks and PAC checks: a Link that holds
    // only the annotation is read as a link of no text.
    [Fact]
    public void ALinkedTextLineIsTheLinkOfItsParagraph() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "PDFjet").SetURIAction("https://pdfjet.com").SetLocation(70f, 80f).DrawOn(page);
        string content = TestSupport.Latin1(page.GetContent());
        Assert.Contains("/Link <</MCID 0>>\nBDC\n", content);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Dictionary<string, string[]> elements = Elements(raw);
        Dictionary<string, string[]> links = Links(raw);
        Assert.Single(links);
        foreach (string[] link in links.Values) {
            Assert.Matches(@"^\[0 <</Type /OBJR /Obj \d+ 0 R>>\]$", link[2]);
            Assert.Equal("P", elements[link[1]][0]);
        }
        // The parent tree gives marked content 0 to the Link
        Assert.Matches(@"/Nums \[\n0 \[ (\d+) 0 R\]", raw);
    }

    // A word of a paragraph that is a link is a Link among the words, in its
    // place, holding its text and its annotation.
    [Fact]
    public void ALinkedWordIsALinkAmongTheWordsOfItsParagraph() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Paragraph paragraph = new Paragraph()
                .Add(new TextLine(font, "Read").SetStructureType(StructElem.SPAN))
                .Add(new TextLine(font, "the site").SetURIAction("https://pdfjet.com"))
                .Add(new TextLine(font, "today"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextFrame frame = new TextFrame(new List<Paragraph> {paragraph}).SetWidth(400f);
        frame.SetLocation(70f, 80f);
        frame.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Dictionary<string, string[]> elements = Elements(raw);
        Dictionary<string, string[]> links = Links(raw);
        Assert.Single(links);
        foreach (KeyValuePair<string, string[]> link in links) {
            Assert.Matches(@"^\[\d+ <</Type /OBJR /Obj \d+ 0 R>>\]$", link.Value[2]);
            string[] parent = elements[link.Value[1]];
            // The words before it, the Link, and the words after it
            Assert.Equal("P", parent[0]);
            Assert.Matches(@"^\[\d+( \d+)* " + link.Key + @" 0 R( \d+)+\]$", parent[2]);
        }
    }

    // A linked image is the Figure of its Link, which holds its annotation too.
    [Fact]
    public void ALinkedImageIsTheFigureOfItsLink() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = new Image(pdf, TestSupport.Open("resources/images/up-arrow.png"));
        image.SetAltDescription("Up").SetURIAction("https://pdfjet.com").SetLocation(70f, 80f);
        image.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Dictionary<string, string[]> elements = Elements(raw);
        Dictionary<string, string[]> links = Links(raw);
        Assert.Single(links);
        foreach (KeyValuePair<string, string[]> link in links) {
            Assert.Matches(@"^\[\d+ 0 R <</Type /OBJR /Obj \d+ 0 R>>\]$", link.Value[2]);
            string figure = link.Value[2].TrimStart('[').Split(' ')[0];
            Assert.Equal("Figure", elements[figure][0]);
            Assert.Equal(link.Key, elements[figure][1]);
        }
    }

    // In a document that is not tagged, a link is drawn as before, and a
    // linked image leaves the structure elements begun around it as they were.
    [Fact]
    public void ALinkOfADocumentNotTaggedIsNoElement() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        page.BeginStructElement(StructElem.L);
        new Image(pdf, TestSupport.Open("resources/images/up-arrow.png")).SetURIAction("https://pdfjet.com").DrawOn(
                page);
        new TextLine(font, "PDFjet").SetURIAction("https://pdfjet.com").SetLocation(70f, 80f).DrawOn(page);
        page.EndStructElement();
        // No structure element is left begun
        var stack = (System.Collections.IList) typeof(Page).GetField("structElementStack",
                System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(page);
        Assert.Empty(stack);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.DoesNotContain("/StructElem", raw);
        Assert.Equal(2, raw.Split("/Subtype /Link").Length - 1);
    }

    // The /A of the structure element, or "".
    internal static string ElementAttributes(string raw, string number) {
        Match obj = Regex.Match(raw, @"\n" + number + @" 0 obj\n<</S .*?\nendobj",
                RegexOptions.Singleline);
        Match a = Regex.Match(obj.Value, @"\n/A ([^\n]*)\n");
        return a.Success ? a.Groups[1].Value : "";
    }

    // A figure, a link or an annotation that is not in a paragraph, a kid of
    // the Document, stands as a block and says so, as PAC asks of an element
    // that PDF makes inline; one in a paragraph, or a figure in its link, does
    // not.
    [Fact]
    public void AnInlineElementStandingAsABlockSaysSo() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        Image image = new Image(pdf, TestSupport.Open("resources/images/up-arrow.png"));
        image.SetAltDescription("Up").SetURIAction("https://pdfjet.com").SetLocation(70f, 80f);
        image.DrawOn(page);
        new TextLine(font, "PDFjet").SetURIAction("https://pdfjet.com").SetLocation(70f, 200f).DrawOn(page);
        TextAnnotation note = new TextAnnotation();
        note.SetLocation(70f, 300f);
        note.SetContents("A note");
        note.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Dictionary<string, string[]> elements = Elements(raw);
        foreach (KeyValuePair<string, string[]> element in elements) {
            string parent = elements.ContainsKey(element.Value[1]) ? elements[element.Value[1]][0] : "";
            bool block = ElementAttributes(raw, element.Key).Contains("/Placement /Block");
            bool want = (element.Value[0] == "Link" || element.Value[0] == "Annot" || element.Value[0] == "Figure")
                    && parent == "";
            Assert.True(block == want, $"a {element.Value[0]} in \"{parent}\": Placement Block {block}, want {want}");
        }
    }

    // The text of a cell is drawn whole, and has no description of its own,
    // which PAC warns of on text.
    [Fact]
    public void TheTextOfACellHasNoAlt() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<List<Cell>> data = new List<List<Cell>> {
            new List<Cell> { new Cell(font, "Name"), new Cell(font, "City") },
            new List<Cell> { new Cell(font, "Jane"), new Cell(font, "Ottawa") },
        };
        Table table = new Table().SetTableData(data, 1);
        table.SetLocation(70f, 80f);
        table.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.DoesNotContain("/Alt ", raw);
    }

    // The rectangle of a polygon annotation is the box of its vertices, which are
    // relative to its location: its second corner is not set, and was written
    // as 0 and the height of the page.
    [Fact]
    public void ThePolygonAnnotationIsInTheBoxOfItsVertices() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        PolygonAnnotation polygon = new PolygonAnnotation().SetVertices(new float[] {0f, 60f, 30f, 0f, 60f, 60f, 0f,
                60f});
        polygon.SetLocation(70f, 440f);
        polygon.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        // 792 - 440 = 352 at the top; the vertices from 0 to 60 across and down
        Assert.Contains("/Rect [70 292 130 352]", raw);
    }

    // An annotation that is not a link has an element described by what it says,
    // or by its title, so that it has text, which PAC reads as only whitespace
    // without it; a file attached is described by its own.
    [Fact]
    public void AnAnnotationIsDescribedByWhatItSays() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextAnnotation note = new TextAnnotation();
        note.SetLocation(70f, 100f);
        note.SetContents("Check the figures");
        note.DrawOn(page);
        SquareAnnotation square = new SquareAnnotation();
        square.SetLocation(70f, 200f);
        square.SetTitle("A square");
        square.DrawOn(page);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        foreach (string want in new string[] {"Check the figures", "A square"}) {
            Assert.Contains("/Alt " + TestSupport.TextString(want), raw);
        }
    }

    // The numbers of the page objects, in page order.
    private static string[] PageNumbers(byte[] pdf) {
        List<PDFobj> pages = new PDF().GetPageObjects(TestSupport.Read(pdf));
        string[] numbers = new string[pages.Count];
        for (int i = 0; i < numbers.Length; i++) {
            numbers[i] = pages[i].GetNumber().ToString();
        }
        return numbers;
    }

    [Fact]
    public void ADetachedPageThatIsNeverAddedLeavesNoTrace() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        // A dry run, like one that measures the text, on a page that is never added.
        Page dry = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "PDFjet").SetURIAction("https://pdfjet.com").SetLocation(70f, 80f).DrawOn(dry);
        Page page1 = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Go to page 2").SetGoToAction("dest2").SetLocation(70f, 80f).DrawOn(page1);
        Page page2 = new Page(pdf, Letter.PORTRAIT);
        page2.AddDestination("dest2", 100f);
        pdf.Complete();

        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.DoesNotContain("/Pg 0 0 R", raw);
        Assert.Equal(1, raw.Split("/Type /Annot\n").Length - 1);
        // The link leads to the second page, not to the object before it.
        Match dest = Regex.Match(raw, @"/Dest \[(\d+) 0 R");
        Assert.True(dest.Success);
        Assert.Equal(PageNumbers(stream.ToArray())[1], dest.Groups[1].Value);
    }

    [Fact]
    public void TheStructureTreeFollowsThePagesNotTheOrderTheyWereDrawnIn() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        pdf.SetTitle("Title");
        Font font = new Font(pdf, TestSupport.Open("fonts/IBMPlexSans/IBMPlexSans-Regular.otf"));
        Page second = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "Second").SetLocation(70f, 80f).DrawOn(second);
        Page first = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        new TextLine(font, "First").SetLocation(70f, 80f).DrawOn(first);
        pdf.AddPage(first);
        pdf.AddPage(second);
        pdf.Complete();

        // The structure elements are written, and listed by the document
        // element, in the order of their pages.
        string[] pages = PageNumbers(stream.ToArray());
        MatchCollection pg = Regex.Matches(TestSupport.Latin1(stream.ToArray()), @"/Pg (\d+) 0 R");
        Assert.True(pg.Count >= 2);
        Assert.Equal(pages[0], pg[0].Groups[1].Value);
        Assert.Equal(pages[1], pg[1].Groups[1].Value);
    }

    [Fact]
    public void TextStringsAreUtf16SoThatEveryReaderDecodesThem() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.SetTitle("Title");
        Page page = new Page(pdf, Letter.PORTRAIT);
        new Line(10f, 20f, 100f, 20f).SetAltDescription("Gr\u00fc\u00dfe \u2013 \u7dda").DrawOn(page);
        pdf.Complete();
        PDFobj element = TestSupport.FindObject(TestSupport.Read(stream.ToArray()), "/Alt");
        Assert.NotNull(element);
        Assert.StartsWith("<feff", element.GetValue("/Alt").ToLowerInvariant());
        Assert.Equal("Gr\u00fc\u00dfe \u2013 \u7dda", TestSupport.Utf16Hex(element.GetValue("/Alt")));
    }

    // A PDF whose font has its widths and its encoding in objects of their own,
    // as the PDFs that Word makes do.
    private static byte[] PdfWithIndirectWidths() {
        return PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792]"
                    + " /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
            "<< /Length 32 >>\nstream\nBT /F1 24 Tf 72 700 Td (H) Tj ET\nendstream",
            "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 72 /LastChar 72"
                    + " /Widths 6 0 R /Encoding 7 0 R >>",
            "[ 722 ]",
            "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [ 72 /H ] >>",
        });
    }

    internal static byte[] PdfWithObjects(string[] objects) {
        StringBuilder sb = new StringBuilder("%PDF-1.4\n");
        int[] offsets = new int[objects.Length];
        for (int i = 0; i < objects.Length; i++) {
            offsets[i] = sb.Length;
            sb.Append(i + 1).Append(" 0 obj\n").Append(objects[i]).Append("\nendobj\n");
        }
        int xref = sb.Length;
        sb.Append("xref\n0 ").Append(objects.Length + 1).Append("\n0000000000 65535 f \n");
        foreach (int offset in offsets) {
            sb.Append(offset.ToString("D10")).Append(" 00000 n \n");
        }
        sb.Append("trailer\n<< /Size ").Append(objects.Length + 1)
                .Append(" /Root 1 0 R >>\nstartxref\n").Append(xref).Append("\n%%EOF\n");
        return Encoding.Latin1.GetBytes(sb.ToString());
    }

    [Fact]
    public void AFontIsImportedWithTheObjectsItRefersTo() {
        List<PDFobj> source = TestSupport.Read(PdfWithIndirectWidths());
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.AddResourceObjects(source);
        Page page = new Page(pdf, Letter.PORTRAIT);
        PDFobj content = pdf.GetPageObjects(source)[0].GetContentObject(source);
        page.DrawContents(content.GetData(), 792f, 0f, 0f, 1f, 1f);
        pdf.Complete();

        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        Assert.Equal("/Font", objects[4].GetValue("/Type"));
        Assert.Contains("722", objects[5].GetDict());
        Assert.Equal("/Encoding", objects[6].GetValue("/Type"));
    }

    [Fact]
    public void APageTreeThatLoopsIsReadOnce() {
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 99 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R 2 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
        }));
        Assert.Single(new PDF().GetPageObjects(objects));
        PDF pdf = new PDF(new MemoryStream());
        pdf.Merge(objects);
        pdf.Complete();
    }

    [Fact]
    public void APageTreeNodeWithManyKidsIsReadOnce() {
        // A node of the page tree with thousands of kids, from which every
        // page inherits its /MediaBox, as veraPDF tests it with 10,000 pages
        // in isartor-6-1-12-t01-fail-a: the node was read again for each
        // entry of each page, which took time that grew as the square of the
        // number of pages, and more than a minute for that file.
        const int count = 2000;
        Func<int, byte[]> pdfOf = pageCount => {
            StringBuilder kids = new StringBuilder();
            string[] objects = new string[pageCount + 2];
            objects[0] = "<< /Type /Catalog /Pages 2 0 R >>";
            for (int i = 0; i < pageCount; i++) {
                kids.Append(i + 3).Append(" 0 R ");
                objects[i + 2] = "<< /Type /Page /Parent 2 0 R >>";
            }
            objects[1] = "<< /Type /Pages /MediaBox [0 0 595 842] /Kids [" + kids + "] /Count " + pageCount + " >>";
            return PdfWithObjects(objects);
        };
        byte[] small = pdfOf(count);
        byte[] large = pdfOf(8*count);
        List<PDFobj> pages = null;
        // Timed on objects read again for each run, as GetPageObjects changes
        // the objects it reads
        TestSupport.AssertLinearTime(count, n => {
            List<PDFobj> read = TestSupport.Read((n == count) ? small : large);
            pages = new PDF().GetPageObjects(read);
            PDF pdf = new PDF(new MemoryStream());
            pdf.Merge(read);
            pdf.Complete();
        });
        Assert.Equal(8*count, pages.Count);
        Assert.Equal(842f, pages[2*count - 1].GetPageSize().GetHeight());
    }

    [Fact]
    public void ObjectsWithoutAPageTreeHaveNoPages() {
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {"<< /Type /Catalog >>"}));
        Assert.Empty(new PDF().GetPageObjects(objects));
    }

    // /UF is the name of an embedded file as a text string, and /F is the file
    // specification string of bytes, its characters from space to tilde as they
    // are and each other one, a pair of surrogates in UTF-16 too, an underscore.
    [Fact]
    public void TheNameOfAnEmbeddedFileIsATextStringInUFAndBytesInF() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        EmbeddedFile file = new EmbeddedFile(pdf, "\u00dcbersicht \u2013 r\u00e9sum\u00e9 \U0001F600.txt",
                new MemoryStream(Encoding.ASCII.GetBytes("Hello")), false);
        new FileAttachment(file).SetLocation(100f, 100f).DrawOn(page);
        pdf.Complete();
        PDFobj spec = TestSupport.FindObject(TestSupport.Read(stream.ToArray()), "/UF");
        Assert.NotNull(spec);
        Assert.Equal("/Filespec", spec.GetValue("/Type"));
        Assert.Equal("\u00dcbersicht \u2013 r\u00e9sum\u00e9 \U0001F600.txt", TestSupport.Utf16Hex(spec.GetValue(
                "/UF")));
        Assert.Equal("<5f6265727369636874205f20725f73756d5f205f2e747874>", spec.GetValue("/F").ToLowerInvariant());
    }

    // /F is a file specification string of one component, the file name (ISO
    // 32000-2, 7.11.2): a solidus is preceded by a reverse solidus, and a
    // reverse solidus, which a reader removes, is an underscore; /UF is the
    // name as it is.
    [Fact]
    public void TheFOfAnEmbeddedFileEscapesASolidus() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        EmbeddedFile file = new EmbeddedFile(pdf, "in/out\\a.txt",
                new MemoryStream(Encoding.ASCII.GetBytes("Hello")), false);
        new FileAttachment(file).SetLocation(100f, 100f).DrawOn(page);
        pdf.Complete();
        PDFobj spec = TestSupport.FindObject(TestSupport.Read(stream.ToArray()), "/UF");
        Assert.NotNull(spec);
        Assert.Equal("in/out\\a.txt", TestSupport.Utf16Hex(spec.GetValue("/UF")));
        // in\/out_a.txt
        Assert.Equal("<696e5c2f6f75745f612e747874>", spec.GetValue("/F").ToLowerInvariant());
    }

    // The PDFs that are not valid, as the Go fuzz target of the reader found
    // them: each fails with a message or reads what it can, and none reads
    // past the file, allocates what the file does not have or traps in Swift.

    // The message that reading the PDF fails with, or "(no error)" when it
    // is read.
    private static string ReadError(string raw) {
        try {
            TestSupport.Read(Encoding.Latin1.GetBytes(raw));
            return "(no error)";
        } catch (Exception e) {
            return e.Message;
        }
    }

    [Fact]
    public void AnObjectNumberedHigherThanTheFileHasBytesIsRefused() {
        // One object of every number up to the one it says would take
        // gigabytes of memory for a file of 31 bytes.
        Assert.Equal("The PDF of 31 bytes cannot hold an object numbered 44444441.",
                ReadError("44444441 0 obj/Filter/Fl streil"));
    }

    [Fact]
    public void AStreamLongerThanTheFileIsRefused() {
        // The bytes of the stream are counted before it is made, so that a
        // file of a few bytes that says its stream is a gigabyte takes no
        // memory. A stream that has its endstream ends there, whatever its
        // /Length says.
        Assert.Equal("The stream of an object is not in the PDF.",
                ReadError("1 0 obj<</Length 1000000000>>stream\nx"));
        Assert.Equal("(no error)",
                ReadError("1 0 obj<</Length 1000000000>>stream\nx\nendstream endobj"));
    }

    [Fact]
    public void AStreamWhoseLengthIsWrongEndsAtItsEndstream() {
        // A /Length that is too short, too long or missing, as pdf.js tests it
        // in issue6108, issue6069 and issue1293r: the stream ends at the end of
        // line before endstream, as MuPDF and pdf.js read it, and not at the
        // /Length, which cut the page's content when it was merged. The /Length
        // is set to it, so that the stream is written whole.
        foreach (string dict in new string[] {"<< /Length 3 >>", "<< /Length 300 >>", "<< >>", "<< /Length 16 >>"}) {
            List<PDFobj> read = TestSupport.Read(PdfWithObjects(new string[] {
                dict + "\nstream\nBT (Hello) Tj ET\nendstream",
            }));
            Assert.Equal("BT (Hello) Tj ET", TestSupport.Latin1(read[0].GetData()));
            Assert.Equal("16", read[0].GetValue("/Length"));
        }
        // A /Length that is right is kept, though the stream holds "endstream".
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Length 11 >>\nstream\nendstream x\nendstream",
        }));
        Assert.Equal("endstream x", TestSupport.Latin1(objects[0].GetData()));
    }

    [Fact]
    public void AStreamThatCannotBeDecodedHasNoData() {
        // A Flate stream cut short or with a wrong checksum, as pdf.js tests them
        // in comments.pdf and bug1050040: the rest of the PDF is read, and a
        // merge copies the stream as it is. It made the whole PDF unreadable.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Length 5 /Filter /FlateDecode >>\nstream\nabcde\nendstream",
        }));
        Assert.Null(objects[0].GetData());
        Assert.Equal("abcde", TestSupport.Latin1(objects[0].stream));
        // The objects of an object stream that cannot be decoded cannot be read.
        Assert.Equal("The archive entry was compressed using an unsupported compression method.",
                ReadError(
                "1 0 obj<</Type/ObjStm/N 1/First 4/Length 5/Filter/FlateDecode>>stream\nabcde\nendstream endobj"));
    }

    [Fact]
    public void AnObjectNumberedHigherThanTheFileHasBytesIsRead() {
        // A PDF cut from a larger document can keep its object numbers, as pdf.js
        // tests it in issue16091: 41 objects numbered up to 156341 in a file of
        // 107,355 bytes, which MuPDF reads.
        List<PDFobj> objects = TestSupport.Read(
                Encoding.Latin1.GetBytes("156337 0 obj<</Type/Catalog>>endobj\n"));
        Assert.Equal(156337, objects.Count);
        Assert.Equal("/Catalog", objects[156336].GetValue("/Type"));
    }

    [Fact]
    public void AnObjectStreamThatIsNotANumberIsRefused() {
        Assert.Equal("The object stream of the PDF is malformed: \"x\" is not a number.",
                ReadError("1 0 obj<</Type/ObjStm/First x>>stream\n\nendstream endobj"));
        // An object stream with no stream of its own has no objects.
        Assert.Equal("(no error)", ReadError("1 0 obj 1 0 obj/Type/ObjStm/First 0"));
    }

    [Fact]
    public void AReferenceToAnObjectThatIsNotThereHasNoContents() {
        // A page whose /Contents names an object the PDF does not have, and
        // one whose dictionary ends where a value belongs.
        List<PDFobj> objects = TestSupport.Read(Encoding.Latin1.GetBytes(
                "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n"
                + "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n"
                + "3 0 obj<</Type/Page/Parent 2 0 R/Contents 99 0 R>>endobj\n"));
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Single(pages);
        Assert.Null(pages[0].GetContentObject(objects));
        Assert.Null(pages[0].GetResourcesObject(objects));
        Assert.Equal("", pages[0].GetValue("/Contents2"));
    }

    [Fact]
    public void ALengthThatIsNotANumberIsAnError() {
        // The /Length is read for every stream, so a PDF that writes anything
        // there, or that ends before it, has to fail with a message: it read
        // past the tokens in the Java, C# and Go ports.
        Assert.Equal("The /Length of a stream is not a number.",
                ReadError("1 0 obj<</Length stream\nx\nendstream endobj"));
        Assert.Equal("The stream of an object is not in the PDF.",
                ReadError("1 0 obj<</Length 1 stream"));
        // A /Length that names an object with no length of its own.
        Assert.Equal("The /Length of a stream is not a number.",
                ReadError("1 0 obj<</Length 2 0 R>>stream\nx\nendstream endobj\n2 0 obj endobj"));
    }

    [Fact]
    public void AMediaBoxThatIsNotFourNumbersIsLetterSize() {
        // The size of a page is read from its /MediaBox, which a PDF that was
        // read can write as anything: it was four tokens past the key, which
        // trapped in Swift and read past the tokens in the other ports.
        foreach (string box in new string[] {"[0 0 612", "[a b c d]", "5 0 R", "[]", "", "[0 0 0 0]", "[0 0 612 0]"}) {
            List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox " + box + " >>",
            }));
            PageSize size = new PDF().GetPageObjects(objects)[0].GetPageSize();
            Assert.Equal(612f, size.GetWidth());
            Assert.Equal(792f, size.GetHeight());
        }
    }

    [Fact]
    public void AMediaBoxThatIsAnObjectOrRefersToItsNumbersIsRead() {
        // A box that is an object of its own, inherited here, and one whose
        // numbers are, as pdf.js tests them in bug852992_reduced and issue7872:
        // the size of both pages was letter size.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox 5 0 R >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 6 0 R 7 0 R] >>",
            "[0 0 540 190]",
            "250",
            "50",
        }));
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        float[][] sizes = {new float[] {540f, 190f}, new float[] {250f, 50f}};
        for (int i = 0; i < sizes.Length; i++) {
            PageSize size = pages[i].GetPageSize();
            Assert.Equal(sizes[i][0], size.GetWidth());
            Assert.Equal(sizes[i][1], size.GetHeight());
        }
        Assert.Equal("[ 0 0 250 50 ]", pages[1].GetValue("/MediaBox"));

        // A box that refers to the page itself is left as it is, as the fuzz
        // target found it: the page, listed three times, grew each time it was
        // read, to 600 MB.
        objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 3 0 R 3 0 R] /Count 3 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [3 0 R 0 612 792] >>",
        }));
        pages = new PDF().GetPageObjects(objects);
        Assert.Equal("[ 3 0 R 0 612 792 ]", pages[2].GetValue("/MediaBox"));
    }

    [Fact]
    public void ThePageSizeIsTheDistanceBetweenTheCornersOfTheMediaBox() {
        // The box is a rectangle of two opposite corners, in either order, and
        // its origin is not always 0 0: the size is what lies between them.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [9 9 621 801] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [612 792 0 0] >>",
        }));
        foreach (PDFobj page in new PDF().GetPageObjects(objects)) {
            Assert.Equal(612f, page.GetPageSize().GetWidth());
            Assert.Equal(792f, page.GetPageSize().GetHeight());
        }
    }

    // The pages of a PDF that a stamp is drawn on, each with a dictionary that
    // ends where a value belongs or that names an object the file does not have.
    private static readonly string[] BrokenPages = {
        "<< /Type /Page /Parent 2 0 R /Resources",
        "<< /Type /Page /Parent 2 0 R /Resources 99 0 R /Contents 99 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Resources << /Font 99 0 R >> /Contents",
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject 99 0 R >> /Contents 4 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Resources << >> /Contents 4 0 R /MediaBox [0 0 612",
        "<< /Type /Page /Parent 2 0 R /Contents [ 4 0 R",
        "<< /Type /Page /Parent 2 0 R /Contents 4",
        "<< /Type /Page /Parent 2 0 R /Resources << /ExtGState 99 0 R >> /Contents 4 0 R >>",
    };

    [Fact]
    public void APageHoldsTheEntriesItInheritsFromThePageTree() {
        // /Resources, /MediaBox, /CropBox and /Rotate can be written once on
        // a node above the pages, and a page of another program's PDF often
        // carries none of them: such a page read as letter size whatever its
        // size was, and had no resources, so its fonts and images were not
        // copied. The page that has one of its own keeps it.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 595 842]"
                    + " /Resources << /Font << /F1 5 0 R >> >> /Rotate 90 >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        }));
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Equal(595f, pages[0].GetPageSize().GetWidth());
        Assert.Equal(842f, pages[0].GetPageSize().GetHeight());
        Assert.NotNull(pages[0].GetResourcesObject(objects));
        Assert.Equal("90", pages[0].GetValue("/Rotate"));
        Assert.Equal(612f, pages[1].GetPageSize().GetWidth());
        // The entries are added once, however often the pages are returned.
        int size = pages[0].GetDict().Count;
        Assert.Equal(size, new PDF().GetPageObjects(objects)[0].GetDict().Count);
    }

    [Fact]
    public void AResourcesObjectThatNamesItsOwnPageIsAddedToOnce() {
        // The font was added to the page for every "/Resources" left in its
        // dictionary, and adding it grew that dictionary, so a resources
        // object whose /Font names the page itself never ended.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /Resources 4 0 R /Contents 5 0 R >>",
            "<< /Font 3 0 R >>",
            "<< /Length 5 >>\nstream\nHELLO\nendstream",
        }));
        PDFobj page = new PDF().GetPageObjects(objects)[0];
        page.AddResource(CoreFont.HELVETICA, objects);
        Assert.True(page.GetDict().Count <= 32, String.Join(" ", page.GetDict()));
    }

    [Fact]
    public void AStampOnAPageWhoseDictionaryIsBrokenDrawsNothing() {
        // Every one of these crashed a port: the methods that add a font, an
        // image, a content stream or a graphics state to a page that was read
        // indexed its dictionary and the objects of the PDF unchecked.
        foreach (string page in BrokenPages) {
            List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                page,
                "<< /Length 5 >>\nstream\nHELLO\nendstream",
            }));
            List<PDFobj> pages = new PDF().GetPageObjects(objects);
            Assert.Single(pages);
            PDFobj obj = pages[0];
            obj.AddResource(CoreFont.HELVETICA, objects);
            obj.AddContent(Encoding.ASCII.GetBytes("BT ET\n"), objects);
            obj.AddPrefixContent(Encoding.ASCII.GetBytes("q Q\n"), objects);
            obj.SetGraphicsState(new GraphicsState().SetAlphaStroking(0.5f), objects);
            // The objects that were read are written as they are.
            PDF stamped = new PDF(new MemoryStream());
            stamped.AddObjects(objects);
            stamped.Complete();
            // The fonts and the images of the pages are copied into a new PDF.
            PDF imported = new PDF(new MemoryStream());
            imported.AddResourceObjects(objects);
            new Page(imported, Letter.PORTRAIT);
            imported.Complete();
        }
    }

    [Fact]
    public void ADictionaryThatEndsInTheMiddleOfAValueIsClosedThere() {
        List<PDFobj> objects = TestSupport.Read(
                Encoding.Latin1.GetBytes("1 0 obj<</Type/Catalog/Kids[3 0 R\n"));
        Assert.Single(objects);
        Assert.Equal("[ 3 0 R ]", objects[0].GetValue("/Kids"));
        Assert.Equal("", objects[0].GetValue("/Nothing"));
    }

    [Fact]
    public void ThePagesAreTheTreeThatTheCatalogOfTheTrailerNames() {
        // A second page tree with no /Parent, before the one that the catalog
        // names, as pdf.js tests it in issue19281 (a tree of one page left
        // from an earlier version) and in xfa_issue13556 (the pages of an XFA
        // form behind a tree of one page): MuPDF and pdf.js find the pages
        // through the trailer's /Root, and the first tree found was taken.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 4 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /Type /Pages /Kids [5 0 R 6 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 4 0 R /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 4 0 R /MediaBox [0 0 300 300] >>",
        }));
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Equal(2, pages.Count);
        Assert.Equal(5, pages[0].GetNumber());
        Assert.Equal(6, pages[1].GetNumber());
        // A catalog that the trailer does not name, like that of an older
        // version of the document, is not the one whose pages are read.
        string raw = Encoding.Latin1.GetString(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R >>",
            "<< /Type /Pages /Kids [5 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 4 0 R >>",
            "<< /Type /Catalog /Pages 4 0 R >>",
        })).Replace("/Root 1 0 R", "/Root 6 0 R");
        pages = new PDF().GetPageObjects(TestSupport.Read(Encoding.Latin1.GetBytes(raw)));
        Assert.Single(pages);
        Assert.Equal(5, pages[0].GetNumber());
        // Objects with no trailer find the tree that has no /Parent, as before.
        objects = TestSupport.Read(Encoding.Latin1.GetBytes(
                "1 0 obj<</Type/Pages/Kids[2 0 R]/Count 1>>endobj\n"
                + "2 0 obj<</Type/Page/Parent 1 0 R>>endobj\n"));
        Assert.Single(new PDF().GetPageObjects(objects));
    }

    [Fact]
    public void AnEntryForObjectZeroThatIsInUseIsSkipped() {
        // Object 0 heads the list of free objects, and a table that marks it
        // in use, as pdf.js tests it in issue10004, is read as MuPDF reads it:
        // the whole table was refused, and the objects were looked for by
        // scanning.
        string raw = Encoding.Latin1.GetString(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R >>",
        })).Replace("0000000000 65535 f ", "0000000009 00000 n ");
        // The objects follow each other with no white space between them, as
        // there, so that scanning for them does not find them either.
        raw = raw.Replace("\nendobj\n", "\n endobj");
        List<PDFobj> objects = TestSupport.Read(Encoding.Latin1.GetBytes(raw));
        Assert.Single(new PDF().GetPageObjects(objects));
    }

    [Fact]
    public void TheLengthOfAStreamIsTheEntryOfItsDictionary() {
        // A /Length that is the value of another entry, "/Height/Length", as
        // pdf.js tests it in issue19611, is not the /Length of the stream.
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /XObject /Height /Length /Length 5 >>\nstream\nabcde\nendstream",
        }));
        Assert.Equal("abcde", TestSupport.Latin1(objects[0].GetData()));
    }

    // A PDF, without a cross-reference table, so that it is read by scanning,
    // of a catalog, an object stream that holds one object, and a content
    // stream: each Flate, decoding to the given number of bytes.
    internal static byte[] PdfOfStreams(int objectStreamBytes, int contentBytes) {
        var pdf = new System.IO.MemoryStream();
        var latin1 = System.Text.Encoding.Latin1;
        void Write(string text) { byte[] b = latin1.GetBytes(text); pdf.Write(b, 0, b.Length); }
        Write("%PDF-1.5\n");
        Write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        Write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
        var body = new System.Text.StringBuilder("5 0 << /Padding /");
        while (body.Length < objectStreamBytes - 3) {
            body.Append('x');
        }
        body.Append(" >>");
        byte[] stream = Deflate(latin1.GetBytes(body.ToString()));
        Write("3 0 obj\n<< /Type /ObjStm /N 1 /First 4 /Length " + stream.Length
                + " /Filter /FlateDecode >>\nstream\n");
        pdf.Write(stream, 0, stream.Length);
        Write("\nendstream\nendobj\n");
        var ops = new System.Text.StringBuilder();
        for (int i = 0; i < contentBytes / 4; i++) {
            ops.Append("q Q\n");
        }
        byte[] content = Deflate(latin1.GetBytes(ops.ToString()));
        Write("4 0 obj\n<< /Length " + content.Length + " /Filter /FlateDecode >>\nstream\n");
        pdf.Write(content, 0, content.Length);
        Write("\nendstream\nendobj\n");
        Write("trailer\n<< /Root 1 0 R /Size 6 >>\n%%EOF\n");
        return pdf.ToArray();
    }

    internal static byte[] Deflate(byte[] data) {
        var output = new System.IO.MemoryStream();
        using (var zlib = new System.IO.Compression.ZLibStream(output, System.IO.Compression.CompressionLevel.Optimal,
                true)) {
            zlib.Write(data, 0, data.Length);
        }
        return output.ToArray();
    }

    internal static PDFobj ObjectOfNumber(System.Collections.Generic.List<PDFobj> objects, int number) {
        foreach (PDFobj obj in objects) {
            if (obj.number == number) {
                return obj;
            }
        }
        return null;
    }

    // A cross-reference stream of more objects than the PDF has room for, or
    // of offsets past its end, is not taken: the objects are found by
    // scanning, and the entries are not all kept first (review of 11 October
    // 2026, #31).
    [Fact]
    public void ACrossReferenceStreamOfTooManyEntriesIsNotTaken() {
        var pdf = new MemoryStream();
        var latin1 = Encoding.Latin1;
        void Write(string text) { byte[] b = latin1.GetBytes(text); pdf.Write(b, 0, b.Length); }
        Write("%PDF-1.5\n");
        Write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        Write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
        // 200,000 entries of type 1, at offset 0, with /W [1 0 0]
        byte[] rows = new byte[200000];
        Array.Fill(rows, (byte) 1);
        byte[] stream = Deflate(rows);
        long xref = pdf.Length;
        Write("3 0 obj\n<< /Type /XRef /W [1 0 0] /Size 200000 /Root 1 0 R /Length " + stream.Length
                + " /Filter /FlateDecode >>\nstream\n");
        pdf.Write(stream, 0, stream.Length);
        Write("\nendstream\nendobj\n");
        Write("startxref\n" + xref + "\n%%EOF\n");
        var objects = TestSupport.NewPDF().Read(new MemoryStream(pdf.ToArray()));
        Assert.NotNull(ObjectOfNumber(objects, 1));
        Assert.NotNull(ObjectOfNumber(objects, 2));
        Assert.True(objects.Count <= 10, objects.Count + " objects of a PDF of three");
    }

    [Fact]
    public void AStreamIsDecodedWhenItsDataIsFirstAskedFor() {
        var objects = TestSupport.NewPDF().Read(new System.IO.MemoryStream(PdfOfStreams(100, 4000)));
        PDFobj content = ObjectOfNumber(objects, 4);
        Assert.True(content.undecoded, "the content stream is decoded before it is asked for");
        Assert.Null(content.data);
        Assert.Equal(4000, content.GetData().Length);
        Assert.False(content.undecoded);
        // The object stream was read when the PDF was: its object is there.
        Assert.NotEqual("", ObjectOfNumber(objects, 5).GetValue("/Padding"));
    }

    // AddObjects writes every object and reference at generation 0, as the
    // cross-reference table has them: a PDF whose objects had generation 1
    // lost its pages (review of 11 October 2026, #4).
    [Fact]
    public void AddObjectsWritesTheGenerationsAsZero() {
        string[] objects = {
            "<< /Type /Catalog /Pages 2 1 R >>",
            "<< /Type /Pages /Kids [3 1 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 1 R /MediaBox [0 0 612 792] >>",
        };
        StringBuilder sb = new StringBuilder("%PDF-1.4\n");
        List<int> offsets = new List<int>();
        for (int i = 0; i < objects.Length; i++) {
            offsets.Add(sb.Length);
            sb.Append(i + 1).Append(" 1 obj\n").Append(objects[i]).Append("\nendobj\n");
        }
        int xref = sb.Length;
        sb.Append("xref\n0 4\n0000000000 65535 f \n");
        foreach (int offset in offsets) {
            sb.Append(offset.ToString("D10")).Append(" 00001 n \n");
        }
        sb.Append("trailer\n<< /Root 1 1 R /Size 4 >>\nstartxref\n").Append(xref).Append("\n%%EOF\n");
        List<PDFobj> read = TestSupport.Read(Encoding.Latin1.GetBytes(sb.ToString()));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.AddObjects(read);
        pdf.Complete();
        string written = TestSupport.Latin1(stream.ToArray());
        Assert.False(written.Contains(" 1 R") || written.Contains(" 1 obj"),
                "a generation of 1 is written: " + written);
        Assert.Single(TestSupport.NewPDF().GetPageObjects(TestSupport.Read(stream.ToArray())));
    }

    // A page that /Kids lists again has its resources added once, and a name
    // is found in what was added without a look through it: one page listed
    // 2,000 times over 2,000 fonts took two minutes (review of 11 October
    // 2026, #35).
    [Fact]
    public void AddResourceObjectsAddsARepeatedPageOnce() {
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 3 0 R 3 0 R] /Count 3 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>"}));
        PDF pdf = TestSupport.NewPDF();
        pdf.AddResourceObjects(objects);
        var flags = System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance;
        var fonts = (List<string>) typeof(PDF).GetField("importedFonts", flags).GetValue(pdf);
        var names = (Dictionary<string, int>) typeof(PDF).GetField("importedFontNames", flags).GetValue(pdf);
        Assert.Equal("/F1 4 0 R /F2 5 0 R", string.Join(" ", fonts));
        Assert.Equal(4, names["/F2"]);
    }

    // Returns the objects of a PDF of one page of n fonts that /Kids lists n
    // times, under a node of the /MediaBox.
    internal static string[] RepeatedPage(int n) {
        StringBuilder fonts = new StringBuilder();
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < n; i++) {
            fonts.Append(i == 0 ? "" : " ").Append("/F").Append(i).Append(" 4 0 R");
            kids.Append(i == 0 ? "" : " ").Append("3 0 R");
        }
        return new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [" + kids + "] /Count " + n + " /MediaBox [0 0 612 792] >>",
            "<< /Type /Page /Parent 2 0 R /Resources << /Font << " + fonts + " >> >> >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        };
    }

    // A page that /Kids lists again is returned again, but has its entries
    // added once: one page of 2,000 fonts listed 2,000 times copied the page
    // at each, 3.7 GB in Go for a file of 37 KB (review of 12 October 2026,
    // R5).
    [Fact]
    public void ARepeatedPageHasItsEntriesAddedOnce() {
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(RepeatedPage(2000)));
        long before = GC.GetAllocatedBytesForCurrentThread();
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        TestSupport.NewPDF().Merge(objects);
        long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
        Assert.Equal(2000, pages.Count);
        Assert.Same(pages[0], pages[1999]);
        Assert.Equal("[ 0 0 612 792 ]", pages[0].GetValue("/MediaBox"));
        Assert.True(allocated <= 64 << 20, (allocated >> 20) + " MB allocated");
    }

    // Returns the objects of a PDF of n pages under a node of a /CropBox of
    // 20,000 numbers.
    internal static string[] HugeInheritedBox(int n) {
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < n; i++) {
            kids.Append(i == 0 ? "" : " ").Append(3 + i).Append(" 0 R");
        }
        StringBuilder box = new StringBuilder();
        for (int i = 0; i < 20000; i++) {
            box.Append(" 1");
        }
        string[] objects = new string[2 + n];
        objects[0] = "<< /Type /Catalog /Pages 2 0 R >>";
        objects[1] = "<< /Type /Pages /Kids [" + kids + "] /Count " + n
                + " /MediaBox [0 0 612 792] /CropBox [" + box + "] >>";
        for (int i = 0; i < n; i++) {
            objects[2 + i] = "<< /Type /Page /Parent 2 0 R >>";
        }
        return objects;
    }

    // An inherited value too large for what it is, as a /CropBox of 20,000
    // numbers, is not inherited: 1,000 pages under it, a PDF of 117 KB, took
    // 6.2 GB in Go (review of 12 October 2026, R4).
    [Fact]
    public void AnInheritedValueTooLargeForWhatItIsIsNotInherited() {
        List<PDFobj> objects = TestSupport.Read(PdfWithObjects(HugeInheritedBox(1000)));
        long before = GC.GetAllocatedBytesForCurrentThread();
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        TestSupport.NewPDF().Merge(objects);
        long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
        Assert.Equal(1000, pages.Count);
        Assert.Equal("[ 0 0 612 792 ]", pages[0].GetValue("/MediaBox"));
        Assert.Equal("", pages[0].GetValue("/CropBox"));
        Assert.True(allocated <= 64 << 20, (allocated >> 20) + " MB allocated");
    }

    // Returns the objects of a PDF of n pages that share one /Resources of n
    // fonts: an object of its own, or a dictionary in their node.
    internal static string[] SharedResources(int n, bool inNode) {
        StringBuilder fonts = new StringBuilder();
        StringBuilder kids = new StringBuilder();
        for (int i = 0; i < n; i++) {
            fonts.Append(i == 0 ? "" : " ").Append("/F").Append(i).Append(" 4 0 R");
            kids.Append(i == 0 ? "" : " ").Append(5 + i).Append(" 0 R");
        }
        string resources = "<< /Font << " + fonts + " >> >>";
        string node = "<< /Type /Pages /Kids [" + kids + "] /Count " + n + " >>";
        string page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources 3 0 R >>";
        if (inNode) {
            node = "<< /Type /Pages /Kids [" + kids + "] /Count " + n + " /Resources " + resources + " >>";
            page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>";
        }
        string[] objects = new string[4 + n];
        objects[0] = "<< /Type /Catalog /Pages 2 0 R >>";
        objects[1] = node;
        objects[2] = resources;
        objects[3] = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
        Array.Fill(objects, page, 4, n);
        return objects;
    }

    // Pages that share their resources, as an object of their own or from
    // their node, have them added once: 4,000 pages of one resources object of
    // 4,000 fonts allocated 4.8 GB in Go (review of 12 October 2026, R8).
    [Fact]
    public void SharedResourcesAreAddedOnce() {
        var flags = System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance;
        foreach (bool inNode in new bool[] {false, true}) {
            List<PDFobj> objects = TestSupport.Read(PdfWithObjects(SharedResources(2000, inNode)));
            PDF pdf = TestSupport.NewPDF();
            long before = GC.GetAllocatedBytesForCurrentThread();
            pdf.AddResourceObjects(objects);
            long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
            var fonts = (List<string>) typeof(PDF).GetField("importedFonts", flags).GetValue(pdf);
            Assert.Equal(4 * 2000, fonts.Count);
            Assert.True(allocated <= 64 << 20, "in the node " + inNode + ": " + (allocated >> 20) + " MB allocated");
        }
    }

    // A year below 1000 is in four digits, as Go writes it (review of
    // 17 October 2026)
    [Fact]
    public void AYearBelow1000IsInFourDigits() {
        var utcDate = typeof(PDF).GetMethod("UtcDate",
                System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
        Assert.Equal("0999-01-01T00:00:00", (string) utcDate.Invoke(null, new object[] {-30641760000000L}));
        Assert.Equal("0005-01-01T00:00:00", (string) utcDate.Invoke(null, new object[] {-62009366400000L}));
        Assert.Equal("0001-01-01T00:00:00", (string) utcDate.Invoke(null, new object[] {-62135596800000L}));
    }

    // A PDF that cannot be completed leaves the stream open when it is to be
    // left open, and closes it when not (review of 17 October 2026)
    [Fact]
    public void APDFThatFailsLeavesTheStreamAsAsked() {
        foreach (bool leaveOpen in new[] {true, false}) {
            ClosingStream stream = new ClosingStream();
            PDF pdf = new PDF(stream, Compliance.PDF_UA_1);     // with no title
            new Page(pdf, Letter.PORTRAIT);
            Assert.Throws<InvalidOperationException>(() => pdf.Complete(leaveOpen));
            Assert.Equal(!leaveOpen, stream.Closed);
        }
    }
}

/// <summary>The budget of what the streams of a PDF decode to, which the test
/// lowers. PDFobj.MAX_DECODED_TOTAL is shared, and xUnit runs the classes of
/// the tests at the same time, so this one is in a collection that runs alone,
/// and no other test reads a PDF with the budget lowered.</summary>
[Collection("DecodeBudget")]
public class DecodeBudgetTest {
    [Fact]
    public void TheStreamsOfAPDFDecodeToNoMoreThanTheBudgetTogether() {
        int was = PDFobj.MAX_DECODED_TOTAL;
        // 5000 for the streams: the one object of the object stream takes
        // nothing of it, as the PDF is long enough to hold it (R32)
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            // The object stream, read with the PDF, is within the budget, and
            // the content stream is decoded up to what is left of it: 4000
            // of 5000 is left after the object stream of 1000, so a content
            // of 4000 is decoded and one of 4004 is not.
            var objects = TestSupport.NewPDF().Read(new System.IO.MemoryStream(PDFTest.PdfOfStreams(1000, 4000)));
            Assert.Equal(4000, PDFTest.ObjectOfNumber(objects, 4).GetData().Length);
            objects = TestSupport.NewPDF().Read(new System.IO.MemoryStream(PDFTest.PdfOfStreams(1000, 4004)));
            Assert.Null(PDFTest.ObjectOfNumber(objects, 4).GetData());
            // An object stream past the budget is an error, as the PDF cannot
            // be read without its objects.
            var e = Assert.ThrowsAny<System.Exception>(() =>
                    TestSupport.NewPDF().Read(new System.IO.MemoryStream(PDFTest.PdfOfStreams(6000, 0))));
            Assert.Equal("the streams of the PDF decode to more than 5000 bytes together", e.Message);
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // A /Contents array that names one stream again and again is charged to
    // the budget for each copy, as its data is copied each time: past the
    // budget the page has no content (review of 11 October 2026, #29).
    [Fact]
    public void AContentStreamNamedAgainIsChargedAgain() {
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            PDFobj Page(int times) {
                PDFobj obj = new PDFobj();
                obj.dict.Add("/Contents");
                obj.dict.Add("[");
                for (int i = 0; i < times; i++) {
                    obj.dict.Add("4");
                    obj.dict.Add("0");
                    obj.dict.Add("R");
                }
                obj.dict.Add("]");
                return obj;
            }
            // 100 of the object stream, 1000 of the content decoded once,
            // 1001 for each copy: three copies take 4103 of 5000
            var objects = TestSupport.NewPDF().Read(new MemoryStream(PDFTest.PdfOfStreams(100, 1000)));
            PDFobj content = Page(3).GetContentObject(objects);
            Assert.NotNull(content);
            Assert.Equal(3003, content.data.Length);
            // Five take 6105, past it
            objects = TestSupport.NewPDF().Read(new MemoryStream(PDFTest.PdfOfStreams(100, 1000)));
            Assert.Null(Page(5).GetContentObject(objects));
            // The content of pages joined from the same streams is charged for
            // each page, as each page has its copy: 64 pages of /Contents
            // [4 0 R 5 0 R], of a stream of 16 MB, held 1 GB against the budget
            // of 256 MB (review of 12 October 2026, R16). 1100 decoded, and
            // 2002 for each page: two pages take 5104, past it
            objects = TestSupport.NewPDF().Read(new MemoryStream(PDFTest.PdfOfStreams(100, 1000)));
            content = Page(2).GetContentObject(objects);
            Assert.NotNull(content);
            Assert.Equal(2002, content.data.Length);
            Assert.Null(Page(2).GetContentObject(objects));
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // An object stream gives no more objects than its /N says, and each
    // object takes from the PDF's budget: a header of millions of "1 0 " is
    // refused, not millions of objects (review of 11 October 2026, #30).
    [Fact]
    public void AnObjectStreamGivesNoMoreObjectsThanItsN() {
        byte[] ObjectStream(int n, string header) {
            var pdf = new MemoryStream();
            var latin1 = Encoding.Latin1;
            void Write(string text) { byte[] b = latin1.GetBytes(text); pdf.Write(b, 0, b.Length); }
            Write("%PDF-1.5\n");
            Write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
            Write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
            byte[] stream = PDFTest.Deflate(latin1.GetBytes(header + "<< /A 1 >> << /B 2 >>"));
            Write("3 0 obj\n<< /Type /ObjStm /N " + n + " /First " + header.Length + " /Length " + stream.Length
                    + " /Filter /FlateDecode >>\nstream\n");
            pdf.Write(stream, 0, stream.Length);
            Write("\nendstream\nendobj\n");
            Write("trailer\n<< /Root 1 0 R /Size 7 >>\n%%EOF\n");
            return pdf.ToArray();
        }
        // /N 1 of a header of two: object 5 alone
        var objects = TestSupport.NewPDF().Read(new MemoryStream(ObjectStream(1, "5 0 6 11 ")));
        Assert.NotNull(PDFTest.ObjectOfNumber(objects, 5));
        Assert.Null(PDFTest.ObjectOfNumber(objects, 6));
        // The header is read no further than its /N: one of 16 MB was split
        // into its tokens first (review of 12 October 2026, R6)
        byte[] longPDF = ObjectStream(1, "5 0 " + new StringBuilder().Insert(0, "1 0 ", 4 << 20));
        long before = GC.GetAllocatedBytesForCurrentThread();
        TestSupport.NewPDF().Read(new MemoryStream(longPDF));
        long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
        Assert.True(allocated <= 128 << 20, (allocated >> 20) + " MB allocated");
        // A header of more objects than the budget takes is refused
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 100 * PDF.OBJECT_COST;
        try {
            string header = new StringBuilder().Insert(0, "1 0 ", 1000).ToString();
            Assert.ThrowsAny<Exception>(() =>
                    TestSupport.NewPDF().Read(new MemoryStream(ObjectStream(1000, header))));
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // The objects of the object streams of a PDF long enough to hold them take
    // nothing of its budget: each took the cost of an object, and a real PDF of
    // 5 MB of 1.1 million objects was refused; a short one that makes as many
    // is still refused (review of 12 October 2026, R32).
    [Fact]
    public void APDFLongEnoughForTheObjectsOfItsObjectStreamsIsRead() {
        byte[] Objects(int n, int padding) {
            var header = new StringBuilder();
            var body = new StringBuilder();
            for (int i = 0; i < n; i++) {
                header.Append(10 + i).Append(' ').Append(5 * i).Append(' ');
                body.Append("null ");
            }
            var pdf = new MemoryStream();
            var latin1 = Encoding.Latin1;
            void Write(string text) { byte[] b = latin1.GetBytes(text); pdf.Write(b, 0, b.Length); }
            Write("%PDF-1.5\n%" + new string('x', padding) + "\n");
            Write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
            Write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
            byte[] stream = PDFTest.Deflate(latin1.GetBytes(header.ToString() + body));
            Write("3 0 obj\n<< /Type /ObjStm /N " + n + " /First " + header.Length + " /Length " + stream.Length
                    + " /Filter /FlateDecode >>\nstream\n");
            pdf.Write(stream, 0, stream.Length);
            Write("\nendstream\nendobj\ntrailer\n<< /Root 1 0 R /Size 3 >>\n%%EOF\n");
            return pdf.ToArray();
        }
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 1000 * PDF.OBJECT_COST;
        try {
            var objects = TestSupport.NewPDF().Read(new MemoryStream(Objects(3000, 40000)));
            Assert.NotNull(PDFTest.ObjectOfNumber(objects, 3009));
            Assert.ThrowsAny<Exception>(() => TestSupport.NewPDF().Read(new MemoryStream(Objects(3000, 0))));
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // The output of ASCII85Decode is taken from the budget, as the other
    // filters' is: a stream of 'z's after FlateDecode decodes to four bytes
    // for each, past the budget (review of 11 October 2026, #32).
    [Fact]
    public void TheOutputOfASCII85IsChargedToTheBudget() {
        byte[] Pdf(int zs) {
            var pdf = new MemoryStream();
            var latin1 = Encoding.Latin1;
            void Write(string text) { byte[] b = latin1.GetBytes(text); pdf.Write(b, 0, b.Length); }
            Write("%PDF-1.5\n");
            Write("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
            Write("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
            byte[] stream = PDFTest.Deflate(latin1.GetBytes(new string('z', zs) + "~>"));
            Write("4 0 obj\n<< /Length " + stream.Length + " /Filter [/FlateDecode /ASCII85Decode] >>\nstream\n");
            pdf.Write(stream, 0, stream.Length);
            Write("\nendstream\nendobj\n");
            Write("trailer\n<< /Root 1 0 R /Size 5 >>\n%%EOF\n");
            return pdf.ToArray();
        }
        int was = PDFobj.MAX_DECODED_TOTAL;
        PDFobj.MAX_DECODED_TOTAL = 5000;
        try {
            // 500 'z's, 502 bytes deflated and 2000 decoded, within it
            var objects = TestSupport.NewPDF().Read(new MemoryStream(Pdf(500)));
            Assert.Equal(2000, PDFTest.ObjectOfNumber(objects, 4).GetData().Length);
            // 2000, 8000 bytes, past it
            objects = TestSupport.NewPDF().Read(new MemoryStream(Pdf(2000)));
            Assert.Null(PDFTest.ObjectOfNumber(objects, 4).GetData());
        } finally {
            PDFobj.MAX_DECODED_TOTAL = was;
        }
    }

    // The creation date is worked out by hand, as new PDF() took 5.5 ms of the
    // first PDF of a process with the culture's ToString: it gives what
    // ToString gives, at the edges of the days, the months, the leap years and
    // the centuries, and at times all over four centuries.
    [Fact]
    public void TheCreationDateIsThatOfToString() {
        var utcDate = typeof(PDF).GetMethod("UtcDate",
                System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
        long[] edges = {0L, 86399999L, 86400000L, 951782400000L, 951868799000L, 4107542400000L,
                4107456000000L, 1767225599999L, 1767225600000L, 253402300799000L};
        var random = new Random(15);
        for (int i = 0; i < 10000 + edges.Length; i++) {
            long millis = i < edges.Length ? edges[i] : (long) (random.NextDouble() * 13600000000000L);
            string want = DateTimeOffset.FromUnixTimeMilliseconds(millis).UtcDateTime.ToString(
                    "yyyy-MM-dd'T'HH:mm:ss", System.Globalization.CultureInfo.InvariantCulture);
            Assert.Equal(want, (string) utcDate.Invoke(null, new object[] {millis}));
        }
    }
}

[CollectionDefinition("DecodeBudget", DisableParallelization = true)]
public class DecodeBudgetCollection {
}
}

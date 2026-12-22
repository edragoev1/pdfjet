/*
 * ReviewWriterTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using Xunit;

namespace PDFjet.NET {
// The tests of the writer: the catalog, the structure tree, the annotations,
// the metadata and the files a document carries.
public class ReviewWriterTest {
    // Writes a document of the compliance with a heading on its one page,
    // drawn with draw, and returns it.
    private static string Document(Compliance compliance, Action<PDF, Page> draw) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, compliance).SetTitle("Test");
        pdf.objectStreamsOff = true; // Its elements read in its bytes
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(TestSupport.Helvetica(pdf), "Heading")
                .SetStructureType(StructElem.H1).SetLocation(50f, 50f).DrawOn(page);
        if (draw != null) {
            draw(pdf, page);
        }
        pdf.Complete();
        return TestSupport.Latin1(stream.ToArray());
    }

    private static int Count(string text, string part) {
        return text.Split(part).Length - 1;
    }

    [Fact]
    public void APDFAOfLevelBIsNotTagged() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        foreach (Compliance compliance in new Compliance[] {
                Compliance.PDF_A_1B, Compliance.PDF_A_2B, Compliance.PDF_A_3B}) {
            string raw = Document(compliance, null);
            foreach (string entry in new string[] {"/StructTreeRoot", "/MarkInfo", "/Tabs /S", "/StructParents",
                    "/StructElem"}) {
                Assert.False(raw.Contains(entry), compliance + " has " + entry);
            }
            foreach (string entry in new string[] {"/Lang <", "/DisplayDocTitle true"}) {
                Assert.True(raw.Contains(entry), compliance + " has no " + entry);
            }
        }
        foreach (Compliance compliance in new Compliance[] {
#pragma warning disable CS0618 // PDF_A_3A is deprecated, and still written
                Compliance.PDF_A_1A, Compliance.PDF_A_2A, Compliance.PDF_A_3A,
#pragma warning restore CS0618
                Compliance.PDF_UA_1, Compliance.PDF_A_3A_UA_1}) {
            string raw = Document(compliance, null);
            foreach (string entry in new string[] {"/StructTreeRoot", "/MarkInfo <</Marked true>>", "/Tabs /S",
                    "/StructParents 0"}) {
                Assert.True(raw.Contains(entry), compliance + " has no " + entry);
            }
        }
    }

    [Fact]
    public void TheNoticeOfAFontIsEscapedInItsMetadata() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.AddMetadataObject("Copyright A & B <c>", true);
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Contains("Copyright A &amp; B &lt;c&gt;", raw);

        List<PDFobj> objects = new List<PDFobj>();
        Font font = TestSupport.Helvetica(TestSupport.NewPDF());
        font.info = "Copyright A & B";
        int number = FontObjects.AddMetadataObject(objects, font);
        string xml = Encoding.UTF8.GetString(objects[number - 1].stream);
        Assert.Contains("Copyright A &amp; B", xml);
    }

    // Draws a square, a circle, a polygon, a note and a file.
    private static void Annotations(PDF pdf, Page page) {
        SquareAnnotation square = new SquareAnnotation();
        square.SetLocation(100f, 100f);
        square.SetSize(50f, 50f);
        square.SetContents("A square");
        square.DrawOn(page);
        CircleAnnotation circle = new CircleAnnotation();
        circle.SetLocation(200f, 100f);
        circle.SetSize(80f, 40f);
        circle.SetContents("A circle");
        circle.DrawOn(page);
        PolygonAnnotation polygon = new PolygonAnnotation().SetVertices(new float[] {0f, 0f, 50f, 0f, 25f, 40f});
        polygon.SetLocation(300f, 300f);
        polygon.SetContents("A polygon");
        polygon.DrawOn(page);
        TextAnnotation note = new TextAnnotation();
        note.SetLocation(100f, 400f);
        note.SetSize(20f, 20f);
        note.SetContents("A note");
        note.DrawOn(page);
        // A file attached to a page, which PDF/A refuses: in a PDF/A document
        // the four others alone
        if (pdf.IsPDFA()) {
            return;
        }
        EmbeddedFile file = new EmbeddedFile(pdf, "a.txt", new MemoryStream(Encoding.UTF8.GetBytes("A file")), false);
        FileAttachment attachment = new FileAttachment(file);
        attachment.SetLocation(200f, 400f);
        attachment.SetContents("A file");
        attachment.DrawOn(page);
    }

    [Fact]
    public void ACarriageReturnInATitleIsAReferenceInTheMetadata() {
        // An XML reader turns it into a line feed, and PDF/A refused the title
        // (review of 30 October 2026, B9).
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_A_2B);
        pdf.SetTitle("One\rTwo");
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        Assert.Contains(">One&#13;Two</rdf:li>", TestSupport.Latin1(stream.ToArray()));
    }

    [Fact]
    public void ALanguageSetOnAnyPDFIsInItsCatalog() {
        // SetLanguage did nothing on a PDF that is not of PDF/A or PDF/UA, which
        // says no language of itself (review of 30 October 2026, B12).
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        Assert.DoesNotContain("/Lang <", TestSupport.Latin1(stream.ToArray()));
        stream = new MemoryStream();
        pdf = new PDF(stream);
        pdf.SetLanguage("fr-CA");
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        Assert.Contains("/Lang <" + Util.ToHexString(Encoding.ASCII.GetBytes("fr-CA")) + ">",
                TestSupport.Latin1(stream.ToArray()));
    }

    [Fact]
    public void AnEmbeddedFileIsNamedWithoutItsFolders() {
        // A path of Windows put its folders, the name of the user in them, in
        // the /F of the PDF (review of 30 October 2026, F1).
        string folder = Directory.CreateTempSubdirectory("pdfjet").FullName;
        string path = System.IO.Path.Combine(folder, "C:\\Users\\alice\\x.xml");
        File.WriteAllBytes(path, Encoding.ASCII.GetBytes("<a/>"));
        try {
            EmbeddedFile file = new EmbeddedFile(TestSupport.NewPDF(), path, false);
            Assert.Equal("x.xml", file.fileName);
        } finally {
            Directory.Delete(folder, true);
        }
    }

    [Fact]
    public void AScaleIsWrittenWithItsDecimals() {
        // Hundredths made 0.125 a scale of 0.13, and 0.004 a matrix of zeros
        // that drew nothing (review of 30 October 2026, B6).
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Stamp stamp = new Stamp(pdf).SetSize(50f, 50f);
        stamp.Complete();
        stamp.ScaleBy(0.125f).SetLocation(50f, 50f).DrawOn(page);
        stamp.ScaleBy(0.004f).SetLocation(50f, 50f).DrawOn(page);
        Container container = new Container(100f, 100f);
        container.Add(new Rect(0f, 0f, 10f, 10f));
        container.ScaleBy(0.125f).SetLocation(50f, 50f).DrawOn(page);
        page.DrawContents(new byte[] {(byte) 'n'}, 10f, 20f, 30f, 0.125f, 0.004f);
        float[] values = new float[9];
        values[Page.MSCALE_X] = 0.125f;
        values[Page.MSKEW_X] = 0.004f;
        values[Page.MSKEW_Y] = 0.006f;
        values[Page.MSCALE_Y] = 0.375f;
        page.Transform(values);
        string content = TestSupport.Content(page);
        Assert.Contains("0.004 0 0 0.004 0 0 cm\n", content);
        Assert.Contains("\n0.125 0 0 0.004 ", content);
        Assert.Contains("\n0.125 0.004 0.006 0.375 ", content);
        Assert.Equal(2, content.Split("0.125 0 0 0.125 0 0 cm\n").Length - 1);
    }

    [Fact]
    public void EveryAnnotationIsPrintedAndHasAnAppearance() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
#pragma warning disable CS0618 // PDF_A_3A is deprecated, and still written
        foreach (Compliance compliance in new Compliance[] {Compliance.PDF_1_7, Compliance.PDF_A_2B,
                Compliance.PDF_A_3A}) {
#pragma warning restore CS0618
            string raw = Document(compliance, Annotations);
            int want = compliance == Compliance.PDF_1_7 ? 5 : 4;  // No file attached in PDF/A
            Assert.Equal(want, Count(raw, "/Type /Annot\n"));
            Assert.Equal(want, Count(raw, "/F 4\n"));
            Assert.Equal(want, Count(raw, "/AP <</N "));
            Assert.Equal(want, Count(raw, "/Subtype /Form\n"));
        }
        // The square is drawn in its fill color in its box, which is its rectangle.
        string pdf = Document(Compliance.PDF_1_7, Annotations);
        Assert.Contains("/BBox [100 642 150 692]\n/Length 34\n>>\nstream\n0.5 0.5 0.5 rg\n100 642 50 50 re f\n", pdf);
        // The note and the file are drawn as their icons, scaled to their boxes.
        Assert.Contains("q\n20 0 0 20 100 372 cm\n" + Annotation.NoteIcon + "Q\n", pdf);
        Assert.Contains("q\n24 0 0 24 200 368 cm\n" + Annotation.PushPinIcon + "Q\n", pdf);
    }

    [Fact]
    public void TheRectangleOfAnAnnotationIsFromItsLowerLeftCorner() {
        string raw = Document(Compliance.PDF_1_7, (pdf, page) => {
            Annotations(pdf, page);
            new TextLine(TestSupport.Helvetica(pdf), "Link").SetURIAction("https://pdfjet.com")
                    .SetLocation(50f, 100f).DrawOn(page);
        });
        foreach (string rect in new string[] {
                "/Rect [100 642 150 692]", "/Rect [200 652 280 692]", "/Rect [300 452 350 492]",
                "/Rect [100 372 120 392]", "/Rect [200 368 224 392]"}) {
            Assert.Contains(rect, raw);
        }
        var rects = Regex.Matches(raw, @"/Rect \[(\S+) (\S+) (\S+) (\S+)\]");
        Assert.Equal(6, rects.Count);
        foreach (Match m in rects) {
            float[] v = new float[4];
            for (int i = 0; i < 4; i++) {
                v[i] = float.Parse(m.Groups[i + 1].Value, CultureInfo.InvariantCulture);
            }
            Assert.True(v[0] <= v[2] && v[1] <= v[3], m.Value);
        }
    }

    [Fact]
    public void AShapeThatIsNotOpaqueIsDrawnWithItsOpacity() {
        string raw = Document(Compliance.PDF_1_7, (pdf, page) => {
            SquareAnnotation square = new SquareAnnotation();
            square.SetLocation(100f, 100f);
            square.SetSize(50f, 50f);
            square.SetOpacity(0.5f);
            square.SetContents("A square");
            square.DrawOn(page);
        });
        Assert.Contains("/BBox [100 642 150 692]\n/Resources <</ExtGState <</GS0 <</CA 0.5 /ca 0.5>>>>>>\n" +
                "/Length 42\n>>\nstream\n/GS0 gs\n0.5 0.5 0.5 rg\n100 642 50 50 re f\n", raw);
    }

    [Fact]
    public void APDFA1MapsTheElementOfAnAnnotationToASpan() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        // PDF/A-1, of PDF 1.4, does not know the type Annot, of PDF 1.5: it is
        // role-mapped there (veraPDF, PDF/A-1 6.8.3.4), and not in PDF/A-2.
        foreach (Compliance level in new Compliance[] {Compliance.PDF_A_1A, Compliance.PDF_A_2A}) {
            string raw = Document(level, (pdf, page) => {
                SquareAnnotation square = new SquareAnnotation();
                square.SetLocation(100f, 100f);
                square.SetSize(50f, 50f);
                square.SetContents("A square");
                square.DrawOn(page);
            });
            Assert.True((level == Compliance.PDF_A_1A) == raw.Contains("/Annot /Span"), level.ToString());
        }
    }

    [Fact]
    public void APDFA1DrawsAShapeThatIsNotOpaqueOpaque() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        // PDF/A-1 has no transparency: the opacity is ignored there, and kept
        // in the other levels.
        foreach (Compliance level in new Compliance[] {
                Compliance.PDF_A_1B, Compliance.PDF_A_1A, Compliance.PDF_A_2B, Compliance.PDF_1_7}) {
            string raw = Document(level, (pdf, page) => {
                SquareAnnotation square = new SquareAnnotation();
                square.SetLocation(100f, 100f);
                square.SetSize(50f, 50f);
                square.SetOpacity(0.5f);
                square.SetContents("A square");
                square.DrawOn(page);
            });
            bool transparent = level != Compliance.PDF_A_1B && level != Compliance.PDF_A_1A;
            foreach (string entry in new string[] {"/CA ", "/ExtGState", "/GS0 gs"}) {
                Assert.True(transparent == raw.Contains(entry), level + ": " + entry);
            }
            if (!transparent) {
                Assert.Contains("/Length 34\n>>\nstream\n0.5 0.5 0.5 rg\n100 642 50 50 re f\n", raw);
            }
        }
    }

    [Fact]
    public void ALinkToADestinationTheDocumentDoesNotHaveIsRefused() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(TestSupport.Helvetica(pdf), "Nowhere").SetGoToAction("missing").SetLocation(50f, 100f).DrawOn(
                page);
        Assert.Equal("The link goes to the destination missing, which the document does not have.",
                Assert.Throws<InvalidOperationException>(() => pdf.Complete()).Message);
    }

    [Fact]
    public void TheTypesOfPDF20AreMappedInTheRoleMap() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        Assert.DoesNotContain("/RoleMap", Document(Compliance.PDF_UA_1, null));
        string raw = Document(Compliance.PDF_UA_1, (pdf, page) => {
            Font font = TestSupport.Helvetica(pdf);
            new TextLine(font, "Strong").SetStructureType(StructElem.STRONG).SetLocation(50f, 100f).DrawOn(page);
            new TextLine(font, "Title").SetStructureType(StructElem.TITLE).SetLocation(50f, 120f).DrawOn(page);
        });
        Assert.Contains("/RoleMap << /Title /P /Strong /Span >>\n", raw);
    }

    [Fact]
    public void ATextLineOfTheTypeArtifactIsAnArtifact() {
        PDF pdf = new PDF(new MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(TestSupport.Helvetica(pdf), "Header")
                .SetStructureType(StructElem.ARTIFACT).SetLocation(50f, 50f).DrawOn(page);
        string content = TestSupport.Content(page);
        Assert.Contains("/Artifact BMC\n", content);
        Assert.DoesNotContain("/Artifact <<", content);
        Assert.Empty(page.structures);

        PDF pdf2 = new PDF(new MemoryStream(), Compliance.PDF_UA_1);
        Page page2 = new Page(pdf2, Letter.PORTRAIT);
        Assert.Equal("An artifact is not a structure element: draw it between AddArtifactBMC and AddEMC.",
                Assert.Throws<InvalidOperationException>(() => page2.BeginStructElement(StructElem.ARTIFACT)).Message);
    }

    [Fact]
    public void AnAnnotationOnAWrittenPageOfATaggedDocumentIsRefused() {
        PDF pdf = new PDF(new MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
        Page page1 = new Page(pdf, Letter.PORTRAIT);
        new Page(pdf, Letter.PORTRAIT);
        SquareAnnotation square = new SquareAnnotation();
        square.SetContents("Late");
        Assert.Equal("The page was already written to the PDF: "
                + "draw on a page before creating the next page or completing the PDF.",
                Assert.Throws<InvalidOperationException>(() => square.DrawOn(page1)).Message);
        Assert.Empty(page1.annots);
    }

    [Fact]
    public void APDFUADocumentNeedsATitle() {
        foreach (Compliance compliance in new Compliance[] {Compliance.PDF_UA_1, Compliance.PDF_A_3A_UA_1}) {
            PDF pdf = new PDF(new MemoryStream(), compliance).SetTitle(" ");
            new Page(pdf, Letter.PORTRAIT);
            Assert.Equal("A PDF/UA document needs a title: use SetTitle.",
                    Assert.Throws<InvalidOperationException>(() => pdf.Complete()).Message);
        }
    }

    [Fact]
    public void AnAnnotationOfATaggedDocumentNeedsADescription() {
        PDF pdf = new PDF(new MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
        Page page = new Page(pdf, Letter.PORTRAIT);
        Assert.Equal("An annotation of a tagged document, PDF/UA or PDF/A of level A, "
                + "needs contents, a title or an alternative description.",
                Assert.Throws<InvalidOperationException>(() => new SquareAnnotation().DrawOn(page)).Message);
        // One that is not tagged needs none.
        PDF pdf2 = TestSupport.NewPDF();
        new SquareAnnotation().DrawOn(new Page(pdf2, Letter.PORTRAIT));
        pdf2.Complete();
    }

    // Returns the text as the writer writes a text string that is not encrypted.
    private static string TextString(string text) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        int start = (int) stream.Length;
        pdf.AppendTextString(text);
        return TestSupport.Latin1(stream.ToArray()).Substring(start);
    }

    [Fact]
    public void TheInformationSaysWhatTheMetadataSays() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_A_2B);
        pdf.SetTitle("A\u0001B\uD800C￾D\tE").SetAuthor("F\u0002G");
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        string raw = Encoding.UTF8.GetString(stream.ToArray());
        Assert.Contains("<rdf:li xml:lang=\"x-default\">ABCD\tE</rdf:li>", raw);
        Assert.Contains("/Title " + TextString("ABCD\tE") + "\n", raw);
        Assert.Contains("<rdf:li>FG</rdf:li>", raw);
        Assert.Contains("/Author " + TextString("FG") + "\n", raw);
    }

    [Fact]
    public void TheDateOfAnEmbeddedFileIsEncrypted() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        string date = pdf.GetDate();
        new EmbeddedFile(pdf, "a.xml", new MemoryStream(Encoding.UTF8.GetBytes("<a/>")),
                false, "text/xml", Relationship.DATA, null);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.DoesNotContain(date, raw);
        Assert.DoesNotContain(Util.ToHexString(Encoding.ASCII.GetBytes(date)), raw);
        Assert.Contains("/ModDate <", raw);
    }

    // A stream that says whether it was closed.
    private sealed class ClosingStream : MemoryStream {
        internal bool closed = false;

        public override void Close() {
            closed = true;
            base.Close();
        }
    }

    [Fact]
    public void CompleteClosesTheStreamWhenItFails() {
        ClosingStream stream = new ClosingStream();
        PDF pdf = new PDF(stream);
        Assert.Throws<InvalidOperationException>(() => pdf.Complete());
        Assert.True(stream.closed, "the stream is open");
    }

    [Fact]
    public void TheLayersAreOrderedByTheirUTF16Names() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        List<OptionalContentGroup> groups = new List<OptionalContentGroup>();
        foreach (string name in new string[] {"", "b", "a", "😀", "a"}) {
            OptionalContentGroup group = new OptionalContentGroup(pdf, name);
            group.Add(new Rect(10f, 10f, 20f, 20f));
            group.DrawOn(page);
            groups.Add(group);
        }
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        StringBuilder order = new StringBuilder("/Order [");
        foreach (int i in new int[] {2, 4, 1, 3, 0}) {
            order.Append(' ').Append(groups[i].objNumber.ToString(CultureInfo.InvariantCulture)).Append(" 0 R ");
        }
        Assert.Contains(order + "]\n", raw);
    }

    [Fact]
    public void APDFA3FileNeedsAMediaType() {
#pragma warning disable CS0618 // PDF_A_3A is deprecated, and still written
        foreach (Compliance compliance in new Compliance[] {Compliance.PDF_A_3A, Compliance.PDF_A_3B,
                Compliance.PDF_A_3A_UA_1}) {
#pragma warning restore CS0618
            PDF pdf = new PDF(new MemoryStream(), compliance);
            EmbeddedFile file = new EmbeddedFile(pdf, "a.xml", new MemoryStream(Encoding.UTF8.GetBytes("<a/>")),
                    false, null, Relationship.DATA, "Data.");
            Assert.Equal("The file a.xml was embedded without a media type, "
                    + "which a file of a document of PDF/A-3 needs.",
                    Assert.Throws<ArgumentException>(() => pdf.AddAssociatedFile(file)).Message);
        }
        PDF pdf2 = TestSupport.NewPDF();
        pdf2.AddAssociatedFile(new EmbeddedFile(pdf2, "a.xml", new MemoryStream(Encoding.UTF8.GetBytes("<a/>")),
                false, null, Relationship.DATA, "Data."));
    }

    [Fact]
    public void TheProducerIsTheVersionOfTheLibrary() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();
        Assert.Contains("/Producer " + TextString("PDFjet 9.2.10"), TestSupport.Latin1(stream.ToArray()));
    }

    [Fact]
    public void ANegativeNumberHasAnASCIIMinusInEveryCulture() {
        CultureInfo culture = CultureInfo.CurrentCulture;
        try {
            CultureInfo.CurrentCulture = new CultureInfo("sv-SE");
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            int start = (int) stream.Length;
            pdf.Append(-3);
            Assert.Equal("-3", TestSupport.Latin1(stream.ToArray()).Substring(start));
        } finally {
            CultureInfo.CurrentCulture = culture;
        }
    }

    [Fact]
    public void AnEndStructElementWithoutABeginIsRecorded() {
        PDF pdf = TestSupport.NewPDF();
        Page page = new Page(pdf, Letter.PORTRAIT);
        Assert.Equal("EndStructElement was called without a matching BeginStructElement.",
                Assert.Throws<InvalidOperationException>(() => page.EndStructElement()).Message);
        Assert.Equal("The PDF was not completed because of an earlier error: "
                + "EndStructElement was called without a matching BeginStructElement.",
                Assert.Throws<InvalidOperationException>(() => pdf.Complete()).Message);
    }

    [Fact]
    public void TheHexadecimalOfATextIsItsUTF16() {
        Assert.Equal("FEFF0041007A00E9D83DDE00", Page.ToUTF16Hex("Azé😀"));
        Assert.Equal("00ff7f10", Util.ToHexString(new byte[] {0, 0xFF, 0x7F, 0x10}));
    }

    [Fact]
    public void TheFontFileRefersToItsMetadataWhoseNoticeIsEscaped() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_A_2B);
        // Noto Sans JP, which this test read before 9.1.7, has "&" in its
        // designer and its description; no font PDFjet carries has one in
        // its names, so the license of IBM Plex Sans is made to say "with &
        // FAQ" in place of "with a FAQ", a character for a character.
        byte[] ttf = TestSupport.FontBytes("tests/fonts/IBMPlexSans-Regular.ttf");
        byte[] withA = Encoding.BigEndianUnicode.GetBytes(" with a FAQ");
        int at = -1;
        for (int i = 0; at == -1 && i + withA.Length <= ttf.Length; i++) {
            if (new ReadOnlySpan<byte>(ttf, i, withA.Length).SequenceEqual(withA)) {
                at = i;
            }
        }
        Assert.True(at != -1, "the license of the font has no \"with a FAQ\"");
        ttf[at + 2 * " with ".Length + 1] = (byte) '&';
        Font font = new Font(pdf, new MemoryStream(ttf));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Hello").SetLocation(50f, 50f).DrawOn(page);
        pdf.Complete();
        string raw = Encoding.UTF8.GetString(stream.ToArray());
        Assert.Matches(
                @"\d+ 0 obj\n<<\n/Filter /FlateDecode\n/Length1 \d+\n/Metadata \d+ 0 R\n/Length \d+\n>>\nstream\n",
                raw);
        Assert.Contains("<xmpRights:UsageTerms>", raw);
        Assert.Contains(" &amp; ", raw);
    }
    // A document of PDF/A or PDF/UA refuses a font that is not embedded, and one
    // of PDF/A a file attached to a page or embedded but not as an associated
    // file of PDF/A-3: each was written, and the document was not what it said
    // (review of 11 October 2026, #5 and #6).
    [Fact]
    public void ACompliantDocumentRefusesWhatItCannotBe() {
        Func<Compliance, Action<PDF, Page>, Exception> complete = (compliance, draw) => {
            PDF pdf = new PDF(new MemoryStream(), compliance).SetTitle("Test");
            Page page = new Page(pdf, Letter.PORTRAIT);
            draw(pdf, page);
            return Record.Exception(() => pdf.Complete());
        };
        Func<Func<PDF, Font>, Action<PDF, Page>> text = font => (pdf, page) =>
                new TextLine(font(pdf), "Text").SetLocation(50f, 50f).DrawOn(page);
#pragma warning disable CS0618 // PDF_A_3A is deprecated, and still written
        foreach (Compliance compliance in new Compliance[] {
                Compliance.PDF_UA_1, Compliance.PDF_A_1B, Compliance.PDF_A_3A}) {
#pragma warning restore CS0618
            Exception problem = complete(compliance, text(TestSupport.Helvetica));
            Assert.True(problem is InvalidOperationException
                    && problem.Message.Contains("The font Helvetica is not embedded"),
                    compliance + ": Helvetica: " + problem);
            problem = complete(compliance, text(TestSupport.PlexSans));
            Assert.True(problem == null, compliance + ": IBM Plex Sans: " + problem);
        }
        Action<PDF, Page> attach = (pdf, page) => {
            text(TestSupport.PlexSans)(pdf, page);
            EmbeddedFile file = new EmbeddedFile(pdf, "a.txt", new MemoryStream(Encoding.UTF8.GetBytes("A file")),
                    false);
            new FileAttachment(file).DrawOn(page);
        };
        Action<PDF, Page> embed = (pdf, page) => {
            text(TestSupport.PlexSans)(pdf, page);
            new EmbeddedFile(pdf, "a.txt", new MemoryStream(Encoding.UTF8.GetBytes("A file")), false);
        };
        foreach (Compliance compliance in new Compliance[] {
                Compliance.PDF_A_1B, Compliance.PDF_A_2B, Compliance.PDF_A_3B}) {
            Exception problem = complete(compliance, attach);
            Assert.True(problem is InvalidOperationException
                    && problem.Message.Contains("cannot have a file attached to a page"),
                    compliance + ": a file attached: " + problem);
            problem = complete(compliance, embed);
            Assert.True(problem is InvalidOperationException
                    && problem.Message.Contains("but as an associated file"),
                    compliance + ": a file embedded: " + problem);
        }
        // Outside PDF/A a file is attached as before
        Exception attached = complete(Compliance.PDF_UA_1, attach);
        Assert.True(attached == null, "PDF/UA: a file attached: " + attached);
        // A file of PDF/A-3 attached to a page is taken when the document
        // carries it as an associated file too (review of 12 October 2026, R24)
        Action<PDF, Page> associated = (pdf, page) => {
            text(TestSupport.PlexSans)(pdf, page);
            EmbeddedFile file = new EmbeddedFile(pdf, "data.xml", new MemoryStream(Encoding.UTF8.GetBytes("<a/>")),
                    false,
                    "text/xml", Relationship.DATA, "The data");
            pdf.AddAssociatedFile(file);
            new FileAttachment(file).DrawOn(page);
        };
        Exception both = complete(Compliance.PDF_A_3B, associated);
        Assert.True(both == null, "PDF/A-3: an associated file attached: " + both);
        // An associated file of another PDF is refused, as an attached one is
        // (review of 12 October 2026, R11)
        EmbeddedFile foreign = new EmbeddedFile(new PDF(new MemoryStream()), "data.xml",
                new MemoryStream(Encoding.UTF8.GetBytes("<a/>")), false, "text/xml", Relationship.DATA, "The data");
        PDF other = new PDF(new MemoryStream(), Compliance.PDF_A_3B);
        var e = Assert.Throws<ArgumentException>(() => other.AddAssociatedFile(foreign));
        Assert.Equal("The embedded file belongs to another PDF.", e.Message);
    }

    // Reads the PDF, encrypted with no user password, and returns the strings
    // after the key in its objects, as a reader decrypts them.
    private static List<string> DecryptedStrings(byte[] pdf, string key) {
        List<string> values = new List<string>();
        foreach (PDFobj obj in TestSupport.Read(pdf, "")) {
            for (int i = 0; i + 1 < obj.dict.Count; i++) {
                if (obj.dict[i] == key) {
                    values.Add(TestSupport.Latin1(Decryptor.ToBytes(obj.dict[i + 1])));
                }
            }
        }
        return values;
    }

    // Returns a document of the compliance, written to the stream, encrypted
    // with no passwords.
    private static PDF EncryptedDoc(Stream stream, Compliance compliance) {
        PDF pdf = new PDF(stream, compliance).SetTitle("Test");
        pdf.SetEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        return pdf;
    }

    // The strings of the system of characters of a CJK font, Adobe and the
    // ordering, are encrypted in an encrypted document: written as they were,
    // a reader decrypted them to nothing, and the CMap matched no font (review
    // of 11 October 2026, #19).
    [Fact]
    public void TheCharactersOfACJKFontAreEncrypted() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = EncryptedDoc(stream, Compliance.PDF_1_7);
        Font font = new Font(pdf, CJKFont.KOZ_MIN_PRO_VI_REGULAR);
        new TextLine(font, "\u65e5\u672c").SetLocation(50f, 50f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        Assert.Equal(new List<string> {"Adobe"}, DecryptedStrings(stream.ToArray(), "/Registry"));
        Assert.Equal(new List<string> {"Japan1"}, DecryptedStrings(stream.ToArray(), "/Ordering"));
    }

    // The name of the configuration of the layers of a document of PDF/UA is
    // encrypted in an encrypted document, where a reader decrypted it to
    // nothing (review of 11 October 2026, #20).
    [Fact]
    public void TheNameOfTheLayersIsEncrypted() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = EncryptedDoc(stream, Compliance.PDF_UA_1);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(TestSupport.PlexSans(pdf), "Heading")
                .SetStructureType(StructElem.H1).SetLocation(50f, 50f).DrawOn(page);
        OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer").SetVisible(true);
        group.Add(new Rect(10f, 100f, 20f, 20f));
        group.DrawOn(page);
        pdf.Complete();
        Assert.Contains("Default", DecryptedStrings(stream.ToArray(), "/Name"));
    }

    // The XMP packet's header begins with the byte order mark, which ISO
    // 16684-1 asks of it, in the document's metadata and a font's: EF BB BF in
    // UTF-8, read here as Latin-1 (review of 11 October 2026, #28).
    [Fact]
    public void TheXMPPacketHasItsBeginAttribute() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        string raw = Document(Compliance.PDF_UA_1, null);
        string header = "<?xpacket begin=\"\u00EF\u00BB\u00BF\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>";
        Assert.True(raw.Contains(header) && !raw.Contains("<?xpacket id="), "the packet has no begin attribute");
    }

    // A null language is no language set: it threw when the PDF was completed.
    [Fact]
    public void ANullLanguageIsTheDefault() {
        PDF pdf = new PDF(new MemoryStream());
        pdf.SetLanguage(null);
        new Page(pdf, Letter.PORTRAIT);
        pdf.Complete();     // It closes the stream
        Assert.Equal("en-US", pdf.language);
    }

    // The /Vertices of a polygon read past the end of an odd number of values
    // out of a container: Go panicked in Complete and Swift trapped.
    [Fact]
    public void APolygonOfAnOddNumberOfValuesLeavesTheLastOut() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        string raw = Document(Compliance.PDF_1_7, (pdf, page) => {
            PolygonAnnotation polygon = new PolygonAnnotation().SetVertices(new float[] {0f, 0f, 50f, 0f, 25f});
            polygon.SetLocation(100f, 100f);
            polygon.DrawOn(page);
        });
        Assert.Contains("/Vertices [ 100 692 150 692 ]", raw);
    }

    // A polygon whose vertices were never set threw a NullReferenceException at
    // Complete in Java and C#; it is an empty polygon, as in Go and Swift.
    [Fact]
    public void APolygonWithNoVerticesIsEmpty() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        string raw = Document(Compliance.PDF_1_7, (pdf, page) => {
            PolygonAnnotation polygon = new PolygonAnnotation();
            polygon.SetLocation(100f, 100f);
            polygon.DrawOn(page);
            new PolygonAnnotation().SetVertices(null).SetLocation(200f, 100f).DrawOn(page);
        });
        Assert.Contains("/Vertices [ ]", raw);
    }

    // PDF/A-1 has the annotations of PDF 1.4 alone: veraPDF refused a
    // polygon (ISO 19005-1, 6.5.2).
    [Fact]
    public void APolygonIsRefusedInPDFA1() {
        foreach (Compliance compliance in new Compliance[] {Compliance.PDF_A_1A, Compliance.PDF_A_1B,
                Compliance.PDF_A_2B}) {
            PDF pdf = new PDF(new MemoryStream(), compliance).SetTitle("Test");
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextLine(TestSupport.PlexSans(pdf), "Text").SetLocation(50f, 50f).DrawOn(page);
            PolygonAnnotation polygon = new PolygonAnnotation().SetVertices(new float[] {0f, 0f, 50f, 0f, 25f, 40f});
            polygon.SetLocation(100f, 100f);
            polygon.SetContents("A polygon");
            if (compliance == Compliance.PDF_A_2B) {
                polygon.DrawOn(page);
                pdf.Complete();
            } else {
                Exception e = Assert.Throws<InvalidOperationException>(() => polygon.DrawOn(page));
                Assert.Contains("cannot have a polygon annotation", e.Message);
            }
        }
    }

    // A Figure in a composite text line was a kid of its P that the P's /K,
    // written from its words, left out: no screen reader reached it.
    [Fact]
    public void AFigureInAParagraphDrawnWordByWordIsInItsK() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        string raw = Document(Compliance.PDF_UA_1, (pdf, page) => {
            Font font = TestSupport.Helvetica(pdf);
            CompositeTextLine line = new CompositeTextLine(50f, 100f);
            line.AddComponent(new TextLine(font, "Rating: "));
            TextLine stars = new TextLine(font, "***");
            stars.SetStructureType(StructElem.FIGURE);
            stars.SetAltDescription("three stars");
            line.AddComponent(stars);
            line.AddComponent(new TextLine(font, " of five"));
            line.DrawOn(page);
        });
        Match figure = Regex.Match(raw, "(\\d+) 0 obj\n<</S /Figure\n");
        Assert.True(figure.Success, "no Figure");
        // The heading is the marked content 0
        string want = "/K [1 " + figure.Groups[1].Value + " 0 R 3]";
        Assert.True(Regex.IsMatch(raw, "/S /P\n[^>]*" + Regex.Escape(want)), "no P of " + want);
    }

    // A paragraph with a Figure text line that wraps across the rows of a
    // narrow TextFrame or TextColumn.
    private static Paragraph WrappedFigureParagraph(Font font) {
        TextLine stars = new TextLine(font, "starstarstar starstarstar starstarstar starstarstar");
        stars.SetStructureType(StructElem.FIGURE);
        stars.SetAltDescription("three stars");
        return new Paragraph()
                .Add(new TextLine(font, "Rating words before the figure "))
                .Add(stars)
                .Add(new TextLine(font, " of five and more words after it"));
    }

    // A Figure text line that wraps across rows was a Figure for each row, or
    // each word, each with the description of the whole line, which a screen
    // reader read again for each.
    [Theory]
    [InlineData("TextFrame")]
    [InlineData("TextColumn")]
    public void AFigureThatWrapsIsOneFigure(string name) {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        string raw = Document(Compliance.PDF_UA_1, (pdf, page) => {
            Paragraph paragraph = WrappedFigureParagraph(TestSupport.Helvetica(pdf));
            if (name == "TextFrame") {
                TextFrame frame = new TextFrame(new List<Paragraph> { paragraph }).SetWidth(150f);
                frame.SetLocation(50f, 100f);
                frame.DrawOn(page);
            } else {
                TextColumn column = new TextColumn().AddParagraph(paragraph);
                column.SetLocation(50f, 100f);
                column.SetWidth(150f);
                column.DrawOn(page);
            }
        });
        Match figure = Regex.Match(raw, "(\\d+) 0 obj\n<</S /Figure\n[^>]*/K \\[\\d+ \\d+");
        Assert.True(figure.Success, "no Figure of the marked contents of its pieces");
        Assert.Single(Regex.Matches(raw, "/S /Figure\n"));
        Match k = Regex.Match(raw, "/S /P\n[^>]*/K \\[([^\\]]*)\\]");
        Assert.True(k.Success, "no P");
        string kids = " " + k.Groups[1].Value + " ";
        string reference = " " + figure.Groups[1].Value + " 0 R ";
        Assert.True(kids.Contains(reference), "the Figure is not in the P's /K");
        Assert.Equal(kids.IndexOf(reference), kids.LastIndexOf(reference));
    }
}
}

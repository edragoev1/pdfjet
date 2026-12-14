/*
 * MergeTest.cs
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
/// <summary>Merging the pages of documents that were read.</summary>
public class MergeTest {
    // Returns a document with one page for each text, drawn with Helvetica.
    private static byte[] Document(params string[] texts) {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = TestSupport.Helvetica(pdf);
        foreach (string text in texts) {
            Page page = new Page(pdf, Letter.PORTRAIT);
            new TextLine(font, text).SetLocation(50f, 50f).DrawOn(page);
        }
        pdf.Complete();
        return stream.ToArray();
    }

    // Returns the decoded content of each page, in the order of the pages.
    private static List<string> PageContents(List<PDFobj> objects) {
        List<string> contents = new List<string>();
        foreach (PDFobj page in new PDF().GetPageObjects(objects)) {
            contents.Add(TestSupport.Latin1(page.GetContentObject(objects).GetData()));
        }
        return contents;
    }

    // Checks that every reference of the document is to an object it has.
    private static void AssertReferencesResolve(List<PDFobj> objects) {
        Regex digits = new Regex("^[0-9]+$");
        foreach (PDFobj obj in objects) {
            List<string> dict = obj.dict;
            for (int i = 0; i + 2 < dict.Count; i++) {
                if (dict[i + 2] == "R" && digits.IsMatch(dict[i]) && digits.IsMatch(dict[i + 1])) {
                    int number = Int32.Parse(dict[i]);
                    Assert.True(number >= 1 && number <= objects.Count && objects[number - 1].dict.Count > 0,
                            "object " + obj.number + " refers to the missing object " + number);
                }
            }
        }
    }

    [Fact]
    public void MergesDocumentsInTheirOrder() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(TestSupport.Read(Document("A1", "A2")));
        pdf.Merge(TestSupport.Read(Document("B1")));
        pdf.Complete();
        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        List<string> contents = PageContents(objects);
        Assert.Equal(3, contents.Count);
        Assert.Contains(TestSupport.Hex("A1"), contents[0]);
        Assert.Contains(TestSupport.Hex("A2"), contents[1]);
        Assert.Contains(TestSupport.Hex("B1"), contents[2]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void DrawnPagesKeepTheirPlace() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Font font = TestSupport.Helvetica(pdf);
        new TextLine(font, "G1").SetLocation(50f, 50f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Merge(TestSupport.Read(Document("B1")));
        new TextLine(font, "G2").SetLocation(50f, 50f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Complete();
        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        List<string> contents = PageContents(objects);
        Assert.Equal(3, contents.Count);
        Assert.Contains(TestSupport.Hex("G1"), contents[0]);
        Assert.Contains(TestSupport.Hex("B1"), contents[1]);
        Assert.Contains(TestSupport.Hex("G2"), contents[2]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void APageOfSeveralContentStreamsHasAllOfThem() {
        string first = "BT /F1 24 Tf 20 300 Td (First) Tj ET";
        string second = "BT /F1 24 Tf 20 200 Td (Second) Tj ET";
        string source = "%PDF-1.4\n"
                + "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n"
                + "2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >> endobj\n"
                + "3 0 obj << /Type /Page /Parent 2 0 R /Contents [5 0 R 6 0 R]"
                + " /Resources << /Font << /F1 4 0 R >> >> >> endobj\n"
                + "4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
                + "5 0 obj << /Length " + first.Length + " >>\nstream\n" + first + "\nendstream\nendobj\n"
                + "6 0 obj << /Length " + second.Length + " >>\nstream\n" + second + "\nendstream\nendobj\n"
                + "trailer << /Root 1 0 R >>\n%%EOF\n";
        List<PDFobj> objects = TestSupport.Read(Encoding.Latin1.GetBytes(source));
        string read = PageContents(objects)[0];
        Assert.Contains("(First) Tj", read);
        Assert.Contains("(Second) Tj", read);

        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(objects);
        pdf.Complete();
        string merged = PageContents(TestSupport.Read(stream.ToArray()))[0];
        Assert.Contains("(First) Tj", merged);
        Assert.Contains("(Second) Tj", merged);
    }

    [Fact]
    public void AMergedPageInheritsFromThePageTree() {
        string content = "BT /F1 24 Tf 20 300 Td (Inherited) Tj ET";
        string source = "%PDF-1.4\n"
                + "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n"
                + "2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] /Rotate 90"
                + " /Resources << /Font << /F1 4 0 R >> >> >> endobj\n"
                + "3 0 obj << /Type /Page /Parent 2 0 R /Contents 5 0 R >> endobj\n"
                + "4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
                + "5 0 obj << /Length " + content.Length + " >>\nstream\n" + content + "\nendstream\nendobj\n"
                + "trailer << /Root 1 0 R >>\n%%EOF\n";
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(TestSupport.Read(Encoding.Latin1.GetBytes(source)));
        pdf.Complete();

        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        PDFobj page = new PDF().GetPageObjects(objects)[0];
        Assert.Equal(300f, page.GetPageSize().GetWidth());
        Assert.Equal(400f, page.GetPageSize().GetHeight());
        Assert.Equal("90", page.GetValue("/Rotate"));
        Assert.Contains("/F1", page.dict);
        int parent = page.GetObjectNumbers("/Parent")[0];
        Assert.Equal("/Pages", objects[parent - 1].GetValue("/Type"));
        Assert.Contains("(Inherited) Tj", PageContents(objects)[0]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void AReferenceWhoseNumberHasLeadingZerosIsMerged() {
        // "0000000003 0 R", as pdf.js tests it in issue10491: a number of ten
        // digits was not a reference, so the /Parent of the page left "0 R"
        // behind, which MuPDF cannot read, and the page lost its contents.
        string content = "BT /F1 24 Tf 20 300 Td (Zeros) Tj ET";
        string source = "%PDF-1.4\n"
                + "0000000001 0 obj << /Type /Catalog /Pages 0000000002 0 R >> endobj\n"
                + "0000000002 0 obj << /Type /Pages /Kids [0000000003 0 R] /Count 1 >> endobj\n"
                + "0000000003 0 obj << /Type /Page /Parent 0000000002 0 R /MediaBox [0 0 300 400]"
                + " /Resources << /Font << /F1 0000000004 0 R >> >> /Contents 0000000005 0 R >> endobj\n"
                + "0000000004 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
                + "0000000005 0 obj << /Length " + content.Length + " >>\nstream\n" + content
                + "\nendstream\nendobj\n"
                + "trailer << /Root 0000000001 0 R >>\n%%EOF\n";
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(TestSupport.Read(Encoding.Latin1.GetBytes(source)));
        pdf.Complete();

        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        PDFobj page = new PDF().GetPageObjects(objects)[0];
        Assert.Equal("/Type /Page /MediaBox", string.Join(" ", PDF.ValueOf(page).GetRange(1, 3)));
        Assert.Equal(300f, page.GetPageSize().GetWidth());
        Assert.Contains("(Zeros) Tj", PageContents(objects)[0]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void LinksPointAtTheMergedPages() {
        MemoryStream source = new MemoryStream();
        PDF pdf1 = new PDF(source);
        Font font1 = TestSupport.Helvetica(pdf1);
        Page page1 = new Page(pdf1, Letter.PORTRAIT);
        new TextLine(font1, "Go").SetGoToAction("there").SetLocation(50f, 50f).DrawOn(page1);
        Page page2 = new Page(pdf1, Letter.PORTRAIT);
        page2.AddDestination("there", 30f, 100f);
        pdf1.Complete();

        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        new TextLine(TestSupport.Helvetica(pdf), "Cover").SetLocation(50f, 50f).DrawOn(new Page(pdf, Letter.PORTRAIT));
        pdf.Merge(TestSupport.Read(source.ToArray()));
        pdf.Complete();

        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Equal(3, pages.Count);
        PDFobj link = null;
        foreach (PDFobj obj in objects) {
            if (obj.GetValue("/Subtype") == "/Link") {
                link = obj;
            }
        }
        Assert.NotNull(link);
        // The link on the second page points at the third page and is listed by the second.
        int dest = link.dict.IndexOf("/Dest");
        Assert.Equal("[", link.dict[dest + 1]);
        Assert.Equal(pages[2].number.ToString(), link.dict[dest + 2]);
        Assert.Equal("R", link.dict[dest + 4]);
        Assert.Contains(link.number, pages[1].GetObjectNumbers("/Annots"));
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void MergesTheListedPagesInTheirOrder() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(TestSupport.Read(Document("A1", "A2", "A3")), 3, 1);
        pdf.Complete();
        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        List<string> contents = PageContents(objects);
        Assert.Equal(2, contents.Count);
        Assert.Contains(TestSupport.Hex("A3"), contents[0]);
        Assert.Contains(TestSupport.Hex("A1"), contents[1]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void SplitsADocumentIntoOnePDFPerPage() {
        List<PDFobj> source = TestSupport.Read(Document("A1", "A2", "A3"));
        for (int i = 1; i <= 3; i++) {
            MemoryStream stream = new MemoryStream();
            PDF part = new PDF(stream);
            part.Merge(source, i);
            part.Complete();
            List<PDFobj> objects = TestSupport.Read(stream.ToArray());
            List<string> contents = PageContents(objects);
            Assert.Single(contents);
            Assert.Contains(TestSupport.Hex("A" + i), contents[0]);
            AssertReferencesResolve(objects);
        }
    }

    [Fact]
    public void ALinkToAPageThatIsNotMergedLeadsNowhere() {
        MemoryStream source = new MemoryStream();
        PDF pdf1 = new PDF(source);
        Page page1 = new Page(pdf1, Letter.PORTRAIT);
        new TextLine(TestSupport.Helvetica(pdf1), "Go").SetGoToAction("there").SetLocation(50f, 50f).DrawOn(page1);
        Page page2 = new Page(pdf1, Letter.PORTRAIT);
        page2.AddDestination("there", 30f, 100f);
        pdf1.Complete();

        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(TestSupport.Read(source.ToArray()), 1);
        pdf.Complete();

        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        Assert.Single(new PDF().GetPageObjects(objects));
        PDFobj link = null;
        foreach (PDFobj obj in objects) {
            if (obj.GetValue("/Subtype") == "/Link") {
                link = obj;
            }
        }
        Assert.NotNull(link);
        int dest = link.dict.IndexOf("/Dest");
        Assert.Equal("[", link.dict[dest + 1]);
        Assert.Equal("null", link.dict[dest + 2]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void AnEncryptedDocumentMergesThePagesEncrypted() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetEncryption(new Encryption(pdf, new Passwords(), new Permissions()));
        pdf.Merge(TestSupport.Read(Document("Secret A", "Secret B")));
        pdf.Complete();
        byte[] bytes = stream.ToArray();
        Assert.Contains("/Encrypt ", TestSupport.Latin1(bytes));
        List<PDFobj> objects = TestSupport.Read(bytes, "");
        List<string> contents = PageContents(objects);
        Assert.Equal(2, contents.Count);
        Assert.Contains(TestSupport.Hex("Secret A"), contents[0]);
        Assert.Contains(TestSupport.Hex("Secret B"), contents[1]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void AnEncryptedDocumentIsMergedDecrypted() {
        MemoryStream source = new MemoryStream();
        PDF pdf1 = new PDF(source);
        pdf1.SetEncryption(new Encryption(pdf1, new Passwords(), new Permissions()));
        new TextLine(TestSupport.Helvetica(pdf1), "Plain").SetLocation(50f, 50f).DrawOn(new Page(pdf1,
                Letter.PORTRAIT));
        pdf1.Complete();

        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.Merge(TestSupport.Read(source.ToArray(), ""));
        pdf.Complete();
        byte[] bytes = stream.ToArray();
        Assert.DoesNotContain("/Encrypt ", TestSupport.Latin1(bytes));
        List<PDFobj> objects = TestSupport.Read(bytes);
        Assert.Contains(TestSupport.Hex("Plain"), PageContents(objects)[0]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void MergesTheTestDocuments() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        foreach (string name in new string[] {"scanned-linearized.pdf", "sample-document.pdf", "PDFjetLogo.pdf"}) {
            pdf.Merge(new PDF().Read(TestSupport.Open("resources/data/testPDFs/" + name)));
        }
        pdf.Complete();
        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Equal(8, pages.Count);
        foreach (PDFobj page in pages) {
            Assert.NotNull(page.GetContentObject(objects).GetData());
        }
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void MergeIsRefusedWhereItWouldBreakTheDocument() {
        List<PDFobj> objects = TestSupport.Read(Document("A"));

        PDF ua = new PDF(new MemoryStream(), Compliance.PDF_UA_1).SetTitle("Test");
        Assert.Equal("Pages of an existing PDF cannot be merged into a PDF/UA or PDF/A document.",
                Assert.Throws<InvalidOperationException>(() => ua.Merge(objects)).Message);

        PDF completed = new PDF(new MemoryStream());
        new Page(completed, Letter.PORTRAIT);
        completed.Complete();
        Assert.Equal("The PDF was already completed.",
                Assert.Throws<InvalidOperationException>(() => completed.Merge(objects)).Message);

        PDF rewritten = new PDF(new MemoryStream());
        rewritten.AddObjects(TestSupport.Read(Document("B")));
        Assert.Equal("Merge and AddObjects cannot be used on the same PDF.",
                Assert.Throws<InvalidOperationException>(() => rewritten.Merge(objects)).Message);

        PDF merged = new PDF(new MemoryStream());
        merged.Merge(objects);
        Assert.Equal("Merge and AddObjects cannot be used on the same PDF.",
                Assert.Throws<InvalidOperationException>(
                        () => merged.AddObjects(TestSupport.Read(Document("C")))).Message);

        PDF empty = new PDF(new MemoryStream());
        Assert.Equal("The objects have no root /Pages object.",
                Assert.Throws<ArgumentException>(() => empty.Merge(new List<PDFobj>())).Message);

        PDF split = new PDF(new MemoryStream());
        Assert.Equal("The document has no page 0.",
                Assert.Throws<ArgumentException>(() => split.Merge(objects, 0)).Message);
        Assert.Equal("The document has no page 2.",
                Assert.Throws<ArgumentException>(() => split.Merge(objects, 2)).Message);
        Assert.Equal("Page 1 is listed twice.",
                Assert.Throws<ArgumentException>(() => split.Merge(objects, 1, 1)).Message);
    }

    [Fact]
    public void AFontAddedToTheObjectsIsWritten() {
        // A font added to the objects of a PDF, and drawn on one of their pages,
        // was left empty when the objects were merged rather than added (the
        // review of 9 October 2026), and its text was lost.
        List<PDFobj> objects = TestSupport.Read(Document("Existing"));
        Font font = new Font(objects, TestSupport.Open("tests/fonts/IBMPlexSans-Regular.ttf"));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        page.AddResource(font, objects);
        page.DrawString(font, null, 12f, "Hello", 72f, 72f);
        page.Complete(objects);
        pdf.Merge(objects);
        pdf.Complete();
        List<PDFobj> merged = TestSupport.Read(stream.ToArray());
        Assert.NotNull(TestSupport.FindObject(merged, "/Length1"));
        bool found = false;
        foreach (PDFobj obj in merged) {
            if (obj.GetValue("/Subtype") == "/Type0"
                    && obj.GetValue("/BaseFont").EndsWith("+IBMPlexSans", StringComparison.Ordinal)) {
                found = true;
            }
        }
        Assert.True(found, "no Type0 font of a subset of IBM Plex Sans");
    }

    [Fact]
    public void WhatWasDrawnOnAPageThatWasReadIsMerged() {
        // The content streams that Page.Complete adds have no dictionary, and
        // Merge took them for missing: /Contents [ null 3 0 R null ], and both
        // the drawing and the text of the page were lost (review of 30 October
        // 2026, B1).
        List<PDFobj> objects = TestSupport.Read(Document("Existing"));
        Font font = new Font(objects, TestSupport.Open("tests/fonts/IBMPlexSans-Regular.ttf"));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        page.AddResource(font, objects);
        page.DrawString(font, null, 12f, "Hello", 72f, 72f);
        page.Complete(objects);
        pdf.Merge(objects);
        pdf.Complete();
        List<PDFobj> merged = TestSupport.Read(stream.ToArray());
        PDFobj pageObj = pdf.GetPageObjects(merged)[0];
        Assert.DoesNotContain("null", pageObj.dict);
        StringBuilder text = new StringBuilder();
        foreach (PDFobj obj in merged) {
            if (obj.stream != null) {
                text.Append(Encoding.Latin1.GetString(obj.GetData()));
            }
        }
        Assert.Contains(TestSupport.Hex("Existing"), text.ToString());
        Assert.Contains("72 720 Td", text.ToString());
    }

    // Returns a PDF of one page with the entries, a content stream as its object
    // 4, and the other objects after it.
    internal static byte[] OnePagePDF(string entries, params string[] others) {
        List<string> objects = new List<string>();
        objects.Add("<< /Type /Catalog /Pages 2 0 R >>");
        objects.Add("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
        objects.Add("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R " + entries + " >>");
        objects.Add("<< /Length 25 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream");
        objects.AddRange(others);
        return PDFTest.PdfWithObjects(objects.ToArray());
    }

    // Returns the value of the name in the dictionary of the resources of the
    // first page of the PDF, the tokens of the object it refers to when it is a
    // reference.
    internal static List<string> Resource(byte[] buf, string category, string name) {
        List<PDFobj> objects = TestSupport.Read(buf);
        PDFobj page = new PDF(new MemoryStream()).GetPageObjects(objects)[0];
        List<string> dict = page.GetResourcesObject(objects).dict;
        int i = dict.IndexOf(category);
        Assert.True(i != -1, "no " + category);
        if (PDF.IsReference(dict, i + 1)) {
            dict = objects[int.Parse(dict[i + 1]) - 1].dict;
        } else {
            dict = dict.GetRange(i, dict.Count - i);
        }
        i = dict.IndexOf(name);
        Assert.True(i != -1, "no " + name);
        if (PDF.IsReference(dict, i + 1)) {
            return objects[int.Parse(dict[i + 1]) - 1].dict;
        }
        return dict.GetRange(i + 1, dict.Count - i - 1);
    }

    [Fact]
    public void AGraphicsStateOnAPageThatWasReadIsInItsResources() {
        // The content named a /GS that the resources of the page did not have,
        // so the alpha was lost; the name has to be one the page does not use
        // (review of 30 October 2026, B2).
        foreach (bool merge in new bool[] {true, false}) {
            List<PDFobj> objects = TestSupport.Read(
                    OnePagePDF("/Resources << /ExtGState << /GS1 << /ca 0.1 >> >> >>"));
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
            GraphicsState state = new GraphicsState();
            state.SetAlphaNonStroking(0.5f);
            page.SetGraphicsState(state);
            page.FillRect(300f, 300f, 100f, 100f);
            page.Complete(objects);
            if (merge) {
                pdf.Merge(objects);
            } else {
                pdf.AddObjects(objects);
            }
            pdf.Complete();
            byte[] buf = stream.ToArray();
            List<string> value = Resource(buf, "/ExtGState", "/GS2");
            Assert.Equal("<<", value[0]);
            Assert.Equal("/ca", value[3]);
            Assert.Equal("0.5", value[4]);
            Assert.Equal("0.1", Resource(buf, "/ExtGState", "/GS1")[2]);
            bool found = false;
            foreach (PDFobj obj in TestSupport.Read(buf)) {
                found = found || (obj.stream != null
                        && Encoding.Latin1.GetString(obj.GetData()).Contains("/GS2 gs\n"));
            }
            Assert.True(found, "the content does not use /GS2");
        }
    }

    [Fact]
    public void AStampAndOptionalContentOnAPageThatWasReadAreInItsResources() {
        // The page has to name them past the names it holds (review of
        // 30 October 2026, B2); they are added to its objects, numbered first.
        List<PDFobj> objects = TestSupport.Read(
                OnePagePDF("/Resources << /XObject 5 0 R >>", "<< /Fm9 4 0 R >>"));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        Stamp stamp = new Stamp(pdf);
        stamp.SetSize(100f, 100f);
        stamp.Complete();
        stamp.SetLocation(200f, 200f);
        stamp.DrawOn(page);
        OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer");
        group.Add(new Rect(300f, 300f, 100f, 100f));
        group.DrawOn(page);
        page.Complete(objects);
        pdf.Merge(objects);
        pdf.Complete();
        byte[] buf = stream.ToArray();
        Assert.Contains("/Form", Resource(buf, "/XObject", "/Fm10"));
        Assert.Contains("/Length", Resource(buf, "/XObject", "/Fm9"));
        Assert.Contains("/OCG", Resource(buf, "/Properties", "/OC10"));
    }

    // Returns a PDF of two pages with no content and no resources of their own.
    private static byte[] TwoPagePDF() {
        return PDFTest.PdfWithObjects(new string[] {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        });
    }

    // Returns a completed stamp of a filled square.
    private static Stamp SquareStamp(PDF pdf) {
        Stamp stamp = new Stamp(pdf);
        stamp.SetSize(50f, 50f);
        stamp.FillRect(0f, 0f, 50f, 50f);
        stamp.Complete();
        stamp.SetLocation(100f, 100f);
        return stamp;
    }

    // Adds the objects to the PDF, merged or as they are, completes it, checks
    // that every reference of what it wrote resolves, and returns what it wrote.
    private static List<PDFobj> AddRead(PDF pdf, MemoryStream stream, List<PDFobj> objects, bool merge) {
        if (merge) {
            pdf.Merge(objects);
        } else {
            pdf.AddObjects(objects);
        }
        pdf.Complete();
        List<PDFobj> written = TestSupport.Read(stream.ToArray());
        foreach (PDFobj obj in written) {
            for (int i = 0; i + 2 < obj.dict.Count; i++) {
                if (PDF.IsReference(obj.dict, i)) {
                    int number = int.Parse(obj.dict[i]);
                    Assert.True(number >= 1 && number <= written.Count && written[number - 1].dict.Count > 0,
                            "object " + obj.number + " refers to the missing object " + number);
                }
            }
        }
        return written;
    }

    // Returns the object number that the name of the category of the resources
    // of the page refers to, or 0.
    private static int PageResource(PDFobj page, List<PDFobj> objects, string category, string name) {
        List<string> dict = page.GetResourcesObject(objects).dict;
        int i = dict.IndexOf(category);
        if (i == -1) {
            return 0;
        }
        if (PDF.IsReference(dict, i + 1)) {
            dict = objects[int.Parse(dict[i + 1]) - 1].dict;
        }
        int j = dict.IndexOf(name);
        if (j == -1 || !PDF.IsReference(dict, j + 1)) {
            return 0;
        }
        return int.Parse(dict[j + 1]);
    }

    // Returns how many of the objects have the value for the key.
    private static int CountType(List<PDFobj> objects, string key, string value) {
        int n = 0;
        foreach (PDFobj obj in objects) {
            if (obj.GetValue(key) == value) {
                n++;
            }
        }
        return n;
    }

    // Returns the catalog of the objects, the last, its tokens joined: the one
    // of the PDF that was read is among the objects AddObjects writes.
    private static string Catalog(List<PDFobj> written) {
        string catalog = "";
        foreach (PDFobj obj in written) {
            if (obj.GetValue("/Type") == "/Catalog") {
                catalog = string.Join(" ", obj.dict);
            }
        }
        return catalog;
    }

    [Fact]
    public void AStampOnPagesThatWereReadIsWrittenOnceAfterTheirObjects() {
        // The stamp was written when it was completed, so the objects of the
        // PDF that was read, which keep their numbers, could no longer be
        // added: "object 1 is already taken".
        foreach (bool merge in new bool[] {false, true}) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            Stamp stamp = SquareStamp(pdf);
            List<PDFobj> objects = TestSupport.Read(TwoPagePDF());
            foreach (PDFobj pageObj in pdf.GetPageObjects(objects)) {
                Page page = new Page(pdf, pageObj);
                stamp.DrawOn(page);
                Assert.Contains("/Fm1 Do\n", TestSupport.Content(page));
                page.Complete(objects);
            }
            Assert.Equal(1, CountType(objects, "/Subtype", "/Form"));
            // The objects of a second read get a stamp of their own.
            List<PDFobj> again = TestSupport.Read(TwoPagePDF());
            Page other = new Page(pdf, pdf.GetPageObjects(again)[0]);
            stamp.DrawOn(other);
            other.Complete(again);
            Assert.Equal(1, CountType(again, "/Subtype", "/Form"));
            List<PDFobj> written = AddRead(pdf, stream, objects, merge);
            List<PDFobj> pages = TestSupport.NewPDF().GetPageObjects(written);
            int first = PageResource(pages[0], written, "/XObject", "/Fm1");
            Assert.True(first != 0 && first == PageResource(pages[1], written, "/XObject", "/Fm1")
                    && written[first - 1].GetValue("/Subtype") == "/Form", "merge " + merge);
            Assert.Equal(1, CountType(written, "/Subtype", "/Form"));
        }
    }

    [Fact]
    public void AStampOnANewPageAndAPageThatWasReadIsDrawnOnBoth() {
        // The objects of an existing PDF can be merged after pages of this
        // document; AddObjects takes no pages of its own.
        foreach (bool newFirst in new bool[] {false, true}) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            Stamp stamp = SquareStamp(pdf);
            List<PDFobj> objects = TestSupport.Read(OnePagePDF("/Resources << >>"));
            if (newFirst) {
                stamp.DrawOn(new Page(pdf, Letter.PORTRAIT));
            }
            Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
            stamp.DrawOn(page);
            page.Complete(objects);
            if (!newFirst) {
                stamp.DrawOn(new Page(pdf, Letter.PORTRAIT));
            }
            List<PDFobj> written = AddRead(pdf, stream, objects, true);
            List<PDFobj> pages = TestSupport.NewPDF().GetPageObjects(written);
            Assert.Equal(2, pages.Count);
            foreach (PDFobj pageObj in pages) {
                StringBuilder content = new StringBuilder();
                List<string> dict = pageObj.dict;
                for (int j = dict.IndexOf("/Contents") + 1; j < dict.Count; j += 3) {
                    if (dict[j] == "[") {
                        j -= 2;
                        continue;
                    }
                    if (!PDF.IsReference(dict, j)) {
                        break;
                    }
                    content.Append(TestSupport.Latin1(written[int.Parse(dict[j]) - 1].GetData()));
                }
                MatchCollection names = Regex.Matches(content.ToString(), "/Fm\\d+");
                Assert.True(names.Count == 1, "new first " + newFirst + ": " + content);
                int number = PageResource(pageObj, written, "/XObject", names[0].Value);
                Assert.True(number != 0 && written[number - 1].GetValue("/Subtype") == "/Form",
                        "new first " + newFirst + ": " + names[0].Value + " is " + number);
            }
        }
    }

    [Fact]
    public void ALayerOnAPageThatWasReadIsInItsObjectsAndTheOCProperties() {
        // The group was written when it was first drawn, so the objects of the
        // PDF that was read could no longer be added.
        foreach (bool merge in new bool[] {false, true}) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer");
            group.Add(new Rect(300f, 300f, 100f, 100f));
            List<PDFobj> objects = TestSupport.Read(TwoPagePDF());
            foreach (PDFobj pageObj in pdf.GetPageObjects(objects)) {
                Page page = new Page(pdf, pageObj);
                group.DrawOn(page);
                Assert.Contains("/OC /OC1 BDC\n", TestSupport.Content(page));
                page.Complete(objects);
            }
            List<PDFobj> written = AddRead(pdf, stream, objects, merge);
            Assert.Equal(1, CountType(written, "/Type", "/OCG"));
            string catalog = Catalog(written);
            foreach (PDFobj pageObj in TestSupport.NewPDF().GetPageObjects(written)) {
                int number = PageResource(pageObj, written, "/Properties", "/OC1");
                string reference = " " + number + " 0 R";
                Assert.True(number != 0 && written[number - 1].GetValue("/Type") == "/OCG"
                        && catalog.Contains("/OCGs [" + reference + " ]") && catalog.Contains("/Order [" + reference),
                        "merge " + merge + ": /OC1 is " + number + ", catalog " + catalog);
            }
        }
    }

    [Fact]
    public void ALayerOnANewPageAndAPageThatWasReadIsOneLayer() {
        foreach (bool newFirst in new bool[] {false, true}) {
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            OptionalContentGroup group = new OptionalContentGroup(pdf, "Layer");
            group.Add(new Rect(300f, 300f, 100f, 100f));
            List<PDFobj> objects = TestSupport.Read(OnePagePDF("/Resources << >>"));
            if (newFirst) {
                group.DrawOn(new Page(pdf, Letter.PORTRAIT));
            }
            Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
            group.DrawOn(page);
            page.Complete(objects);
            if (!newFirst) {
                group.DrawOn(new Page(pdf, Letter.PORTRAIT));
            }
            List<PDFobj> written = AddRead(pdf, stream, objects, true);
            Assert.Equal(1, CountType(written, "/Type", "/OCG"));
            PDFobj merged = TestSupport.NewPDF().GetPageObjects(written)[1];
            int number = PageResource(merged, written, "/Properties", "/OC1");
            string catalog = Catalog(written);
            Assert.True(number != 0 && catalog.Contains("/OCGs [ " + number + " 0 R ]"),
                    "new first " + newFirst + ": /OC1 is " + number + ", catalog " + catalog);
        }
    }

    [Fact]
    public void APageWithNoResourcesGetsThem() {
        // A font added to it did nothing, and the text was lost with no error
        // (review of 30 October 2026, B5).
        List<PDFobj> objects = TestSupport.Read(OnePagePDF(""));
        Font font = new Font(objects, TestSupport.Open("tests/fonts/IBMPlexSans-Regular.ttf"));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        page.AddResource(font, objects);
        page.DrawString(font, null, 12f, "Hello", 72f, 72f);
        page.Complete(objects);
        pdf.AddObjects(objects);
        pdf.Complete();
        Assert.Contains("/Type0", Resource(stream.ToArray(), "/Font", "/F" + font.objNumber));

        objects = TestSupport.Read(OnePagePDF(""));
        PDFobj pageObj = pdf.GetPageObjects(objects)[0];
        GraphicsState state = new GraphicsState();
        state.SetAlphaNonStroking(0.5f);
        pageObj.SetGraphicsState(state, objects);
        Assert.Contains("/GS1", pageObj.GetResourcesObject(objects).dict);
    }

    [Fact]
    public void AnImageOnAPageThatWasReadIsInItsResources() {
        List<PDFobj> objects = TestSupport.Read(OnePagePDF(""));
        Image image = new Image(objects, TestSupport.Open("tests/data/PngSuite/TBRN2C08.PNG"));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        page.AddResource(image, objects);
        image.SetLocation(72f, 72f);
        image.DrawOn(page);
        page.Complete(objects);
        pdf.AddObjects(objects);
        pdf.Complete();
        string name = "/Im" + image.objNumber;
        Assert.Contains("/Image", Resource(stream.ToArray(), "/XObject", name));
        Assert.Contains(name + " Do", PageContents(TestSupport.Read(stream.ToArray()))[0]);
    }

    [Fact]
    public void ThePagesOfAnArrayOfKidsThatIsAnObjectAndOfALeafWithNoType() {
        // Both gave a PDF of no pages, and no error (review of 30 October 2026,
        // B3). The two are read and merged as the pages they are.
        byte[][] pdfs = {
            PDFTest.PdfWithObjects(new string[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids 5 0 R /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] >>",
                "[3 0 R 4 0 R]"}),
            PDFTest.PdfWithObjects(new string[] {
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Parent 2 0 R /MediaBox [0 0 200 300] >>",
                "<< /Parent 2 0 R /MediaBox [0 0 400 500] >>"})};
        foreach (byte[] buf in pdfs) {
            List<PDFobj> objects = TestSupport.Read(buf);
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            List<PDFobj> pages = pdf.GetPageObjects(objects);
            Assert.Equal(2, pages.Count);
            Assert.Equal(500f, pages[1].GetPageSize().GetHeight());
            pdf.Merge(objects);
            pdf.Complete();
            Assert.Equal(2, pdf.GetPageObjects(TestSupport.Read(stream.ToArray())).Count);
        }
    }

    // Returns a PDF of pages under one node that holds an inline /Resources of
    // the fonts, which the pages inherit.
    private static byte[] InheritedResources(int pages, int fonts) {
        StringBuilder resources = new StringBuilder("/Resources << /Font <<");
        for (int i = 1; i <= fonts; i++) {
            resources.Append(" /F").Append(i).Append(" 3 0 R");
        }
        resources.Append(" >> >>");
        List<string> kids = new List<string>();
        for (int i = 0; i < pages; i++) {
            kids.Add((i + 4) + " 0 R");
        }
        List<string> objects = new List<string> {
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [" + string.Join(" ", kids) + "] /Count " + pages
                    + " /MediaBox [0 0 612 792] " + resources + " >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        };
        for (int i = 0; i < pages; i++) {
            objects.Add("<< /Type /Page /Parent 2 0 R >>");
        }
        return PDFTest.PdfWithObjects(objects.ToArray());
    }

    [Fact]
    public void ALargeInheritedResourcesIsWrittenOnce() {
        // A large /Resources that pages inherit is shared by them, not copied
        // into each, and Merge writes it once, an object that each page refers
        // to: 1,000 pages under a node of 20,000 fonts took 2.9 GB, and Merge
        // wrote 189 MB (review of 11 October 2026, #34).
        byte[] source = InheritedResources(1000, 20000);
        // Reading, the pages and the merge are timed on objects read again for
        // each run, as GetPageObjects changes the objects it reads
        byte[] merged = null;
        long milliseconds = TestSupport.ShortestMillis(5000, () => {
            List<PDFobj> read = TestSupport.Read(source);
            new PDF().GetPageObjects(read);
            MemoryStream stream = new MemoryStream();
            PDF pdf = new PDF(stream);
            pdf.Merge(read);
            pdf.Complete();
            merged = stream.ToArray();
        });
        Assert.True(milliseconds <= 5000, "reading, pages and merge took " + milliseconds + " ms");
        List<PDFobj> objects = TestSupport.Read(source);
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Equal(1000, pages.Count);
        List<string> first = pages[0].inheritedResources;
        Assert.NotNull(first);
        Assert.True(first.Count >= 80000, "the pages do not share their resources: " + first.Count + " tokens");
        Assert.Same(first, pages[999].inheritedResources);
        PDFobj resources = pages[0].GetResourcesObject(objects);
        Assert.True(resources != null && resources.GetDict().Contains("/F20000"),
                "the resources of a page are not read");
        Assert.True(merged.Length <= 2 * source.Length,
                "the merged PDF is " + merged.Length + " bytes, of a source of " + source.Length);
        List<PDFobj> mergedObjects = TestSupport.Read(merged);
        List<PDFobj> written = new PDF().GetPageObjects(mergedObjects);
        Assert.Equal(1000, written.Count);
        PDFobj r = written[999].GetResourcesObject(mergedObjects);
        Assert.True(r != null && r.GetDict().Contains("/F20000"), "a merged page has lost its resources");
    }

    [Fact]
    public void ASmallInheritedResourcesIsCopiedAndASharedOneIsCopiedWhenChanged() {
        // A small /Resources that pages inherit is copied into each, as before,
        // and a resource added to a page that shares a large one is the page's
        // alone.
        List<PDFobj> objects = TestSupport.Read(InheritedResources(2, 3));
        List<PDFobj> pages = new PDF().GetPageObjects(objects);
        Assert.Null(pages[0].inheritedResources);
        Assert.Contains("/F3", pages[0].GetDict());

        objects = TestSupport.Read(InheritedResources(2, 100));
        pages = new PDF().GetPageObjects(objects);
        pages[0].AddResource(CoreFont.HELVETICA, objects);
        Assert.Null(pages[0].inheritedResources);
        Assert.Contains("/F100", pages[0].GetDict());
        Assert.NotNull(pages[1].inheritedResources);
        Assert.DoesNotContain("/HELVETICA", pages[1].inheritedResources);
    }

    [Fact]
    public void SVGTextOnAPageThatWasReadNeedsAFont() {
        List<PDFobj> objects = TestSupport.Read(Document("A1"));
        PDF pdf = new PDF(new MemoryStream());
        Page page = new Page(pdf, pdf.GetPageObjects(objects)[0]);
        SVGImage image = new SVGImage(new MemoryStream(Encoding.UTF8.GetBytes(
                "<svg viewBox=\"0 0 10 10\"><text x=\"1\" y=\"5\">Hi</text></svg>")));
        var e = Assert.Throws<InvalidOperationException>(() => image.DrawOn(page));
        Assert.Contains("read from a PDF needs a font", e.Message);
    }

    // Returns the information dictionary of the objects, the one the trailer names.
    private static PDFobj Info(List<PDFobj> objects) {
        foreach (PDFobj obj in objects) {
            if (obj.info) {
                return obj;
            }
        }
        return null;
    }

    [Fact]
    public void MergeExceptLeavesTheListedPagesOut() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.MergeExcept(TestSupport.Read(Document("A1", "A2", "A3", "A4")), 2, 4);
        pdf.Complete();
        List<PDFobj> objects = TestSupport.Read(stream.ToArray());
        List<string> contents = PageContents(objects);
        Assert.Equal(2, contents.Count);
        Assert.Contains(TestSupport.Hex("A1"), contents[0]);
        Assert.Contains(TestSupport.Hex("A3"), contents[1]);
        AssertReferencesResolve(objects);
    }

    [Fact]
    public void MergeExceptRefusesAPageTheDocumentDoesNotHave() {
        PDF pdf = new PDF(new MemoryStream());
        List<PDFobj> objects = TestSupport.Read(Document("A1", "A2"));
        ArgumentException e = Assert.Throws<ArgumentException>(() => pdf.MergeExcept(objects, 3));
        Assert.Equal("The document has no page 3.", e.Message);
    }

    [Fact]
    public void APageReadIsTurnedBySetRotation() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        List<PDFobj> objects = TestSupport.Read(Document("A1", "A2"));
        List<PDFobj> pages = pdf.GetPageObjects(objects);
        Assert.Equal(0, pages[0].GetRotation());
        pages[0].SetRotation(-90);
        pages[1].SetRotation(pages[1].GetRotation() + 90);
        pages[1].SetRotation(45);       // Ignored
        pdf.Merge(objects);
        pdf.Complete();
        List<PDFobj> merged = new PDF().GetPageObjects(TestSupport.Read(stream.ToArray()));
        Assert.Equal(270, merged[0].GetRotation());
        Assert.Equal(90, merged[1].GetRotation());
    }

    [Fact]
    public void AddedObjectsKeepTheInfoThatIsNotSet() {
        MemoryStream source = new MemoryStream();
        PDF original = new PDF(source);
        original.SetTitle("Quarterly report");
        original.SetAuthor("Writer");
        new Page(original, Letter.PORTRAIT);
        original.Complete();
        List<PDFobj> read = TestSupport.Read(source.ToArray());

        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        pdf.SetAuthor("Reviewer");
        pdf.AddObjects(TestSupport.Read(source.ToArray()));
        pdf.Complete();
        PDFobj info = Info(TestSupport.Read(stream.ToArray()));
        Assert.NotNull(info);
        Assert.Equal(Info(read).GetValue("/Title"), info.GetValue("/Title"));
        Assert.NotEqual(Info(read).GetValue("/Author"), info.GetValue("/Author"));
        Assert.NotEqual("", info.GetValue("/Author"));
    }
}
}   // End of namespace PDFjet.NET

/*
 * ReadPageAnnotationTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// An annotation drawn on a page read from a PDF joins the page's own
/// annotations: they were lost without a word until 9.2.4.
/// </summary>
public class ReadPageAnnotationTest {
    private const string CATALOG = "<< /Type /Catalog /Pages 2 0 R >>";
    private const string PAGES = "<< /Type /Pages /Kids [3 0 R] /Count 1 >>";

    // Draws a note at 70, 100 on the first page of the PDF, adds or merges its
    // objects, and returns the objects of the PDF written.
    private static List<PDFobj> Annotated(string[] objects, bool merge) {
        List<PDFobj> read = TestSupport.Read(PDFTest.PdfWithObjects(objects));
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, pdf.GetPageObjects(read)[0]);
        TextAnnotation note = new TextAnnotation();
        note.SetLocation(70f, 100f);
        note.SetSize(24f, 24f);
        note.SetTitle("Reviewer");
        note.SetContents("Check this date.");
        note.DrawOn(page);
        page.Complete(read);
        if (merge) {
            pdf.Merge(read);
        } else {
            pdf.AddObjects(read);
        }
        pdf.Complete();
        return TestSupport.Read(stream.ToArray());
    }

    // The numbers of the annotations of the first page, of its array or of the
    // array that is an object of its own.
    private static List<int> Annots(List<PDFobj> objects) {
        PDFobj page = new PDF(new MemoryStream()).GetPageObjects(objects)[0];
        List<string> value = page.ValueTokens("/Annots");
        if (value.Count == 3 && value[2] == "R") {
            PDFobj array = PDFobj.ObjectAt(objects, value[0]);
            int open = array.dict.IndexOf("[");
            value = array.dict.GetRange(open, array.dict.LastIndexOf("]") + 1 - open);
        }
        List<int> numbers = new List<int>();
        for (int i = 0; i + 2 < value.Count; i++) {
            if (value[i + 2] == "R") {
                numbers.Add(Int32.Parse(value[i], CultureInfo.InvariantCulture));
                i += 2;
            }
        }
        return numbers;
    }

    // The note among the annotations, with its rectangle.
    private static PDFobj Note(List<PDFobj> objects) {
        foreach (int number in Annots(objects)) {
            PDFobj obj = PDFobj.ObjectNumbered(objects, number);
            if (obj != null && obj.GetValue("/Subtype") == "/Text") {
                return obj;
            }
        }
        return null;
    }

    private static void AssertRect(PDFobj note, string rect) {
        Assert.NotNull(note);
        Assert.Equal(rect, note.GetValue("/Rect"));
    }

    [Fact]
    public void APageWithNoAnnotationsGetsTheNote() {
        foreach (bool merge in new bool[] {false, true}) {
            List<PDFobj> objects = Annotated(new string[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>"}, merge);
            Assert.Single(Annots(objects));
            AssertRect(Note(objects), "[ 70 668 94 692 ]");
        }
    }

    [Fact]
    public void APageKeepsItsAnnotationsAndGetsTheNote() {
        foreach (bool merge in new bool[] {false, true}) {
            List<PDFobj> objects = Annotated(new string[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots [4 0 R] >>",
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>"}, merge);
            Assert.Equal(2, Annots(objects).Count);
            AssertRect(Note(objects), "[ 70 668 94 692 ]");
        }
    }

    [Fact]
    public void AnArrayThatIsAnObjectOfItsOwnGetsTheNote() {
        foreach (bool merge in new bool[] {false, true}) {
            List<PDFobj> objects = Annotated(new string[] {CATALOG, PAGES,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots 4 0 R >>",
                "[5 0 R]",
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>"}, merge);
            Assert.Equal(2, Annots(objects).Count);
            AssertRect(Note(objects), "[ 70 668 94 692 ]");
        }
    }

    [Fact]
    public void AnAnnotationThatIsADictionaryInTheArrayStays() {
        List<PDFobj> objects = Annotated(new string[] {CATALOG, PAGES,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> "
                    + "/Annots [<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] >>] >>"}, false);
        string annots = String.Join(" ",
                new PDF(new MemoryStream()).GetPageObjects(objects)[0].ValueTokens("/Annots"));
        Assert.Contains("/Square", annots);
        AssertRect(Note(objects), "[ 70 668 94 692 ]");
    }

    [Fact]
    public void TheNoteIsPlacedFromTheCornerOfTheMediaBox() {
        // The content is drawn from the corner of the /MediaBox; the note was
        // not, and sat 100 points off it.
        List<PDFobj> objects = Annotated(new string[] {CATALOG, PAGES,
            "<< /Type /Page /Parent 2 0 R /MediaBox [100 100 712 892] /Resources << >> >>"}, false);
        AssertRect(Note(objects), "[ 170 768 194 792 ]");
    }
}
}

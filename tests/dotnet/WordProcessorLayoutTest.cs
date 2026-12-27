/*
 * WordProcessorLayoutTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using Xunit;

namespace PDFjet.NET {
// TextFrame's SetWordProcessorLayout; the same tests are in every port.
public class WordProcessorLayoutTest {
    private readonly List<string> texts = new List<string>();   // Of each row drawn
    private readonly List<float> ys = new List<float>();        // The baseline of each
    private readonly List<float> labels = new List<float>();    // The x of each label

    private static Paragraph Text(Font font, float size, string text) {
        TextLine line = new TextLine(font, text);
        line.SetFontSize(size);
        return new Paragraph(line);
    }

    private static Paragraph Heading(Font font, float size, string text) {
        return Text(font, size, text).SetStructureType(StructElem.H2);
    }

    // A frame at 40, 50 in the layout, which tells of its rows
    private TextFrame Frame(float width, params Paragraph[] paragraphs) {
        texts.Clear();
        ys.Clear();
        labels.Clear();
        TextFrame frame = new TextFrame(new List<Paragraph>(paragraphs)).SetLocation(40f, 50f).SetWidth(width);
        frame.SetListener((line, x, y, source) => {
            if (source == null) {
                labels.Add(x);
            } else if (ys.Count > 0 && ys[ys.Count - 1] == y) {
                texts[texts.Count - 1] += line.GetText();
            } else {
                texts.Add(line.GetText());
                ys.Add(y);
            }
        });
        return frame.SetWordProcessorLayout(true);
    }

    private static void Near(float expected, float actual) {
        Assert.InRange(actual, expected - 0.01f, expected + 0.01f);
    }

    private static int Count(string text, string part) {
        return text.Split(new string[] {part}, StringSplitOptions.None).Length - 1;
    }

    // The lines of the grid of the font at 12 points the rows are on
    private string Lines(Font font) {
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        List<string> lines = new List<string>();
        foreach (float y in ys) {
            double line = (y - 50f - font.GetAscent(12f)) / step;
            Assert.InRange(line, Math.Round(line) - 0.001, Math.Round(line) + 0.001);
            lines.Add(((int) Math.Round(line)).ToString());
        }
        return string.Join(" ", lines);
    }

    [Fact]
    public void ParagraphsAreOnTheNextLineAndHeadingsAfterAnEmptyOne() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Frame(300f, Text(font, 12f, "one"), Text(font, 12f, "two"), Text(font, 12f, "\u00A0"),
                Text(font, 12f, "after the empty line"), Heading(font, 12f, "A heading"),
                Text(font, 12f, "its text"), Heading(font, 8f, "Smaller than the text"),
                Text(font, 12f, "more of the text")).DrawOn(new Page(pdf, Letter.PORTRAIT));
        // The no-break space of the third, an empty line, is told of or not
        // by its row; the rows after it are where they are either way
        Assert.StartsWith("0 1", Lines(font));
        Assert.EndsWith("3 5 6 7 8", Lines(font));
    }

    [Fact]
    public void AHeadingIsNeverTheLastOfAFrame() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        TextFrame frame = Frame(300f, Text(font, 12f, "one"), Heading(font, 12f, "A heading"),
                Text(font, 12f, "its text"));
        // Room for the heading on line 2, not for its text on line 3
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        frame.SetHeight(font.GetAscent(12f) + 2.5f * step + font.GetDescent(12f));
        Page page = new Page(pdf, Letter.PORTRAIT);
        frame.DrawOn(page);
        Assert.Equal(new string[] {"one "}, texts);
        frame.SetLocation(40f, 300f).DrawOn(page);
        Assert.Equal(new string[] {"one ", "A heading ", "its text "}, texts);
    }

    [Fact]
    public void TheFirstRowsOfFramesSideBySideAreLevel() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page page = new Page(pdf, Letter.PORTRAIT);
        TextFrame large = Frame(300f, Text(font, 30f, "Large"), Text(font, 12f, "a longer text under it"));
        large.DrawOn(page);
        float first = ys[0];
        Near(50f + font.GetAscent(30f), first);
        float needs = large.GetFirstRowAscent();
        Near(font.GetAscent(30f), needs);
        TextFrame small = Frame(300f, Text(font, 12f, "Small"), Text(font, 12f, "the text under it"));
        small.SetFirstRowAscent(needs).DrawOn(page);
        Near(first, ys[0]);
        Near(font.GetBodyHeight(12f) + font.GetLineGap(12f), ys[1] - ys[0]);
        // What its own text needs is told still
        Near(font.GetAscent(12f), small.GetFirstRowAscent());
    }

    [Fact]
    public void ListsHangAndTheNumberedAreTaggedSo() {
        using IDisposable coreFonts = TestSupport.AllowCoreFonts();
        System.IO.MemoryStream stream = new System.IO.MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_UA_1).SetTitle("Test");
        pdf.objectStreamsOff = true;    // Its elements read in its bytes
        Font font = TestSupport.Helvetica(pdf);
        List<Paragraph> items = new List<Paragraph>();
        foreach (string mark in new string[] {"1.", "2.", "-", "1.", "1."}) {
            items.Add(Text(font, 12f, "an item of two rows").SetListLabel(new TextLine(font, mark), 20f));
        }
        TextFrame frame = Frame(90f, items.ToArray());
        List<float> xs = new List<float>();
        frame.SetListener((line, x, y, source) => (source == null ? labels : xs).Add(x));
        // The label of an item over two frames is drawn once
        float step = font.GetBodyHeight(12f) + font.GetLineGap(12f);
        frame.SetHeight(font.GetAscent(12f) + 2.5f * step);
        Page page = new Page(pdf, Letter.PORTRAIT);
        while (frame.HasMoreText()) {
            frame.DrawOn(null);
            frame.DrawOn(page);
        }
        Assert.Equal(new float[] {40f, 40f, 40f, 40f, 40f}, labels);
        Assert.Equal(10, xs.Count);
        foreach (float x in xs) {
            Near(60f, x);
        }
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(5, Count(raw, "/S /Lbl\n"));
        // Every list but the one of the dash is numbered
        Assert.Equal(Count(raw, "/S /L\n") - 1, Count(raw, "/ListNumbering /Decimal"));
    }

    [Fact]
    public void ALongWordOfJoinedTextLinesFillsItsRows() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        // 100 i are narrower than the frame, and more than the room after "wwwwwwwwwwwwwwwwwwww"
        string run = new string('i', 100);
        float width = font.StringWidth(12f, run + "wwwww");
        TextLine first = new TextLine(font, "wwwwwwwwwwwwwwwwwwww " + run);
        TextLine second = new TextLine(font, "wwwwwwwwww end");
        first.SetFontSize(12f);
        second.SetFontSize(12f);
        Frame(width, new Paragraph(first).AddJoined(second)).DrawOn(new Page(pdf, Letter.PORTRAIT));
        Assert.Equal(2, texts.Count);
        Assert.StartsWith("wwwwwwwwwwwwwwwwwwww iiiiiiiiii", texts[0]);
        Assert.Equal("wwwwwwwwwwwwwwwwwwww " + run + "wwwwwwwwww end ", string.Join("", texts));
    }

    // A frame measured in the middle of a long word draws as one not measured.
    [Fact]
    public void MeasuringInsideALongWordChangesNothing() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        string expected = null;
        foreach (bool measured in new bool[] {false, true}) {
            Paragraph paragraph = new Paragraph(new TextLine(font, "wwwwwwwwwwwwwwwwwwwwwwwww"))
                    .AddJoined(new TextLine(font, "wwwww")).AddJoined(new TextLine(font, "wwwwwww and more words"));
            TextFrame frame = Frame(100f, paragraph);
            Page page = new Page(pdf, Letter.PORTRAIT);
            for (int i = 0; i < 20 && frame.HasMoreText(); i++) {
                if (measured) {
                    frame.SetHeight(500f).DrawOn(null);
                }
                frame.SetHeight(1f).SetLocation(40f, 50f + 20f * i).DrawOn(page);
            }
            expected = expected ?? string.Join("|", texts);
            Assert.Equal(expected, string.Join("|", texts));
        }
    }
}
}   // End of namespace PDFjet.NET

/*
 * Example_17.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using System.Text.RegularExpressions;
using System.Diagnostics;

using PDFjet.NET;

/**
 * Example_17.cs
 * A whole novel, "The Idiot" by Fyodor Dostoyevsky, set on landscape Letter
 * pages of two columns that a TextFrame flows into: a title page, each part
 * on a new page and each chapter at the top of a column, with the words in
 * italics and a number on every page. The fonts are made from two variable
 * fonts, Source Serif 4 Roman and Italic, at weight 350, a little lighter
 * than Regular, and at the optical size of the 16 points they are set at,
 * with the font's ligatures and kerning. The time it prints is the time
 * PDFjet takes to set the 241,527 words of resources/data/the-idiot.txt.
 */
public class Example_17 {
    private readonly PDF pdf;
    private readonly List<Page> pages = new List<Page>();
    private Page page = null;
    private int column = 0;

    public Example_17() {
        pdf = new PDF(new BufferedStream(
                new FileStream("Example_17.pdf", FileMode.Create)));
        pdf.SetCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.SetTitle("The Idiot");
        pdf.SetAuthor("Fyodor Dostoyevsky");

        // A PDF holds static fonts only: each VariableFont makes the instances
        // asked for, static fonts, from one file of CFF2 outlines.
        VariableFont roman = new VariableFont(
                File.ReadAllBytes("examples/fonts/SourceSerif4/SourceSerif4Variable-Roman.otf"));
        VariableFont italics = new VariableFont(
                File.ReadAllBytes("examples/fonts/SourceSerif4/SourceSerif4Variable-Italic.otf"));
        Font regular = NewFont(roman, 350f, 16f);
        Font italic = NewFont(italics, 350f, 16f);
        Font semiBold = NewFont(roman, 600f, 24f);
        regular.SetSize(16f);
        italic.SetSize(16f);

        // The title page.
        List<Paragraph> title = new List<Paragraph>();
        title.Add(Centered(new TextLine(semiBold, "The Idiot").SetFontSize(48f), StructElem.H1));
        title.Add(Centered(new TextLine(regular, "Fyodor Dostoyevsky").SetFontSize(24f), StructElem.P));
        title.Add(Centered(new TextLine(italic, "Translated by Eva Martin"), StructElem.P));
        new TextFrame(title).SetLocation(54f, 200f).SetWidth(684f).SetParagraphGap(24f)
                .DrawOn(pdf, pages, Letter.LANDSCAPE);
        int titlePages = pages.Count;

        // The novel: parts begin with "PART I" and chapters with their number,
        // "I.", and the paragraphs are separated by an empty line.
        String[] blocks = Regex.Split(Content.OfTextFile("resources/data/the-idiot.txt"), "\\n\\s*\\n");
        List<Paragraph> chapter = null;
        bool part = false;
        foreach (String block in blocks) {
            String text = Regex.Replace(block.Trim(), "\\s+", " ");
            if (Regex.IsMatch(text, "^PART [IVX]+$")) {
                DrawChapter(chapter, part);
                chapter = new List<Paragraph>();
                chapter.Add(Centered(new TextLine(semiBold, text).SetFontSize(24f), StructElem.H1));
                part = true;
            } else if (Regex.IsMatch(text, "^[IVXL]+\\.$")) {
                if (chapter != null && chapter.Count > 1) {
                    DrawChapter(chapter, part);
                    chapter = new List<Paragraph>();
                    part = false;
                }
                chapter.Add(Centered(new TextLine(semiBold, text).SetFontSize(20f), StructElem.H2));
            } else if (text.Length > 0) {
                chapter.Add(NewParagraph(text, regular, italic));
            }
        }
        DrawChapter(chapter, part);

        // A number at the foot of every page but the title page.
        for (int i = titlePages; i < pages.Count; i++) {
            TextLine number = new TextLine(regular, (i - titlePages + 1).ToString());
            number.SetFontSize(12f);
            pages[i].AddFooter(number, 30f);
        }
        pdf.AddPages(pages);
        pdf.Complete();
    }

    // The instance of the variable font at the weight and the optical size,
    // with its ligatures, fi, fl, ffi and the others, and kerning, pairs such
    // as "Te", "Yo" and "r." drawn closer, as the designer spaced them.
    private Font NewFont(VariableFont vf, float weight, float opticalSize) {
        Font font = vf.NewFont(pdf, new Dictionary<string, float> {
            ["wght"] = weight, ["opsz"] = opticalSize });
        font.SetLigatures(true);
        font.SetKernPairs(true);
        return font;
    }

    // Draws a chapter into the two columns of the pages, from the top of the
    // next column, or of a new page for a part.
    private void DrawChapter(List<Paragraph> chapter, bool newPage) {
        if (chapter == null) {
            return;
        }
        if (newPage) {
            page = null;
        }
        TextFrame frame = new TextFrame(chapter).SetWidth(324f).SetHeight(504f).SetParagraphGap(8f);
        while (frame.HasMoreText()) {
            column++;
            if (page == null || column == 2) {
                page = new Page(pdf, Letter.LANDSCAPE, false);
                pages.Add(page);
                column = 0;
            }
            frame.SetLocation(54f + 360f * column, 54f);
            frame.DrawOn(page);
        }
    }

    private static Paragraph Centered(TextLine textLine, StructElem structureType) {
        return new Paragraph(textLine).SetTextAlignment(Alignment.CENTER)
                .SetStructureType(structureType);
    }

    // A left-aligned paragraph of the text, in which _underscores_ mark the
    // words in italics. A word in italics is set in italics whole, with the
    // punctuation around it, since a paragraph puts a space between its text
    // lines.
    private static Paragraph NewParagraph(String text, Font regular, Font italic) {
        Paragraph paragraph = new Paragraph().SetTextAlignment(Alignment.LEFT);
        StringBuilder run = new StringBuilder();
        bool runItalic = false;
        bool inItalic = false;
        foreach (String word in text.Split(' ')) {
            bool wordItalic = inItalic || word.IndexOf('_') != -1;
            foreach (char ch in word) {
                if (ch == '_') {
                    inItalic = !inItalic;
                }
            }
            if (run.Length > 0 && wordItalic != runItalic) {
                paragraph.Add(new TextLine(runItalic ? italic : regular, run.ToString()));
                run.Clear();
            }
            if (run.Length > 0) {
                run.Append(' ');
            }
            run.Append(word.Replace("_", ""));
            runItalic = wordItalic;
        }
        if (run.Length > 0) {
            paragraph.Add(new TextLine(runItalic ? italic : regular, run.ToString()));
        }
        return paragraph;
    }

    public static void Main(String[] args) {
        Stopwatch sw = Stopwatch.StartNew();
        long time0 = sw.ElapsedMilliseconds;
        new Example_17();
        long time1 = sw.ElapsedMilliseconds;
        sw.Stop();
        Console.WriteLine($"Example_17 => {time1 - time0,4} ms");
    }
}   // End of Example_17.cs

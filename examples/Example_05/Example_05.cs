/*
 * Example_05.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.IO;
using System.Diagnostics;
using PDFjet.NET;

/**
 * The standard fonts, Helvetica, Times and Courier, and the CJK fonts, which
 * are not embedded.
 * The standard fonts are drawn in Arimo, Tinos and Cousine, whose letters are as
 * wide, embedded as a subset of the glyphs drawn: a program that names Helvetica
 * makes a document that looks the same everywhere. The CJK fonts are deprecated:
 * the PDF names each font and the viewer supplies it, so the document carries no
 * glyphs of them, and does not look the same everywhere; they need the Adobe
 * Asian font pack, and draw Latin letters and spaces full width; and a document
 * with a font that is not embedded cannot be PDF/A or PDF/UA. To carry the
 * glyphs with the document, use an embedded font, as Example_02 and Example_03
 * do.
 *
 * See CoreFont and CJKFont.
 */
public class Example_05 {
    public Example_05() {
        PDF pdf = new PDF(new BufferedStream(
                new FileStream("Example_05.pdf", FileMode.Create)));

        Font title = new Font(pdf, CoreFont.HELVETICA_BOLD);
        title.SetSize(22f);
        Font heading = new Font(pdf, CoreFont.HELVETICA_BOLD);
        heading.SetSize(13f);
        Font body = new Font(pdf, CoreFont.HELVETICA);
        body.SetSize(10f);

        Page page = new Page(pdf, Letter.PORTRAIT);

        TextLine text = new TextLine(title, "The standard fonts");
        text.SetLocation(50f, 60f);
        text.DrawOn(page);

        TextBlock block = new TextBlock(body,
                "Helvetica, Times and Courier are drawn in Arimo, Tinos and Cousine, whose "
                + "letters are as wide, so the lines of a text break in the same places. They are "
                + "embedded, with the letters the document draws, and look the same everywhere: "
                + "in every viewer and in print.");
        block.SetLocation(50f, 75f);
        block.SetWidth(512f);
        float[] end = block.DrawOn(page);

        // The twelve faces, each named in the font it is drawn in
        text = new TextLine(heading, "The twelve faces");
        text.SetLocation(50f, end[1] + 30f);
        text.DrawOn(page);
        int[] coreFonts = {
            CoreFont.HELVETICA, CoreFont.HELVETICA_BOLD,
            CoreFont.HELVETICA_OBLIQUE, CoreFont.HELVETICA_BOLD_OBLIQUE,
            CoreFont.TIMES_ROMAN, CoreFont.TIMES_BOLD,
            CoreFont.TIMES_ITALIC, CoreFont.TIMES_BOLD_ITALIC,
            CoreFont.COURIER, CoreFont.COURIER_BOLD,
            CoreFont.COURIER_OBLIQUE, CoreFont.COURIER_BOLD_OBLIQUE,
        };
        string[] coreNames = {
            "Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique",
            "Times-Roman", "Times-Bold", "Times-Italic", "Times-BoldItalic",
            "Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique",
        };
        float y = end[1] + 52f;
        for (int i = 0; i < coreFonts.Length; i++) {
            Font font = new Font(pdf, coreFonts[i]);
            font.SetSize(11f);
            text = new TextLine(font, coreNames[i]);
            text.SetLocation(50f + (i % 2) * 256f, y);
            text.DrawOn(page);
            if (i % 2 == 1) {
                y += 17f;
            }
        }

        // A greeting in each of the four CJK fonts
        text = new TextLine(heading, "The CJK fonts, which are not embedded");
        text.SetLocation(50f, y + 20f);
        text.DrawOn(page);
        CJKFont[] cjkFonts = {
            CJKFont.ADOBE_MING_STD_LIGHT,
            CJKFont.ST_HEITI_SC_LIGHT,
            CJKFont.KOZ_MIN_PRO_VI_REGULAR,
            CJKFont.ADOBE_MYUNGJO_STD_MEDIUM,
        };
        string[] languages = {
            "Chinese (Traditional), Adobe Ming Std Light",
            "Chinese (Simplified), STHeiti SC Light",
            "Japanese, Kozuka Mincho Pro VI Regular",
            "Korean, Adobe Myungjo Std Medium",
        };
        string[] greetings = {
            "新年快樂!",
            "新年快乐!",
            "明けましておめでとう!",
            "새해 복 많이 받으세요!",
        };
        y += 42f;
        for (int i = 0; i < cjkFonts.Length; i++) {
            text = new TextLine(body, languages[i]);
            text.SetTextColor(Color.dimgray);
            text.SetLocation(50f, y);
            text.DrawOn(page);
            Font font = new Font(pdf, cjkFonts[i]);
            font.SetSize(20f);
            text = new TextLine(font, greetings[i]);
            text.SetLocation(50f, y + 26f);
            text.DrawOn(page);
            y += 48f;
        }

        // What it gains, and what it costs
        text = new TextLine(heading, "Small, at a cost");
        text.SetLocation(50f, y + 8f);
        text.DrawOn(page);
        Font mark = new Font(pdf, CoreFont.HELVETICA_BOLD);
        mark.SetSize(10f);
        string[] marks = {"+", "\u2013", "\u2013", "\u2013"};
        string[] items = {
            "Very small and fast: the document carries no glyphs of them, where one CJK font holds "
                    + "tens of thousands.",
            "The text takes the shapes and widths of the font the viewer has, so the document "
                    + "does not look the same everywhere.",
            "The CJK fonts need the Adobe Asian font pack, which Acrobat and Reader offer to "
                    + "download, and draw Latin letters and spaces full width.",
            "A document with a font that is not embedded cannot be PDF/A or PDF/UA, so it is "
                    + "neither archival nor accessible.",
        };
        y += 26f;
        for (int i = 0; i < items.Length; i++) {
            text = new TextLine(mark, marks[i]);
            text.SetLocation(52f, y + 8f);
            text.DrawOn(page);
            block = new TextBlock(body, items[i]);
            block.SetLocation(66f, y);
            block.SetWidth(496f);
            end = block.DrawOn(page);
            y = end[1] + 6f;
        }
        block = new TextBlock(body, "To carry the glyphs with the document, use an embedded "
                + "font, as Example_02 and Example_03 do.");
        block.SetLocation(50f, y + 6f);
        block.SetWidth(512f);
        block.DrawOn(page);

        pdf.Complete();
    }

    public static void Main(String[] args) {
        Stopwatch sw = Stopwatch.StartNew();
        long time0 = sw.ElapsedMilliseconds;
        new Example_05();
        long time1 = sw.ElapsedMilliseconds;
        sw.Stop();
        Console.WriteLine($"Example_05 => {time1 - time0,4} ms");
    }
}   // End of Example_05.cs

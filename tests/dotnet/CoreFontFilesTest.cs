/*
 * CoreFontFilesTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Xunit;

namespace PDFjet.NET {
/// <summary>
/// The standard fonts are drawn in Arimo, Tinos, Cousine and PDFjetSymbols, embedded.
/// </summary>
public class CoreFontFilesTest {
    // The twelve standard fonts of text, with the font each is drawn in and the
    // sum of the widths of the characters U+0020 to U+007E in the standard font,
    // from its Adobe Font Metrics file.
    private static readonly (int font, string name, float width)[] CORE_FONTS = {
        (CoreFont.HELVETICA, "Arimo-Regular", 50058f),
        (CoreFont.HELVETICA_BOLD, "Arimo-Bold", 52367f),
        (CoreFont.HELVETICA_OBLIQUE, "Arimo-Italic", 50058f),
        (CoreFont.HELVETICA_BOLD_OBLIQUE, "Arimo-BoldItalic", 52367f),
        (CoreFont.TIMES_ROMAN, "Tinos-Regular", 48458f),
        (CoreFont.TIMES_BOLD, "Tinos-Bold", 50845f),
        (CoreFont.TIMES_ITALIC, "Tinos-Italic", 47816f),
        (CoreFont.TIMES_BOLD_ITALIC, "Tinos-BoldItalic", 48863f),
        (CoreFont.COURIER, "Cousine-Regular", 57000f),
        (CoreFont.COURIER_BOLD, "Cousine-Bold", 57000f),
        (CoreFont.COURIER_OBLIQUE, "Cousine-Italic", 57000f),
        (CoreFont.COURIER_BOLD_OBLIQUE, "Cousine-BoldItalic", 57000f),
    };

    private static int Count(string text, string part) {
        return text.Split(part).Length - 1;
    }

    [Fact]
    public void CoreFontsAreDrawnInEmbeddedFontsAsWide() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_A_3A_UA_1);
        pdf.SetTitle("Test");
        Page page = new Page(pdf, Letter.PORTRAIT);
        StringBuilder ascii = new StringBuilder();
        for (char c = ' '; c <= '~'; c++) {
            ascii.Append(c);
        }
        float y = 50f;
        foreach ((int font, string name, float width) c in CORE_FONTS) {
            CoreFont standard = new CoreFont(c.font);
            Font font = new Font(pdf, c.font);
            Assert.Equal(c.name, font.GetName());
            // Each width is rounded to its own units per em, 1000 and 2048
            TestSupport.AssertNear(c.width, font.StringWidth(1000f, ascii.ToString()), 10f, c.name + ": the width");
            // The measures up and down are those of the standard font exactly
            Assert.Equal((float) standard.bBoxURy, font.GetAscent(1000f));
            Assert.Equal((float) -standard.bBoxLLy, font.GetDescent(1000f));
            Assert.Equal(0f, font.GetLineGap(1000f));
            Assert.Equal((float) standard.underlineThickness, font.GetUnderlineThickness(1000f));
            new TextLine(font, "Hamburg").SetLocation(50f, y).DrawOn(page);
            y += 20f;
        }
        pdf.Complete();
        string raw = TestSupport.Latin1(stream.ToArray());
        Assert.Equal(12, Count(raw, "/Subtype /CIDFontType0C"));
        Assert.DoesNotContain("/Type1\n", raw);
    }

    // A program that makes a font for each text has one font in its PDF, and
    // each of the fonts keeps its own size, kerning and ligatures.
    [Fact]
    public void CoreFontsOfOneNameAreOneFontOfThePDF() {
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        Page page = new Page(pdf, Letter.PORTRAIT);
        Font first = TestSupport.Helvetica(pdf).SetSize(20f).SetKernPairs(true).SetLigatures(true);
        for (int i = 0; i < 30; i++) {
            Font font = TestSupport.Helvetica(pdf);
            Assert.Equal(12f, font.GetSize());
            Assert.False(font.kernPairs || font.ligaturesOn);
            Assert.Equal(first.objNumber, font.objNumber);
            new TextLine(font, ((char) ('A' + i % 26)).ToString()).SetLocation(50f, 50f + 20f * i).DrawOn(page);
        }
        Assert.Equal(20f, first.GetSize());
        Assert.True(first.kernPairs);
        pdf.Complete();
        Assert.Equal(1, Count(TestSupport.Latin1(stream.ToArray()), "/Subtype /CIDFontType0C"));
    }

    // Each page of an existing PDF that Helvetica is added to has it, embedded
    // once, with the glyphs of the text of all the pages.
    [Fact]
    public void ACoreFontAddedToThePagesOfAnExistingPDFIsEmbeddedOnce() {
        MemoryStream old = new MemoryStream();
        PDF oldPDF = new PDF(old);
        for (int i = 0; i < 3; i++) {
            Page page = new Page(oldPDF, Letter.PORTRAIT);
            new TextLine(TestSupport.PlexSans(oldPDF), "Old").SetLocation(50f, 50f).DrawOn(page);
        }
        oldPDF.Complete();
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream);
        List<PDFobj> objects = pdf.Read(new MemoryStream(old.ToArray()));
        int number = 1;
        foreach (PDFobj obj in pdf.GetPageObjects(objects)) {
            Page page = new Page(pdf, obj);
            Font font = page.AddResource(CoreFont.HELVETICA, objects);
            new TextLine(font, "New " + number++).SetLocation(50f, 90f).DrawOn(page);
            page.Complete(objects);
        }
        pdf.AddObjects(objects);
        pdf.Complete();
        int fonts = 0;
        foreach (PDFobj obj in TestSupport.Read(stream.ToArray())) {
            if (obj != null && obj.GetValue("/Type") == "/Font" && obj.GetValue("/Subtype") == "/Type0"
                    && obj.GetValue("/BaseFont").EndsWith("+Arimo-Regular", StringComparison.Ordinal)) {
                fonts++;
            }
        }
        Assert.Equal(1, fonts);
    }

    // A page that has another font of the name gets the font by a free one.
    [Fact]
    public void ACoreFontAddedToAPageThatHasOneOfItsName() {
        foreach (int coreFont in new int[] {CoreFont.HELVETICA, CoreFont.SYMBOL}) {
            String id = coreFont == CoreFont.HELVETICA ? "HELVETICA" : "SYMBOL";
            foreach (bool indirect in new bool[] {false, true}) {
                MemoryStream old = new MemoryStream();
                PDF oldPDF = new PDF(old);
                new Page(oldPDF, Letter.PORTRAIT);
                oldPDF.Complete();
                PDF pdf = new PDF(new MemoryStream());
                List<PDFobj> objects = pdf.Read(new MemoryStream(old.ToArray()));
                PDFobj pageObj = pdf.GetPageObjects(objects)[0];
                PDFobj fonts = new PDFobj();
                fonts.dict.AddRange(new[] {"<<", "/" + id, "1", "0", "R", ">>"});
                fonts.number = objects.Count + 1;
                objects.Add(fonts);
                int i = pageObj.dict.IndexOf("/Resources");
                if (i != -1) {
                    pageObj.dict.RemoveRange(i, pageObj.dict.IndexOf(">>") + 1 - i);
                }
                String[] entry = indirect
                        ? new[] {"/Resources", "<<", "/Font", fonts.number.ToString(), "0", "R", ">>"}
                        : new[] {"/Resources", "<<", "/Font", "<<", "/" + id, "1", "0", "R", ">>", ">>"};
                pageObj.dict.InsertRange(pageObj.dict.IndexOf("<<") + 1, entry);

                Page page = new Page(pdf, pageObj);
                Font font = page.AddResource(coreFont, objects);
                page.AddResource(font, objects);
                Assert.Equal(id + "_2", font.fontID);
                String dict = String.Join(" ", indirect ? fonts.dict : pageObj.dict);
                Assert.Equal(1, Count(dict, "/" + id + "_2 " + font.objNumber + " 0 R"));
                Assert.Equal(1, Count(dict, "/" + id + " 1 0 R"));
                // The font again is the same font, with the same name
                Font again = page.AddResource(coreFont, objects);
                Assert.Equal(id + "_2", again.fontID);
            }
        }
    }

    // Symbol and ZapfDingbats are drawn in the fonts of PDFjetSymbols: the codes a
    // text of them is written in give the glyphs of the characters, as wide as in
    // the Adobe Font Metrics files, and so do the characters, and both copy as them.
    // 13 is CoreFont.SYMBOL and 14 CoreFont.ZAPF_DINGBATS, which are not constants.
    [Theory]
    [InlineData(13, "PDFjetSymbols-Regular", "abc \u00b4\u00b8\u00d7\u00d8\u00ad\u00e5", "αβχ ×÷⋅¬↑∑",
            631 + 549 + 549 + 250 + 549 + 549 + 250 + 713 + 603 + 713)]
    [InlineData(13, "PDFjetSymbols-Regular", "αβχ ⋅↑∑", "αβχ ⋅↑∑",
            631 + 549 + 549 + 250 + 250 + 603 + 713)]
    [InlineData(14, "PDFjetSymbols-Dingbats", "34 \u0080\u00ad\u00ac\u00fe", "✓✔ ❨②①➾",
            755 + 846 + 278 + 390 + 788 + 788 + 918)]
    [InlineData(14, "PDFjetSymbols-Dingbats", "✓✔ ❨②①➾", "✓✔ ❨②①➾",
            755 + 846 + 278 + 390 + 788 + 788 + 918)]
    public void SymbolAndZapfDingbatsAreDrawnInEmbeddedFonts(
            int coreFont, string name, string text, string characters, int width) {
        CoreFont standard = new CoreFont(coreFont);
        MemoryStream stream = new MemoryStream();
        PDF pdf = new PDF(stream, Compliance.PDF_A_3A_UA_1).SetTitle("Test");
        Font font = new Font(pdf, coreFont);
        Assert.Equal(name, font.GetName());
        TestSupport.AssertNear(width, font.StringWidth(1000f, text), 0.01f, text);
        Assert.Equal((float) standard.bBoxURy, font.GetAscent(1000f));
        Assert.Equal((float) -standard.bBoxLLy, font.GetDescent(1000f));
        Assert.Equal(text.Length, font.GetFitChars(text, font.StringWidth(text)));
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, text).SetLocation(50f, 50f).DrawOn(page);
        new Stamp(pdf).SetSize(100f, 50f).DrawText(font, 12f, 5f, 20f, text).Complete();
        string content = TestSupport.Content(page);
        Assert.DoesNotContain("/ActualText", content);
        Assert.DoesNotContain("<0000", content);
        pdf.Complete();
        HashSet<string> values = FontTest.ToUnicodeValues(TestSupport.Read(stream.ToArray()));
        foreach (char c in characters) {
            Assert.Contains(((int) c).ToString("X4"), values);
        }
        Assert.DoesNotContain("/Type1\n", TestSupport.Latin1(stream.ToArray()));
    }

    // Every code of the two fonts has a character that the font has.
    [Theory]
    [InlineData(13)]
    [InlineData(14)]
    public void EveryCodeOfSymbolAndZapfDingbatsHasAGlyph(int coreFont) {
        Font font = new Font(new PDF(new MemoryStream()), coreFont);
        string codes = CoreFontFiles.CodesOf(new CoreFont(coreFont).name);
        Assert.Equal(224, codes.Length);
        for (int i = 0; i < codes.Length; i++) {
            Assert.False(font.Lacks(codes[i]), "the code " + (32 + i));
            Assert.True(font.HasGlyph(32 + i), "the code " + (32 + i));
        }
    }
}
}   // End of namespace PDFjet.NET
